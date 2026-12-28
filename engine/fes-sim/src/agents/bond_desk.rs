//! What households and groups offer for bonds and shares this week (C# `BondDesk.OffersOf`,
//! `SumByNation`, `TakeFromHouseholds`). The offers are an unsaved per-turn cache: the first asker
//! of a turn rebuilds them, later askers draw down what is left (see `plan4-audit.md`).
use super::asset_prices::facility_value;
use super::credit::{BondOffers, BondTable};
use super::facilities::{FacilityTable, OWNER_NPC};
use super::groups::{
    group_start_cash, is_bank, GroupTable, KIND_CARRIER, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use super::private_banks::fund::{fund_holder, FundTable};
use super::private_banks::{invest, PrivateBanks};
use super::purses::PurseState;
use crate::economy::coinage_split::split_by_remainder;
use crate::economy::hoards::idle_money;
use crate::economy::HouseholdCash;
use crate::probe::{Counter, Probe};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_data::database::GameDatabase;
use fes_data::money::{LEAST_BOND_PART, LEAST_DEPOSIT};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// C# `OffersOf`: this turn's offers, rebuilt on the first ask of a turn.
pub fn offers_of(
    offers: &mut BondOffers,
    world: &WorldState,
    config: &SimulationConfig,
    turn: i32,
) {
    if offers.turn == turn {
        return;
    }
    offers.turn = turn;
    let cash = world.get::<HouseholdCash>();
    let groups = world.get::<GroupTable>();
    if offers.houses.len() != cash.cash.len() {
        offers.houses = vec![0; cash.cash.len()];
    }
    offers.groups.resize(groups.count(), 0);
    for n in 0..offers.houses.len() {
        let spare = idle_money(world, config, n as i32);
        offers.houses[n] = config.bond_buy_share.mul_int(spare);
    }
    for g in 0..groups.count() {
        offers.groups[g] = if is_bank(groups.kind[g]) {
            invest::weekly_offer(world, config, g as i32)
        } else if group_buys(groups, g) {
            group_spare(config, groups, g)
        } else {
            0
        };
    }
    let funds = world.try_get::<FundTable>();
    offers.funds = funds.map_or(Vec::new(), |f| {
        f.bank.iter().map(|&b| f.coins[b as usize]).collect()
    });
}

/// Whether group `g` buys bonds by the groups' rule: no player's group, no wholesaler, trading
/// company or carrier, nothing that blocks new business.
pub(crate) fn group_buys(groups: &GroupTable, g: usize) -> bool {
    groups.is_player[g] == 0
        && !groups.blocks_new_business(g as i32)
        && !matches!(
            groups.kind[g],
            KIND_WHOLESALER | KIND_TRADING_COMPANY | KIND_CARRIER
        )
}

fn group_spare(config: &SimulationConfig, groups: &GroupTable, g: usize) -> i64 {
    let keep = i64::from(config.bond_group_keep_times) * group_start_cash(config, groups.kind[g]);
    config
        .bond_buy_share
        .mul_int((groups.cash[g] - keep).max(0))
}

/// Who puts money into time deposits this week, with their nation and how much (Plan 4a T8): the
/// households of each node from idle money, and groups by the rule of their bond offers. Who would
/// put in less than `LEAST_DEPOSIT` keeps it.
pub(crate) fn depositors(
    world: &WorldState,
    config: &SimulationConfig,
) -> Vec<(Account, i32, i64)> {
    let purses = world.get::<PurseState>();
    let groups = world.get::<GroupTable>();
    let mut out = Vec::new();
    for (nation, nodes) in purses.nation_nodes.iter().enumerate() {
        for &node in nodes {
            let amount = config
                .bond_buy_share
                .mul_int(idle_money(world, config, node));
            if amount >= LEAST_DEPOSIT {
                out.push((Account::Households(node), nation as i32, amount));
            }
        }
    }
    for g in (0..groups.count()).filter(|&g| group_buys(groups, g)) {
        let nation = purses.node_float[groups.node[g] as usize];
        let amount = group_spare(config, groups, g);
        if amount >= LEAST_DEPOSIT && (nation as usize) < purses.nation_count {
            out.push((Account::Group(g as i32), nation, amount));
        }
    }
    out
}

/// Who pays for a security and whose offer it draws down.
#[derive(Clone, Copy)]
pub(crate) enum Buyer {
    Group(i32),
    Fund(usize, i32),
}

impl Buyer {
    pub(super) fn payer(self) -> Account {
        match self {
            Buyer::Group(g) => Account::Group(g),
            Buyer::Fund(_, bank) => Account::BankFund(bank),
        }
    }

    /// Its id as a share holder.
    pub(super) fn share_holder(self) -> i32 {
        match self {
            Buyer::Group(g) => g,
            Buyer::Fund(_, bank) => fund_holder(bank),
        }
    }

    /// Its id as a bond holder.
    fn bond_holder(self) -> i32 {
        match self {
            Buyer::Group(g) => group_holder(g),
            Buyer::Fund(_, bank) => fund_holder(bank),
        }
    }

    fn coins(self, world: &WorldState) -> i64 {
        match self {
            Buyer::Group(g) => world.get::<GroupTable>().cash[g as usize],
            Buyer::Fund(_, bank) => world.get::<FundTable>().coins[bank as usize],
        }
    }

    /// Its offer, as far as its coins still go.
    pub(crate) fn available(self, world: &WorldState, offers: &BondOffers) -> i64 {
        self.offer(offers).min(self.coins(world).max(0))
    }

    pub(crate) fn offer(self, offers: &BondOffers) -> i64 {
        match self {
            Buyer::Group(g) => offers.of_group(g),
            Buyer::Fund(i, _) => offers.funds[i],
        }
    }

    /// Pays `amount` (at most its offer) to `payee`, drawing down its offer.
    pub(crate) fn pay(
        self,
        world: &mut WorldState,
        offers: &mut BondOffers,
        (payee, amount): (Account, i64),
        kind: TransferKind,
    ) -> i64 {
        let part = transfer(
            world,
            self.payer(),
            payee,
            amount.min(self.offer(offers)),
            kind,
        );
        if part == 0 {
            return 0;
        }
        match self {
            Buyer::Group(g) => offers.groups[g as usize] -= part,
            Buyer::Fund(i, _) => offers.funds[i] -= part,
        }
        part
    }
}

/// The nation's funds, the one with more coins first (lower row on a tie).
pub(crate) fn fund_buyers(world: &WorldState, offers: &BondOffers, nation: i32) -> Vec<Buyer> {
    let Some(funds) = world.try_get::<FundTable>() else {
        return Vec::new();
    };
    let banks = world.get::<PrivateBanks>();
    let mut rows: Vec<usize> = (0..funds.count())
        .filter(|&i| banks.nation_of(funds.bank[i]) == nation)
        .collect();
    rows.sort_by_key(|&i| (std::cmp::Reverse(offers.funds[i]), i));
    rows.into_iter()
        .map(|i| Buyer::Fund(i, funds.bank[i]))
        .collect()
}

/// C# `TakeFromHouseholds`: up to `amount` from what a nation's households offer this week, in
/// proportion. Only complete units are charged to the buyers.
pub fn take_from_households(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
    payment: (Account, i64, i64),
    kind: TransferKind,
) -> i64 {
    take_for_security(world, offers, config, turn, nation, payment, (kind, 0))
}

/// The nation's security buyers read the edition where their cash is held.
pub(super) fn buyer_sentiment(
    world: &WorldState,
    config: &SimulationConfig,
    nation: i32,
    subject: Option<i32>,
) -> i32 {
    let continent = world.get::<PurseState>().continent_of(nation as usize);
    crate::stats::news_access::market_sentiment(
        world,
        continent,
        subject,
        config.news_tabloid_weight_permille,
    )
}

// A neutral or favourable report leaves buyers willing to spend their whole existing offer.
pub(super) fn willing(amount: i64, sentiment: i32) -> i64 {
    (i128::from(amount) * i128::from(1000 + sentiment.clamp(-1000, 0)) / 1000) as i64
}

pub(super) fn take_for_security(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
    payment: (Account, i64, i64),
    decision: (TransferKind, i32),
) -> i64 {
    take_for_security_above(world, offers, config, turn, nation, payment, decision, 1)
}

/// A foreclosure can require a minimum sale to buy one unit of the lender's currency.
#[allow(clippy::too_many_arguments)]
pub(super) fn take_for_security_above(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
    payment: (Account, i64, i64),
    (kind, sentiment): (TransferKind, i32),
    minimum: i64,
) -> i64 {
    if payment.2 <= 0 {
        return 0;
    }
    offers_of(offers, world, config, turn);
    let bid = HouseholdBid::of(world, offers, nation, payment, sentiment);
    if bid.total < minimum {
        return 0;
    }
    bid.collect(world, offers, payment.0, kind)
}

/// What the towns of a nation pay together, from this week's offers, for whole units of a
/// security.
pub(super) struct HouseholdBid {
    towns: Vec<i32>,
    weights: Vec<i64>,
    caps: Vec<i64>,
    pub total: i64,
}

impl HouseholdBid {
    /// The bid for up to `amount`, in units of `unit_price` (above 0); `offers` are this week's.
    /// The total never falls as the amount grows, but one town's part can (`split_by_remainder`):
    /// nothing may search over the parts.
    pub fn of(
        world: &WorldState,
        offers: &BondOffers,
        nation: i32,
        (payee, amount, unit_price): (Account, i64, i64),
        sentiment: i32,
    ) -> Self {
        // A node without an account of its own pays from its town's, which counts once.
        let towns: Vec<i32> = world.get::<PurseState>().nation_nodes[nation as usize]
            .iter()
            .copied()
            .filter(|&node| world.household_account_node(node) == node)
            .filter(|&node| Account::Households(node) != payee.canonical(world))
            .collect();
        let cash = &world.get::<HouseholdCash>().cash;
        let (weights, caps): (Vec<i64>, Vec<i64>) = towns
            .iter()
            .map(|&node| (offers.houses[node as usize], cash[node as usize]))
            .map(|(offer, coins)| (offer, offer.min(coins).max(0)))
            .unzip();
        let want = amount.min(willing(wide_sum(&weights), sentiment));
        let payable = want.min(wide_sum(&caps)).max(0);
        Self {
            towns,
            weights,
            caps,
            total: payable - payable % unit_price,
        }
    }

    /// Pays the bid to `payee` and draws the offers down by it.
    pub fn collect(
        self,
        world: &mut WorldState,
        offers: &mut BondOffers,
        payee: Account,
        kind: TransferKind,
    ) -> i64 {
        if self.total <= 0 {
            return 0;
        }
        let parts = split_by_remainder(self.total, &self.weights, &self.caps);
        let mut taken = 0;
        for (town, planned) in self.towns.into_iter().zip(parts) {
            if planned == 0 {
                continue;
            }
            let n = town as usize;
            let part = transfer(world, Account::Households(town), payee, planned, kind);
            debug_assert_eq!(part, planned, "a town pays its whole part");
            offers.houses[n] -= part;
            world.get_mut::<HouseholdCash>().saved_year[n] += part;
            taken += part;
        }
        taken
    }
}

/// The most `take_from_households` takes for `payee` now; `offers` are those of the turn.
pub(crate) fn households_pay(
    world: &WorldState,
    offers: &BondOffers,
    nation: i32,
    payee: Account,
) -> i64 {
    HouseholdBid::of(world, offers, nation, (payee, i64::MAX, 1), 0).total
}

/// The sum, at most `i64::MAX`.
fn wide_sum(amounts: &[i64]) -> i64 {
    let sum: i128 = amounts.iter().map(|&amount| i128::from(amount)).sum();
    sum.min(i128::from(i64::MAX)) as i64
}

/// C# `TakeFromNode`: up to `amount` from what one node's households offer this week.
pub fn take_from_node(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    households: usize,
    payment: (Account, i64),
    kind: TransferKind,
) -> i64 {
    let (payee, amount) = payment;
    offers_of(offers, world, config, turn);
    let part = transfer(
        world,
        Account::Households(households as i32),
        payee,
        amount.min(offers.houses[households]),
        kind,
    );
    offers.houses[households] -= part;
    world.get_mut::<HouseholdCash>().saved_year[households] += part;
    part
}

impl BondTable {
    /// C# `BondTable.Add`: adds to the issuer's holding by `holder`, or a new row.
    pub fn add(&mut self, issuer: i32, holder: i32, face: i64) {
        if let Some(r) =
            (0..self.count()).rposition(|r| self.issuer[r] == issuer && self.holder[r] == holder)
        {
            self.face[r] += face;
            return;
        }
        self.push_holding(issuer, holder, face);
    }

    /// A new row, also where the holder has one already.
    pub fn push_holding(&mut self, issuer: i32, holder: i32, face: i64) -> usize {
        let r = self.count();
        self.issuer.push(issuer);
        self.holder.push(holder);
        self.face.push(face);
        self.interest.push(0);
        self.behind_weeks.push(0);
        self.overdue.push(0);
        r
    }

    /// Moves `face` of row `from` (at most what it holds) to `buyer`: onto its last row of the
    /// issuer, or a new one. The overdue principal goes along in proportion, rounded up; unpaid
    /// interest stays with the seller.
    pub(crate) fn move_holding(
        &mut self,
        from: usize,
        buyer: i32,
        face: i64,
        rows: &mut BTreeMap<i32, usize>,
    ) {
        let held = self.face[from];
        let face = face.clamp(0, held.max(0));
        if face == 0 {
            return;
        }
        let part = i128::from(self.overdue[from]) * i128::from(face);
        let overdue = ((part + i128::from(held) - 1) / i128::from(held)) as i64;
        self.face[from] -= face;
        self.overdue[from] -= overdue;
        let issuer = self.issuer[from];
        let to = match rows.get(&buyer) {
            Some(&r) => r,
            None => {
                let r = self.push_holding(issuer, buyer, 0);
                rows.insert(buyer, r);
                r
            }
        };
        self.face[to] += face;
        self.overdue[to] += overdue;
    }

    fn issue_rows(&self, issuer: i32, probe: &Probe) -> BTreeMap<i32, usize> {
        probe.count(Counter::BondRowsRead, self.count() as u64);
        let mut rows = BTreeMap::new();
        for r in 0..self.count() {
            if self.issuer[r] == issuer {
                rows.insert(self.holder[r], r); // Add updates the last matching row.
            }
        }
        rows
    }

    fn add_issued(&mut self, issuer: i32, holder: i32, face: i64, rows: &mut BTreeMap<i32, usize>) {
        if let Some(&r) = rows.get(&holder) {
            self.face[r] += face;
        } else {
            rows.insert(holder, self.push_holding(issuer, holder, face));
        }
    }
}

/// C# `BondTable.OfGroup`: a group as a bond holder.
pub fn group_holder(group: i32) -> i32 {
    !group
}

/// C# `BondDesk.Offered`: what a nation's buyers would pay for this week's new bonds, apart from
/// the issuer itself (-1 for a state issue).
pub fn offered(
    offers: &mut BondOffers,
    world: &WorldState,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
    issuer: i32,
) -> i64 {
    offered_as(offers, world, (config, turn), (nation, issuer), false)
}

/// What a nation's buyers would pay this week for `issuer`'s bonds the player resells (-1 for a
/// state's).
pub fn resale_offered(
    offers: &mut BondOffers,
    world: &WorldState,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
    issuer: i32,
) -> i64 {
    offered_as(offers, world, (config, turn), (nation, issuer), true)
}

fn offered_as(
    offers: &mut BondOffers,
    world: &WorldState,
    (config, turn): (&SimulationConfig, i32),
    (nation, issuer): (i32, i32),
    resale: bool,
) -> i64 {
    offers_of(offers, world, config, turn);
    let pool = bond_buyers(world, offers, nation, issuer, resale)
        .iter()
        .map(|b| b.offer(offers))
        .sum();
    if issuer < 0 {
        return pool;
    }
    willing(pool, buyer_sentiment(world, config, nation, Some(issuer)))
}

/// How many of the nation's buyers can pay for a new issue of its state. The desk splits by the
/// offers and stops each part at the buyer's coins, so an offer without coins is a lack of coins
/// and no rounding.
pub(crate) fn state_buyers(world: &WorldState, offers: &BondOffers, nation: i32) -> i64 {
    let buyers = bond_buyers(world, offers, nation, !nation, false);
    buyers
        .iter()
        .filter(|b| b.available(world, offers) > 0)
        .count() as i64
}

/// Who buys bonds in `nation`: its funds, for the households (Plan 4a P3), and its groups apart
/// from `issuer`; its banks only new issues (rule I2).
fn bond_buyers(
    world: &WorldState,
    offers: &BondOffers,
    nation: i32,
    issuer: i32,
    resale: bool,
) -> Vec<Buyer> {
    let mut buyers = fund_buyers(world, offers, nation);
    buyers.extend(group_subscribers(world, offers, nation, issuer, !resale));
    buyers
}

/// The nation's groups with coins on offer apart from `issuer`; banks only for new issues
/// (rule I2).
fn group_subscribers(
    world: &WorldState,
    offers: &BondOffers,
    nation: i32,
    issuer: i32,
    issue: bool,
) -> Vec<Buyer> {
    let groups = world.get::<GroupTable>();
    let float = &world.get::<PurseState>().node_float;
    let probe = world.probe();
    let offers = offers.groups.iter().take(groups.count()).enumerate();
    offers
        .filter_map(|(g, &coins)| (coins > 0).then_some(g))
        .inspect(|_| probe.count(Counter::BondGroupsAsked, 1))
        .filter(|&g| {
            let bank = is_bank(groups.kind[g]);
            g as i32 != issuer
                && (bank && issue || !groups.blocks_new_business(g as i32))
                && float[groups.node[g] as usize] == nation
        })
        .map(|g| Buyer::Group(g as i32))
        .collect()
}

/// C# `BondDesk.Raise`: sells up to `amount` of new bonds, in proportion to what holders offer.
/// Returns the coins transferred to the payee. A new issue is taken by the funds, groups and
/// banks; a holding is resold by `resell`.
pub fn raise(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    issuer: i32,
    nation: i32,
    payment: (Account, i64),
) -> i64 {
    raise_as(world, offers, config, (turn, issuer, nation), payment, None)
}

/// Resells `amount` of `issuer`'s bonds out of the payee's row `from`, by the player's path
/// (rule I2a). The row loses what was sold, with its part of the overdue principal.
pub fn resell(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    (turn, issuer, nation): (i32, i32, i32),
    payment: (Account, i64),
    from: usize,
) -> i64 {
    let held = world.get::<BondTable>().face[from];
    let payment = (payment.0, payment.1.min(held));
    let at = (turn, issuer, nation);
    raise_as(world, offers, config, at, payment, Some(from))
}

/// Whether a buyer other than `payee` still has room for `LEAST_BOND_PART` of `issuer`'s resold
/// bonds in `nation` (-1 for any issuer's). The week's offers are built (`offers_of`).
pub(crate) fn resale_has_room(
    world: &WorldState,
    offers: &BondOffers,
    (nation, issuer): (i32, i32),
    payee: Account,
) -> bool {
    bond_buyers(world, offers, nation, issuer, true)
        .iter()
        .any(|b| b.payer() != payee && b.available(world, offers) >= LEAST_BOND_PART)
}

/// Gives `rest` out in the order of `parts`: `LEAST_BOND_PART` each to those without a part, then
/// coin by coin to those with one, never over their room. What then remains stays unsold.
fn give_rest(parts: &mut [(Buyer, i64)], rooms: &[i64], mut rest: i64) {
    for (part, &room) in parts.iter_mut().zip(rooms) {
        if part.1 == 0 && room.min(rest) >= LEAST_BOND_PART {
            part.1 = LEAST_BOND_PART;
            rest -= LEAST_BOND_PART;
        }
    }
    while rest > 0 {
        let open = parts.iter().zip(rooms);
        let open = open.filter(|(p, &room)| p.1 > 0 && p.1 < room).count() as i64;
        if open == 0 {
            return;
        }
        let rounds = (rest / open).max(1);
        for (part, &room) in parts.iter_mut().zip(rooms).filter(|(p, _)| p.1 > 0) {
            let more = rounds.min(room - part.1).min(rest).max(0);
            part.1 += more;
            rest -= more;
        }
    }
}

/// Who would take how much of a sale of `amount`, in the order they pay: the postal bank first
/// for a new issue of its own state (rule N6), up to what it can pay, then every buyer by the
/// share of its offer, each 0 or at least `LEAST_BOND_PART`. On a resale the rest goes to buyers
/// with room (`give_rest`). The week's offers are built (`offers_of`). On a new issue no part falls
/// as `amount` grows.
fn subscription(
    world: &WorldState,
    offers: &BondOffers,
    config: &SimulationConfig,
    (issuer, nation): (i32, i32),
    (payee, amount): (Account, i64),
    resale: bool,
) -> Vec<(Buyer, i64)> {
    // Under one gold nobody takes a part.
    let blocked = !resale && world.get::<GroupTable>().blocks_new_business(issuer);
    if blocked || amount < LEAST_BOND_PART {
        return Vec::new();
    }
    let mut buyers = bond_buyers(world, offers, nation, issuer, resale);
    buyers.retain(|b| b.payer() != payee);
    let mut offered: i64 = buyers.iter().map(|b| b.offer(offers)).sum();
    let sentiment = if issuer >= 0 && offered >= LEAST_BOND_PART {
        buyer_sentiment(world, config, nation, Some(issuer))
    } else {
        0
    };
    let mut want = amount.min(willing(offered, sentiment));
    if want < LEAST_BOND_PART {
        return Vec::new();
    }
    let mut parts = Vec::new();
    // What the postal bank took first comes off its offer and its coins for its later share.
    let mut first: Option<(i32, i64)> = None;
    let postal = world
        .try_get::<PrivateBanks>()
        .and_then(|b| b.postal.get(nation as usize).copied());
    if let Some(postal) = postal.filter(|&p| !resale && issuer < 0 && p >= 0) {
        let buyer = Buyer::Group(postal);
        let part = sold_part(want.min(buyer.available(world, offers)));
        parts.push((buyer, part));
        (want, offered) = (want - part, offered - buyer.offer(offers));
        first = Some((postal, part));
    }
    if want > 0 && offered > 0 {
        let share =
            |offer: i64| (i128::from(want) * i128::from(offer) / i128::from(offered)) as i64;
        for buyer in buyers {
            let taken = match (buyer, first) {
                (Buyer::Group(g), Some((postal, part))) if g == postal => part,
                _ => 0,
            };
            let coins = (buyer.coins(world) - taken).max(0);
            let left = (buyer.offer(offers) - taken).max(0);
            parts.push((buyer, sold_part(share(left).min(left).min(coins))));
        }
    }
    if resale {
        let rooms: Vec<i64> = parts
            .iter()
            .map(|(b, _)| b.available(world, offers))
            .collect();
        let rest = want - parts.iter().map(|part| part.1).sum::<i64>();
        give_rest(&mut parts, &rooms, rest);
    }
    parts.retain(|part| part.1 > 0);
    parts
}

/// A buyer's part, or nothing under `LEAST_BOND_PART`: that much of the sale stays unsold.
fn sold_part(part: i64) -> i64 {
    if part < LEAST_BOND_PART {
        0
    } else {
        part
    }
}

/// Who would take how much of an issue of `amount`, as (holder, coins): the split `raise_as`
/// pays by. `resale` and `payee` choose the buyers as there. The caller has built the week's
/// offers (`offers_of`).
pub fn allotment(
    world: &WorldState,
    offers: &BondOffers,
    config: &SimulationConfig,
    (issuer, nation): (i32, i32),
    (payee, amount): (Account, i64),
    resale: bool,
) -> Vec<(i32, i64)> {
    subscription(
        world,
        offers,
        config,
        (issuer, nation),
        (payee, amount),
        resale,
    )
    .into_iter()
    .map(|(buyer, coins)| (buyer.bond_holder(), coins))
    .collect()
}

fn raise_as(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    (turn, issuer, nation): (i32, i32, i32),
    (payee, amount): (Account, i64),
    from: Option<usize>,
) -> i64 {
    let resale = from.is_some();
    let kind = if resale {
        TransferKind::Transfer
    } else {
        TransferKind::BondIssue
    };
    if !resale && world.get::<GroupTable>().blocks_new_business(issuer) {
        return 0;
    }
    offers_of(offers, world, config, turn);
    let sale = (payee, amount);
    let parts = subscription(world, offers, config, (issuer, nation), sale, resale);
    if parts.is_empty() {
        return 0;
    }
    // One issue only appends holdings; no row can move until this local index is dropped.
    let mut rows = world.get::<BondTable>().issue_rows(issuer, world.probe());
    let mut raised = 0;
    for (buyer, want) in parts {
        let part = buyer.pay(world, offers, (payee, want), kind);
        if part <= 0 {
            continue;
        }
        let (bonds, holder) = (world.get_mut::<BondTable>(), buyer.bond_holder());
        match from {
            Some(from) => bonds.move_holding(from, holder, part, &mut rows),
            None => bonds.add_issued(issuer, holder, part, &mut rows),
        }
        raised += part;
    }
    if kind == TransferKind::BondIssue {
        crate::stats::bond_evidence::record(
            world,
            issuer,
            crate::stats::bond_evidence::Change::Issue,
            raised,
        );
    }
    raised
}

/// C# `BondDesk.CompanyRoom`: how far a company may still borrow on its facilities.
pub fn company_room(config: &SimulationConfig, facilities_value: i64, debt: i64) -> i64 {
    (config.company_debt_share.mul_int(facilities_value) - debt).max(0)
}

/// What each company's facilities are worth and what it owes on bonds (C# `CompanyRooms`),
/// refreshed before each use.
#[derive(Clone, Debug, Default)]
pub struct CompanyRooms {
    value: Vec<i64>,
    debt: Vec<i64>,
}

impl CompanyRooms {
    #[cfg(feature = "testing")]
    pub(crate) fn live_rooms(&self) -> Vec<i64> {
        // Growth reserves 64 slots. Absent groups and zero-filled slack are equivalent.
        let mut rows: Vec<_> = self
            .value
            .iter()
            .zip(&self.debt)
            .flat_map(|(&v, &d)| [v, d])
            .collect();
        while rows.ends_with(&[0, 0]) {
            rows.truncate(rows.len() - 2);
        }
        rows
    }

    /// C# `Refresh`.
    pub fn refresh(&mut self, world: &WorldState, db: &GameDatabase) {
        let groups = world.get::<GroupTable>().count();
        if self.value.len() < groups {
            self.value = vec![0; groups + 64];
            self.debt = vec![0; groups + 64];
        }
        self.value.fill(0);
        self.debt.fill(0);
        let facilities = world.get::<FacilityTable>();
        for f in 0..facilities.count() {
            if facilities.group[f] >= 0 && facilities.owner[f] == OWNER_NPC {
                self.value[facilities.group[f] as usize] += facility_value(db, facilities, f);
            }
        }
        let bonds = world.get::<BondTable>();
        for r in 0..bonds.count() {
            if bonds.issuer[r] >= 0 {
                self.debt[bonds.issuer[r] as usize] += bonds.face[r];
            }
        }
    }

    /// C# `Room`.
    pub fn room(&mut self, config: &SimulationConfig, group: usize) -> i64 {
        self.reach(group);
        company_room(config, self.value[group], self.debt[group])
    }

    /// C# `AddDebt`.
    pub fn add_debt(&mut self, group: usize, face: i64) {
        self.reach(group);
        self.debt[group] += face;
    }

    /// C# `AddValue`.
    pub fn add_value(&mut self, group: usize, value: i64) {
        self.reach(group);
        self.value[group] += value;
    }

    /// A group founded since the last refresh has no facilities and no debt yet.
    fn reach(&mut self, group: usize) {
        if group >= self.value.len() {
            self.value.resize(group + 64, 0);
            self.debt.resize(group + 64, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::probed;
    use crate::Simulation;

    #[test]
    fn intermediation_group_cash_is_reserved_for_operations() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let groups = ctx.world.get_mut::<GroupTable>();
        let node = groups.node[0];
        let trading = groups.add(KIND_TRADING_COMPANY, node, -1, 1_000_000, false) as usize;
        let carrier = groups.add(KIND_CARRIER, node, -1, 1_000_000, false) as usize;
        let estate = groups.add(
            super::super::groups::KIND_COMPANY_ESTATE,
            node,
            -1,
            1_000_000,
            false,
        );
        let mut offers = BondOffers::default();
        let config = &ctx.services.database.config;
        offers_of(&mut offers, &ctx.world, config, 1);
        assert_eq!(offers.groups[trading], 0);
        assert_eq!(offers.groups[carrier], 0);
        assert_eq!(offers.groups[estate as usize], 0);
        let records = ctx.world.journal.records().len();
        assert_eq!(
            raise(
                &mut ctx.world,
                &mut offers,
                config,
                1,
                estate,
                0,
                (Account::Group(estate), 100)
            ),
            0
        );
        assert_eq!(ctx.world.journal.records().len(), records);
    }

    #[test]
    fn a_group_founded_after_the_offers_waits_for_the_next_turn() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let config = &ctx.services.database.config;
        let world = &mut ctx.world;
        let mut offers = BondOffers::default();
        offers_of(&mut offers, world, config, 1);
        let node = world.get::<GroupTable>().node[0];
        let kind = super::super::groups::KIND_COMPANY;
        let founded: Vec<i32> = (0..100)
            .map(|_| {
                let groups = world.get_mut::<GroupTable>();
                groups.add(kind, node, -1, 1_000_000_000, false)
            })
            .collect();
        let last = Buyer::Group(founded[99]);
        let payment = (Account::Group(0), 100);
        assert_eq!(last.available(world, &offers), 0);
        assert_eq!(
            last.pay(world, &mut offers, payment, TransferKind::Transfer),
            0
        );
        offers_of(&mut offers, world, config, 2);
        assert_eq!(offers.groups.len(), world.get::<GroupTable>().count());
        assert!(last.available(world, &offers) > 0);
        assert_eq!(
            last.pay(world, &mut offers, payment, TransferKind::Transfer),
            100
        );
    }

    #[test]
    fn wholesaler_cash_is_reserved_for_trade() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let groups = ctx.world.get_mut::<GroupTable>();
        let node = groups.node[0];
        let seller = groups.add_wholesaler(node) as usize;
        assert_eq!(groups.cash[seller], 0);
        groups.cash[seller] = 1_000_000;
        let mut offers = BondOffers::default();
        offers_of(&mut offers, &ctx.world, &ctx.services.database.config, 1);
        assert_eq!(offers.groups[seller], 0);
    }

    #[test]
    fn news_changes_bond_subscription_and_household_share_purchases() {
        use crate::stats::news::{Article, ArticleKind, Issue, Paper};
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let world = &mut ctx.world;
        let config = &ctx.services.database.config;
        let purses = world.get::<PurseState>();
        let nation = purses.node_float[world.get::<GroupTable>().node[0] as usize];
        let continent = purses.continent_of(nation as usize);
        let node = purses.nation_nodes[nation as usize]
            .iter()
            .copied()
            .find(|&node| world.household_account_node(node) == node)
            .unwrap() as usize;
        // Households buy resold bonds only through the funds (Plan 4a P3): a company buys them.
        let seat = world.get::<GroupTable>().node[0];
        let buyer = world.get_mut::<GroupTable>().add(
            super::super::groups::KIND_COMPANY,
            seat,
            -1,
            1000,
            false,
        );
        let (_, mut offers) = no_offers(world);
        offers.houses[node] = 100;
        offers.groups[buyer as usize] = 1000;
        world.get_mut::<HouseholdCash>().cash[node] = 100;
        assert_eq!(
            resale_offered(&mut offers, world, config, 0, nation, 0),
            1000
        );
        let paper = Paper::Gazette;
        let article = Article {
            paper,
            continent,
            subject: Some(0),
            kind: ArticleKind::Contract,
            sentiment: -500,
            nation: None,
        };
        world.newspapers.issues.insert(
            (continent, paper),
            Issue {
                turn: 0,
                articles: vec![article],
            },
        );
        assert_eq!(
            resale_offered(&mut offers, world, config, 0, nation, 0),
            500
        );
        let bonds = world.get_mut::<BondTable>();
        bonds.add(0, group_holder(0), 1000);
        let from = bonds.count() - 1;
        assert_eq!(
            resell(
                world,
                &mut offers,
                config,
                (0, 0, nation),
                (Account::Group(0), 500),
                from
            ),
            500
        );
        let sentiment = buyer_sentiment(world, config, nation, Some(0));
        assert_eq!(
            take_for_security(
                world,
                &mut offers,
                config,
                0,
                nation,
                (Account::Group(0), 100, 10),
                (TransferKind::ShareIssue, sentiment)
            ),
            50
        );
        assert_eq!(world.get::<HouseholdCash>().cash[node], 50);
    }

    /// A company with `coins` over what the desk leaves it.
    fn saver(world: &mut WorldState, config: &SimulationConfig, coins: i64) -> usize {
        let kind = super::super::groups::KIND_COMPANY;
        let kept = i64::from(config.bond_group_keep_times) * group_start_cash(config, kind);
        let groups = world.get_mut::<GroupTable>();
        let seat = groups.node[0];
        groups.add(kind, seat, -1, kept + coins, false) as usize
    }

    #[test]
    fn who_would_save_less_than_the_least_deposit_keeps_it() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let least_idle = LEAST_DEPOSIT * 1000 / 5;
        assert_eq!(config.bond_buy_share, fes_core::Fx::from_permille(5));
        let groups = [least_idle * 99 / 100, least_idle].map(|idle| saver(world, config, idle));
        let purses = world.get::<PurseState>();
        let mut nodes = purses.nation_nodes[0].iter().copied();
        let towns = [nodes.next().unwrap(), nodes.next().unwrap()];
        for (town, idle) in towns.into_iter().zip([least_idle * 99 / 100, least_idle]) {
            let had = 1 << 40;
            world.get_mut::<HouseholdCash>().cash[town as usize] = had;
            let kept = had - idle_money(world, config, town);
            world.get_mut::<HouseholdCash>().cash[town as usize] = kept + idle;
        }
        let placing = depositors(world, config);
        let placed = |holder| {
            let mut rows = placing.iter();
            rows.find(|row| row.0 == holder).map(|row| row.2)
        };
        let group = |g: usize| placed(Account::Group(g as i32));
        let town = |node| placed(Account::Households(node));
        assert_eq!(groups.map(group), [None, Some(LEAST_DEPOSIT)]);
        assert_eq!(towns.map(town), [None, Some(LEAST_DEPOSIT)]);
    }

    #[test]
    fn a_part_under_the_least_bond_part_stays_unsold() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let buyers = [900, 100, 99].map(|coins| (saver(world, config, coins), coins));
        let (nation, mut offers) = no_offers(world);
        for (buyer, coins) in buyers {
            offers.groups[buyer] = coins;
        }
        let rows = world.get::<BondTable>().count();
        let payment = (Account::Group(0), 1099);
        let raised = raise(world, &mut offers, config, 0, 0, nation, payment);
        assert_eq!(raised, 1000);
        let left = buyers.map(|(buyer, _)| offers.groups[buyer]);
        assert_eq!(left, [0, 0, 99]);
        assert_eq!(world.get::<BondTable>().count(), rows + 2);
    }

    /// The nation of the first group with 7 coins on offer from each of three towns.
    fn three_towns(world: &mut WorldState) -> (i32, [usize; 3], BondOffers) {
        let (nation, mut offers) = no_offers(world);
        let purses = world.get::<PurseState>();
        let towns: Vec<usize> = purses.nation_nodes[nation as usize]
            .iter()
            .filter(|&&node| world.household_account_node(node) == node)
            .map(|&node| node as usize)
            .take(3)
            .collect();
        let towns: [usize; 3] = towns.try_into().expect("three towns");
        for town in towns {
            offer(world, &mut offers, town, 7);
        }
        (nation, towns, offers)
    }

    /// The nation of the first group and a week in which nobody offers anything.
    fn no_offers(world: &WorldState) -> (i32, BondOffers) {
        let groups = world.get::<GroupTable>();
        let offers = BondOffers {
            turn: 0,
            houses: vec![0; world.get::<HouseholdCash>().cash.len()],
            groups: vec![0; groups.count()],
            funds: vec![0; world.get::<FundTable>().count()],
        };
        let nation = world.get::<PurseState>().node_float[groups.node[0] as usize];
        (nation, offers)
    }

    /// The groups of `nation` that buy resold bonds when they have coins.
    fn possible_buyers(world: &WorldState, nation: i32) -> Vec<Buyer> {
        let (_, mut offers) = no_offers(world);
        offers.groups.fill(1);
        group_subscribers(world, &offers, nation, -1, false)
    }

    /// Gives node `n` `coins` and puts all of them on offer.
    fn offer(world: &mut WorldState, offers: &mut BondOffers, n: usize, coins: i64) {
        offers.houses[n] = coins;
        world.get_mut::<HouseholdCash>().cash[n] = coins;
    }

    /// A sale to the households at a neutral report: the coins taken.
    fn sell_to_towns(
        sim: &mut Simulation,
        offers: &mut BondOffers,
        nation: i32,
        payment: (Account, i64, i64),
    ) -> i64 {
        let ctx = sim.context_mut();
        let config = &ctx.services.database.config;
        let decision = (TransferKind::ShareIssue, 0);
        take_for_security(&mut ctx.world, offers, config, 0, nation, payment, decision)
    }

    #[test]
    fn a_sale_over_wide_offers_does_not_overflow() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        let (nation, towns, mut offers) = three_towns(world);
        for town in &towns[..2] {
            offer(world, &mut offers, *town, i64::MAX / 2 + 1);
        }
        let payment = (Account::Group(0), 10, 10);
        assert_eq!(sell_to_towns(&mut sim, &mut offers, nation, payment), 10);
    }

    #[test]
    fn a_wide_bond_issue_is_split_by_the_offers() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (nation, mut offers) = no_offers(&ctx.world);
        let mut buyers = possible_buyers(&ctx.world, nation);
        buyers.truncate(2);
        for (buyer, coins) in buyers.iter().zip([6_000_000_000, 4_000_000_000]) {
            let Account::Group(group) = buyer.payer() else {
                unreachable!("a group")
            };
            offers.groups[group as usize] = coins;
            ctx.world.get_mut::<GroupTable>().cash[group as usize] = coins;
        }
        let config = &ctx.services.database.config;
        let sale = (Account::BankReserve(nation), 5_000_000_000);
        let parts = allotment(&ctx.world, &offers, config, (-1, nation), sale, true);
        let halves = [3_000_000_000, 2_000_000_000];
        let holders = buyers.iter().map(|b| b.bond_holder());
        assert_eq!(parts, holders.zip(halves).collect::<Vec<_>>());
    }

    #[test]
    fn a_node_that_shares_the_account_of_a_town_adds_no_coins() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        let (nation, mut offers) = no_offers(world);
        let (node, core) = world.get::<PurseState>().nation_nodes[nation as usize]
            .iter()
            .map(|&node| (node, world.household_account_node(node)))
            .find(|&(node, core)| node != core)
            .expect("a node without an account of its own");
        for n in [node, core] {
            offer(world, &mut offers, n as usize, 10);
        }
        let mut sell = |sim: &mut Simulation, coins, price| {
            let payment = (Account::Group(0), coins, price);
            let taken = sell_to_towns(sim, &mut offers, nation, payment);
            (taken, offers.houses[core as usize])
        };
        let left = |sim: &Simulation| sim.world().get::<HouseholdCash>().cash[core as usize];
        assert_eq!(sell(&mut sim, 15, 15), (0, 10), "10 coins buy no share");
        assert_eq!(left(&sim), 10);
        assert_eq!(sell(&mut sim, 15, 5), (10, 0));
        assert_eq!(left(&sim), 0);
    }

    #[test]
    fn a_town_that_sells_does_not_buy_from_itself() {
        let mut sim = crate::stats::journal_tests::fixture();
        let (nation, towns, mut offers) = three_towns(&mut sim.context_mut().world);
        let payment = (Account::Households(towns[0] as i32), 14, 7);
        assert_eq!(sell_to_towns(&mut sim, &mut offers, nation, payment), 14);
        let cash = &sim.world().get::<HouseholdCash>().cash;
        assert_eq!(towns.map(|t| cash[t]), [21, 0, 0]);
        assert_eq!(towns.map(|t| offers.houses[t]), [7, 0, 0]);
    }

    #[test]
    fn a_price_of_nothing_sells_nothing() {
        for price in [0, -5] {
            let mut sim = crate::stats::journal_tests::fixture();
            let (nation, _, mut offers) = three_towns(&mut sim.context_mut().world);
            let payment = (Account::Group(0), 10, price);
            assert_eq!(sell_to_towns(&mut sim, &mut offers, nation, payment), 0);
        }
    }

    #[test]
    fn a_sale_below_its_minimum_moves_nothing() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let (nation, towns, mut offers) = three_towns(world);
        let decision = (TransferKind::ShareIssue, 0);
        let mut sell = |world: &mut WorldState, minimum| {
            let payment = (Account::Group(0), 19, 10);
            let taken = take_for_security_above(
                world,
                &mut offers,
                config,
                0,
                nation,
                payment,
                decision,
                minimum,
            );
            let cash = &world.get::<HouseholdCash>().cash;
            (taken, towns.map(|t| (cash[t], offers.houses[t])))
        };
        assert_eq!(sell(world, 11), (0, [(7, 7); 3]));
        assert_eq!(sell(world, 10).0, 10);
    }

    #[test]
    fn a_bad_report_and_a_town_short_of_coins_still_sell_whole_units() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let (nation, towns, mut offers) = three_towns(world);
        world.get_mut::<HouseholdCash>().cash[towns[0]] = 1;
        let payment = (Account::Group(0), 21, 5);
        let decision = (TransferKind::ShareIssue, -500);
        let taken = take_for_security(world, &mut offers, config, 0, nation, payment, decision);
        assert_eq!(taken, 10, "half of the 21 on offer, in whole units");
        assert_eq!(towns.map(|t| offers.houses[t]), [6, 2, 3]);
    }

    /// Coins of a node without an account of its own are booked on its town.
    #[test]
    fn only_a_node_with_its_own_account_holds_coins_and_offers() {
        let mut sim = crate::stats::journal_tests::fixture();
        for week in 0..30 {
            let ctx = sim.context();
            let (world, config) = (&ctx.world, &ctx.services.database.config);
            let mut offers = BondOffers::default();
            offers_of(&mut offers, world, config, ctx.turn());
            let cash = &world.get::<HouseholdCash>().cash;
            for n in (0..cash.len()).filter(|&n| world.household_account_node(n as i32) != n as i32)
            {
                assert_eq!((cash[n], offers.houses[n]), (0, 0), "week {week}, node {n}");
            }
            sim.step().unwrap();
        }
    }

    #[test]
    fn one_share_is_sold_where_the_towns_offer_enough_together() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let (nation, towns, mut offers) = three_towns(world);
        let mut sell = |world: &mut WorldState, coins, price| {
            let payment = (Account::Group(0), coins, price);
            let decision = (TransferKind::ShareIssue, 0);
            take_for_security(world, &mut offers, config, 0, nation, payment, decision)
        };
        assert_eq!(sell(world, 10, 10), 10, "one share of 10 coins");
        let left = |world: &WorldState| towns.map(|t| world.get::<HouseholdCash>().cash[t]);
        assert_eq!(left(world), [3, 4, 4]);
        assert_eq!(
            sell(world, 100, 10),
            10,
            "a second share, no part of a third"
        );
        assert_eq!(left(world).iter().sum::<i64>(), 1);
        assert_eq!(sell(world, 100, 10), 0);
    }

    #[test]
    fn a_town_short_of_coins_leaves_its_part_to_the_others() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let (nation, towns, mut offers) = three_towns(world);
        world.get_mut::<HouseholdCash>().cash[towns[0]] = 1;
        let payment = (Account::Group(0), 15, 5);
        let decision = (TransferKind::ShareIssue, 0);
        let taken = take_for_security(world, &mut offers, config, 0, nation, payment, decision);
        assert_eq!(taken, 15);
        assert_eq!(towns.map(|t| offers.houses[t]), [6, 0, 0]);
    }

    #[test]
    fn issue_index_matches_reverse_scan_and_rebuilds_after_removal() {
        let mut seed = BondTable::default();
        // Duplicate holdings are legal in a loaded table: Add must update the last one.
        for (issuer, holder) in [(0, 3), (1, 3), (0, -2), (0, 3), (-1, 3)] {
            seed.issuer.push(issuer);
            seed.holder.push(holder);
            seed.face.push(10);
            seed.interest.push(2);
            seed.behind_weeks.push(1);
            seed.overdue.push(0);
        }
        for issuer in [0, 1, -1, 7] {
            let (mut indexed, mut scanned) = (seed.clone(), seed.clone());
            for round in 0..3 {
                check_issue(&mut indexed, &mut scanned, issuer);
                indexed.remove_row_swap_back(round);
                scanned.remove_row_swap_back(round);
            }
        }
    }

    fn check_issue(indexed: &mut BondTable, scanned: &mut BondTable, issuer: i32) {
        let mut rows = indexed.issue_rows(issuer, &Probe::default());
        for (holder, face) in [(3, 5), (-2, 7), (99, 11), (99, 0), (3, -1)] {
            scanned.add(issuer, holder, face);
            indexed.add_issued(issuer, holder, face, &mut rows);
            assert_eq!(indexed, scanned);
        }
    }

    /// Three companies of one nation that offer 5, 7 and 11 gold, the second with only 4 left.
    fn three_companies(world: &mut WorldState) -> (i32, BondOffers, Vec<(i32, i64)>) {
        let (nation, mut offers) = no_offers(world);
        let buyers = possible_buyers(world, nation);
        let mut rooms = Vec::new();
        for (buyer, (offer, coins)) in buyers.iter().zip([(500, 900), (700, 400), (1100, 1100)]) {
            let Account::Group(group) = buyer.payer() else {
                unreachable!("a group")
            };
            offers.groups[group as usize] = offer;
            world.get_mut::<GroupTable>().cash[group as usize] = coins;
            rooms.push((buyer.bond_holder(), offer.min(coins)));
        }
        assert_eq!(rooms.len(), 3);
        (nation, offers, rooms)
    }

    #[test]
    fn a_resale_gives_its_rest_to_buyers_with_room() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (nation, offers, rooms) = three_companies(&mut ctx.world);
        let config = &ctx.services.database.config;
        let split = |amount| {
            let sale = (Account::BankReserve(nation), amount);
            let parts = allotment(&ctx.world, &offers, config, (-1, nation), sale, true);
            let of = |holder| parts.iter().find(|p| p.0 == holder).map_or(0, |p| p.1);
            rooms.iter().map(|r| of(r.0)).collect::<Vec<_>>()
        };
        for amount in 0..2600 {
            let parts = split(amount);
            let unsold = amount.min(2300) - parts.iter().sum::<i64>();
            assert!(unsold >= 0, "{amount}: {parts:?}");
            for (&part, &(_, room)) in parts.iter().zip(&rooms) {
                assert!(part == 0 || part >= LEAST_BOND_PART, "{amount}: {parts:?}");
                assert!(part <= room, "{amount}: {parts:?}");
                assert!(part == 0 || part == room || unsold == 0);
                assert!(part > 0 || unsold < LEAST_BOND_PART, "{amount}: {parts:?}");
            }
        }
        assert_eq!(split(99), [0, 0, 0]);
        assert_eq!(split(100), [100, 0, 0]);
        // 54, 76 and 119 by the offers: a gold to the first, then 31 coins between the two.
        assert_eq!(split(250), [116, 0, 134]);
        // 434, 608 (400 coins left) and 956 by the offers.
        assert_eq!(split(2000), [500, 400, 1100]);
    }

    #[test]
    fn a_sale_asks_only_the_groups_with_coins_on_offer() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (nation, offers, rooms) = three_companies(&mut ctx.world);
        let sale = (Account::BankReserve(nation), 1_000);
        let (parts, counters) = probed(ctx, |ctx| {
            let config = &ctx.services.database.config;
            allotment(&ctx.world, &offers, config, (-1, nation), sale, true)
        });
        assert_eq!(parts.len(), rooms.len());
        if cfg!(feature = "probe") {
            assert_eq!(counters[Counter::BondGroupsAsked.label()], 3);
        }
    }

    #[test]
    fn an_issue_without_a_taker_reads_no_bond() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (nation, mut offers) = no_offers(&ctx.world);
        ctx.world.get_mut::<BondTable>().add(0, 1, 100);
        let (raised, counters) = probed(ctx, |ctx| {
            let config = &ctx.services.database.config;
            let payment = (Account::Group(0), 1_000);
            raise(&mut ctx.world, &mut offers, config, 0, 0, nation, payment)
        });
        assert_eq!(raised, 0);
        if cfg!(feature = "probe") {
            assert_eq!(counters[Counter::BondRowsRead.label()], 0);
        }
    }

    #[test]
    fn a_new_issue_leaves_its_rest() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (nation, offers, rooms) = three_companies(&mut ctx.world);
        let config = &ctx.services.database.config;
        let groups = ctx.world.get::<GroupTable>();
        let issuer = (0..groups.count() as i32)
            .find(|&g| {
                !groups.blocks_new_business(g) && rooms.iter().all(|r| r.0 != group_holder(g))
            })
            .expect("an issuer apart from the buyers");
        for amount in 0..2600 {
            let sale = (Account::BankReserve(nation), amount);
            let parts = allotment(&ctx.world, &offers, config, (issuer, nation), sale, false);
            let floors = [500, 700, 1100].map(|offer| amount.min(2300) * offer / 2300);
            let expected: Vec<(i32, i64)> = rooms
                .iter()
                .zip(floors)
                .map(|(&(holder, room), part)| (holder, part.min(room)))
                .filter(|part| part.1 >= LEAST_BOND_PART)
                .collect();
            assert_eq!(parts, expected, "{amount}");
        }
    }

    #[test]
    fn a_rest_goes_by_the_gold_then_coin_by_coin() {
        let buyers = [0, 1, 2, 3].map(Buyer::Group);
        let mut rng = fes_core::DetRandom::new(5);
        let mut unsold = 0;
        for round in 0..2000 {
            let rooms = [(); 4].map(|()| i64::from(rng.next_int(400)));
            let start = rooms.map(|room| sold_part(i64::from(rng.next_int(400)).min(room)));
            let rest = i64::from(rng.next_int(700));
            let mut parts: Vec<(Buyer, i64)> = buyers.into_iter().zip(start).collect();
            give_rest(&mut parts, &rooms, rest);
            let (mut slow, mut left) = (start, rest);
            let without =
                |slow: &[i64; 4]| (0..4).find(|&b| slow[b] == 0 && rooms[b] >= LEAST_BOND_PART);
            while let Some(b) = without(&slow).filter(|_| left >= LEAST_BOND_PART) {
                slow[b] = LEAST_BOND_PART;
                left -= LEAST_BOND_PART;
            }
            for turn in 0..4 * rest as usize {
                let b = turn % 4;
                let coin = i64::from(left > 0 && slow[b] > 0 && slow[b] < rooms[b]);
                slow[b] += coin;
                left -= coin;
            }
            let given: Vec<i64> = parts.iter().map(|p| p.1).collect();
            assert_eq!(given, slow, "round {round}: {rooms:?} {start:?} {rest}");
            unsold += usize::from(left > 0);
        }
        assert!(unsold > 100, "{unsold} rounds leave a rest");
    }
}
