//! Share counts of facilities and ventures (Plan 4a Task 10A, spec K2–K8, K10, K11).
use super::{Desk, IssueRight, ShareCapital, ShareChange, ShareChangeRecord, ShareIssuer};
use crate::agents::asset_prices::{
    asking_price, households_holder, share_fundamental, share_price, take_issue, venture_price,
    Refs, PLAYER_HOLDER,
};
use crate::agents::bond_buyer::Buyer;
use crate::agents::bond_desk::offers_of;
use crate::agents::companies::owner_stopped;
use crate::agents::credit::BondOffers;
use crate::agents::credit_system::working_cash_need;
use crate::agents::investing::holder_purse;
use crate::agents::loans::find_npc_loan;
use crate::agents::local_rule::farm::is_lords_farm;
use crate::agents::money_ledger::transfer_to_nation_households;
use crate::agents::private_banks::deposits::pay_player;
use crate::agents::private_banks::fund::{
    fund_bank, fund_holder, raise_bank_fund_coins, FundTable, FundVentureShares,
};
use crate::agents::private_banks::types::share_buyers;
use crate::agents::share_income::{with_income, Holding};
use crate::agents::ventures::venture_fundamental;
use crate::agents::{FacilityTable, NpcLoanTable, ShareTable, ShortTable, VentureTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::SimulationConfig;

/// Shares outstanding of `issuer`; a company not yet counted has its starting count.
pub fn outstanding(world: &WorldState, config: &SimulationConfig, issuer: ShareIssuer) -> i64 {
    let capital = world.try_get::<ShareCapital>();
    match issuer {
        ShareIssuer::Company(group) => world
            .get::<crate::agents::companies::Companies>()
            .get(group)
            .map_or(0, |c| c.shares),
        ShareIssuer::Bank(bank) => {
            world
                .get::<crate::agents::PrivateBanks>()
                .shares_outstanding[bank as usize]
        }
        ShareIssuer::Facility(f) => i64::from(
            capital
                .and_then(|c| c.facility_shares.get(f as usize).copied())
                .unwrap_or(config.facility_shares),
        ),
        ShareIssuer::Venture(v) => i64::from(
            capital
                .and_then(|c| c.venture_shares.get(v as usize).copied())
                .unwrap_or(config.venture_shares),
        ),
    }
}

/// The count every company starts with.
fn starting_count(config: &SimulationConfig, issuer: ShareIssuer) -> i64 {
    match issuer {
        ShareIssuer::Venture(_) => i64::from(config.venture_shares),
        _ => i64::from(config.facility_shares),
    }
}

/// `short.max_lent_shares` read as a part of the starting count (K7); a farm of a house has no
/// shares on the market to lend.
pub fn lent_share_limit(world: &WorldState, config: &SimulationConfig, issuer: ShareIssuer) -> i64 {
    if matches!(issuer, ShareIssuer::Company(_))
        || matches!(issuer, ShareIssuer::Facility(f) if unlisted(world, f as usize))
    {
        return 0;
    }
    i64::from(config.short_max_lent_shares) * outstanding(world, config, issuer)
        / starting_count(config, issuer).max(1)
}

/// The most shares of `f` that holders other than its group may hold (K4).
pub fn outside_cap(world: &WorldState, config: &SimulationConfig, f: usize) -> i64 {
    outstanding(world, config, ShareIssuer::Facility(f as i32))
        * i64::from(config.facility_max_outside_permille)
        / 1000
}

/// The loans against facility `f`: its NPC bank loan (K3a). A player's loans are secured on all
/// the player has, not on one facility.
pub fn facility_debt(world: &WorldState, f: usize) -> i64 {
    find_npc_loan(world, f as i32).map_or(0, |row| world.get::<NpcLoanTable>().balance[row])
}

fn shorted(world: &WorldState, venture: bool, asset: i32) -> i64 {
    world.get::<ShortTable>().total_held(venture, asset)
}

/// The shares of `f` holders outside its group really own: the rows less the shares sold short,
/// which the households' row holds as well.
fn real_outside(world: &WorldState, f: usize) -> i64 {
    let fi = f as i32;
    i64::from(world.get::<ShareTable>().outside(fi)) - shorted(world, false, fi)
}

fn unlisted(world: &WorldState, f: usize) -> bool {
    is_lords_farm(world, f)
        || crate::agents::companies::shares::joint(world, world.get::<FacilityTable>().group[f])
}

/// The shares the group may still let go before the outside cap (K4), the shares sold
/// short not counted; none for a house farm or a joint-stock company.
pub fn listing_room(world: &WorldState, config: &SimulationConfig, f: usize) -> i64 {
    if unlisted(world, f) {
        return 0;
    }
    (outside_cap(world, config, f) - real_outside(world, f)).max(0)
}

/// The group's own shares of `f`: those outstanding no row really holds.
pub fn own_shares(world: &WorldState, config: &SimulationConfig, f: usize) -> i64 {
    outstanding(world, config, ShareIssuer::Facility(f as i32)) - real_outside(world, f)
}

/// The part of `group`'s facilities that holders outside it own, at the price without the
/// premium, the shares sold short left out (K11).
pub fn outside_equity(world: &WorldState, r: Refs, group: i32) -> i64 {
    let facilities = world.get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| facilities.group[f] == group)
        .map(|f| real_outside(world, f).max(0) * share_fundamental(world, r, f))
        .sum()
}

/// The changes of `group`'s facility shares in the quarter that ends at `turn` (K11).
pub fn quarterly_share_changes(
    world: &WorldState,
    group: i32,
    turn: i32,
) -> Vec<ShareChangeRecord> {
    let start = turn - WEEKS_PER_QUARTER;
    world.try_get::<ShareCapital>().map_or(Vec::new(), |c| {
        c.records
            .iter()
            .filter(|r| r.group == group && r.turn > start && r.turn <= turn)
            .copied()
            .collect()
    })
}

/// Whether `group` wrote off a facility's shares in the last four quarters (K11).
pub fn wrote_off_lately(world: &WorldState, group: i32, turn: i32) -> bool {
    world.try_get::<ShareCapital>().is_some_and(|c| {
        c.records.iter().any(|r| {
            r.group == group
                && r.change == ShareChange::WriteOff as u8
                && r.turn > turn - 4 * WEEKS_PER_QUARTER
        })
    })
}

/// Pays `amount` from `payer` to a share holder by its id; returns what was paid.
pub(crate) fn pay_share_holder(
    world: &mut WorldState,
    nation: i32,
    (payer, holder): (Account, i32),
    amount: i64,
    kind: TransferKind,
) -> i64 {
    if amount <= 0 {
        return 0;
    }
    if holder == PLAYER_HOLDER {
        pay_player(world, nation, payer, amount, kind)
    } else if let Some(bank) = fund_bank(holder) {
        transfer(world, payer, Account::BankFund(bank), amount, kind)
    } else if let Some(purse) = holder_purse(holder) {
        transfer(world, payer, purse, amount, kind)
    } else if holder < 0 {
        transfer_to_nation_households(world, -1 - holder, payer, amount, kind)
    } else {
        transfer(world, payer, Account::Group(holder), amount, kind)
    }
}

/// Takes `amount` owed on `seller`'s short for the nation's households (K7, K9a): the player's
/// from their demand deposit at private bank `bank`, the bank lending what the deposit lacks from
/// its own capital as far as it can (Change B); a fund's from its own coins as far as they go,
/// after selling its holdings for coins, with no loan (DEC-152 S3). `dividend` marks a dividend
/// owed on the shares, as against a residual or a remainder. Returns what was paid.
pub(crate) fn pay_for_short(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
    (seller, bank, households): (i32, i32, i32),
    amount: i64,
    dividend: bool,
) -> i64 {
    use crate::agents::private_banks::deposits::{player_deposit_in, take_claim};
    use crate::agents::private_banks::fund::raise_bank_fund_coins;
    use crate::agents::private_banks::lender::LenderId;
    use crate::agents::shorts::{has_households, lend_to_player, purse_of_bank, short_loan_room};
    // With no one to pay, nothing is paid: no loan is made and no fund holding is sold.
    if amount <= 0 || bank < 0 || !has_households(world, households) {
        return 0;
    }
    if seller != PLAYER_HOLDER {
        raise_bank_fund_coins(world, offers, (r, turn), bank, amount);
        let fund = Account::BankFund(bank);
        let coins = amount.min(fund.spendable(world).unwrap_or(0).max(0));
        let kind = TransferKind::Transfer;
        return transfer_to_nation_households(world, households, fund, coins, kind);
    }
    let vault = Account::BankVault(bank);
    let from_deposit = amount.min(player_deposit_in(world, vault).max(0));
    let kind = TransferKind::Transfer;
    let paid = transfer_to_nation_households(world, households, vault, from_deposit, kind);
    take_claim(world, vault, paid);
    let loan = (amount - paid).min(short_loan_room(world, r, bank));
    // The bank lends to the player, who pays the households (as `shorts::buy_back`).
    let player = purse_of_bank(world, bank);
    let lent = transfer(
        world,
        Account::Group(bank),
        player,
        loan,
        TransferKind::Loan,
    );
    lend_to_player(world, &r.db.config, LenderId::bank(bank), lent);
    let passed = transfer_to_nation_households(world, households, player, lent, kind);
    if dividend {
        // A dividend paid on a short lowers the player's share income (DEC-152).
        let nation = households;
        with_income(world, |s| s.add_income(nation, -(paid + passed)));
    }
    paid + passed
}

impl ShareCapital {
    /// Gives every facility and venture there is now its row, at the starting count.
    pub(crate) fn fit(&mut self, facilities: usize, ventures: usize, config: &SimulationConfig) {
        if self.facility_shares.len() < facilities {
            self.facility_shares
                .resize(facilities, config.facility_shares);
            self.facility_reference.resize(facilities, 0);
            self.facility_change.resize(facilities, (0, 0));
            self.bankruptcy_price.resize(facilities, 0);
        }
        if self.venture_shares.len() < ventures {
            self.venture_shares.resize(ventures, config.venture_shares);
            self.venture_change.resize(ventures, (0, 0));
        }
    }

    fn count_mut(&mut self, issuer: ShareIssuer) -> Option<&mut i32> {
        match issuer {
            ShareIssuer::Facility(f) => self.facility_shares.get_mut(f as usize),
            ShareIssuer::Venture(v) => self.venture_shares.get_mut(v as usize),
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => None,
        }
    }

    fn mark(&mut self, issuer: ShareIssuer, change: ShareChange, turn: i32) {
        let slot = match issuer {
            ShareIssuer::Facility(f) => self.facility_change.get_mut(f as usize),
            ShareIssuer::Venture(v) => self.venture_change.get_mut(v as usize),
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => None,
        };
        if let Some(slot) = slot {
            *slot = (change as u8, turn);
        }
    }
}

impl<'a> Desk<'a> {
    pub(crate) fn config(&self) -> &'a SimulationConfig {
        &self.r.db.config
    }

    /// Fits the share counts to the facilities and ventures there are now.
    pub(crate) fn fit(&mut self) {
        let facilities = self.world.get::<FacilityTable>().count();
        let ventures = self.world.get::<VentureTable>().count();
        let config = &self.r.db.config;
        self.world
            .get_mut::<ShareCapital>()
            .fit(facilities, ventures, config);
    }

    pub(crate) fn count(&self, issuer: ShareIssuer) -> i64 {
        outstanding(self.world, self.config(), issuer)
    }

    /// Adds `delta` to a company's count, notes the change and its record, and tells of it.
    pub(crate) fn change_count(
        &mut self,
        issuer: ShareIssuer,
        change: ShareChange,
        delta: i64,
        coins: (i64, i64),
    ) {
        let (company_coins, player_coins) = coins;
        let turn = self.turn;
        let group = self.company_group(issuer);
        let capital = self.world.get_mut::<ShareCapital>();
        if let Some(count) = capital.count_mut(issuer) {
            *count = i32::try_from(i64::from(*count) + delta).unwrap_or(i32::MAX);
        }
        capital.mark(issuer, change, turn);
        if delta != 0 {
            let (issuer_kind, id) = issuer.code();
            capital.push_record(ShareChangeRecord {
                issuer_kind,
                issuer: id,
                group,
                change: change as u8,
                turn,
                shares: delta,
                coins: company_coins,
                ..ShareChangeRecord::default()
            });
        }
        self.announce(issuer, change, delta, player_coins);
    }

    pub(crate) fn company_group(&self, issuer: ShareIssuer) -> i32 {
        match issuer {
            ShareIssuer::Facility(f) => self.world.get::<FacilityTable>().group[f as usize],
            ShareIssuer::Company(group) => group,
            _ => -1,
        }
    }

    pub(crate) fn facility_nation(&self, f: usize) -> i32 {
        let node = self.world.get::<FacilityTable>().node[f];
        self.r.banks.nation_of(self.r.nodes, node)
    }

    fn venture_nation(&self, v: usize) -> i32 {
        let port = self.world.get::<VentureTable>().port[v];
        self.r.banks.nation_of(self.r.nodes, port)
    }

    /// Paid issue of a facility (K4): new shares at the price, the player's part set aside as a
    /// right, the rest to the nation's funds and banks as far as the cap and their offers go.
    /// Returns the coins raised now.
    pub fn paid_issue_facility(&mut self, f: usize, (payee, amount): (Account, i64)) -> i64 {
        self.fit();
        self.regroup(ShareIssuer::Facility(f as i32));
        let nation = self.facility_nation(f);
        let price = share_price(self.world, self.r, f);
        let issuer = ShareIssuer::Facility(f as i32);
        let out = self.count(issuer);
        let outside = real_outside(self.world, f);
        let permille = i64::from(self.config().facility_max_outside_permille);
        let room = (permille * out - 1000 * outside) / (1000 - permille).max(1);
        let wanted = room.min(amount / price + i64::from(amount % price > 0));
        if wanted <= 0 || nation < 0 || unlisted(self.world, f) {
            return 0;
        }
        let held = i64::from(self.world.get::<ShareTable>().held(f as i32, PLAYER_HOLDER));
        let right = self.set_aside_right(issuer, (held, out), wanted, Fx::from_int(price));
        let raised = self.sell_facility_shares(f, nation, (payee, wanted - right), price);
        let sold = raised / price;
        self.change_count(issuer, ShareChange::PaidIssue, sold, (raised, 0));
        raised
    }

    fn sell_facility_shares(
        &mut self,
        f: usize,
        nation: i32,
        (payee, count): (Account, i64),
        price: i64,
    ) -> i64 {
        if count <= 0 {
            return 0;
        }
        let config = &self.r.db.config;
        let payment = (payee, count * price, price);
        take_issue(
            self.world,
            self.offers,
            (config, self.turn),
            (f as i32, nation),
            payment,
            0,
        )
    }

    /// Paid issue of a venture (K5): new shares at the price for `want` coins, the player's part
    /// set aside as a right, the rest to the funds. Returns the coins raised now.
    pub fn paid_issue_venture(&mut self, v: usize, want: i64) -> i64 {
        self.fit();
        self.regroup(ShareIssuer::Venture(v as i32));
        let price = venture_price(self.world, self.config(), v).max(1);
        let issuer = ShareIssuer::Venture(v as i32);
        let wanted = want / price;
        let held = i64::from(self.world.get::<VentureTable>().player_shares[v]);
        let right = self.set_aside_right(
            issuer,
            (held, self.count(issuer)),
            wanted,
            Fx::from_int(price),
        );
        let sold = self.sell_venture_shares(v, wanted - right, price);
        self.change_count(issuer, ShareChange::PaidIssue, sold, (sold * price, 0));
        sold * price
    }

    /// New shares of venture `v` to the nation's funds, more coins first; returns the shares sold.
    fn sell_venture_shares(&mut self, v: usize, count: i64, price: i64) -> i64 {
        let nation = self.venture_nation(v);
        if count <= 0 || nation < 0 {
            return 0;
        }
        offers_of(self.offers, self.world, self.config(), self.turn);
        let mut left = count;
        for buyer in share_buyers(self.world, self.config(), nation) {
            let n = left.min(buyer.available(self.world, self.offers) / price);
            if n <= 0 {
                continue;
            }
            let payee = (Account::Venture(v as i32), n * price);
            let paid = buyer.pay(self.world, self.offers, payee, TransferKind::ShareIssue);
            let Buyer::Fund(fund, _) = buyer else {
                continue;
            };
            add_venture_fund_shares(self.world, fund, v, (paid / price) as i32);
            left -= paid / price;
        }
        count - left
    }

    /// A lapsed right in a facility or venture goes to the funds at this week's price (K4a).
    pub(crate) fn sell_lapsed_company_right(&mut self, issuer: ShareIssuer, count: i64) {
        self.fit();
        match issuer {
            ShareIssuer::Facility(f) => {
                let f = f as usize;
                let price = share_price(self.world, self.r, f);
                let nation = self.facility_nation(f);
                let raised = self.sell_facility_shares(
                    f,
                    nation,
                    (Account::Facility(f as i32), count),
                    price,
                );
                self.change_count(issuer, ShareChange::PaidIssue, raised / price, (raised, 0));
            }
            ShareIssuer::Venture(v) => {
                let price = venture_price(self.world, self.config(), v as usize);
                let sold = self.sell_venture_shares(v as usize, count, price);
                self.change_count(issuer, ShareChange::PaidIssue, sold, (sold * price, 0));
            }
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => {}
        }
    }

    /// The player takes up to `count` of their right in a facility or venture, paid from `payer`
    /// to the company; returns the shares taken up.
    pub(crate) fn take_up_company_right(
        &mut self,
        right: IssueRight,
        count: i64,
        payer: Account,
    ) -> i64 {
        let Some(issuer) = ShareIssuer::from_code(right.issuer_kind, right.issuer) else {
            return 0;
        };
        let coins = payer.spendable(self.world).unwrap_or(0);
        let price = right.price.raw() >> Fx::FRACTION_BITS;
        let count = count.min(right.count).min(coins / price.max(1));
        if count <= 0 || price <= 0 {
            return 0;
        }
        let company = match issuer {
            ShareIssuer::Facility(f) => Account::Facility(f),
            ShareIssuer::Venture(v) => Account::Venture(v),
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => return 0,
        };
        let cost = transfer(
            self.world,
            payer,
            company,
            count * price,
            TransferKind::ShareIssue,
        );
        match issuer {
            ShareIssuer::Facility(f) => {
                self.world
                    .get_mut::<ShareTable>()
                    .add(f, PLAYER_HOLDER, count as i32)
            }
            _ => {
                self.world.get_mut::<VentureTable>().player_shares[right.issuer as usize] +=
                    count as i32
            }
        }
        self.reduce_right(issuer, count);
        self.change_count(issuer, ShareChange::PaidIssue, count, (cost, -cost));
        count
    }
}

/// Adds `count` shares of venture `v` to fund row `fund`.
pub(crate) fn add_venture_fund_shares(world: &mut WorldState, fund: usize, v: usize, count: i32) {
    let held = world.get_mut::<FundVentureShares>();
    match (0..held.fund.len()).find(|&r| held.fund[r] == fund as i32 && held.venture[r] == v as i32)
    {
        Some(r) => held.shares[r] += count,
        None => {
            held.fund.push(fund as i32);
            held.venture.push(v as i32);
            held.shares.push(count);
        }
    }
}

/// What a holder of `count` old shares keeps and the remainder paid in coins.
fn split(count: i64, ratio: i64) -> (i64, i64) {
    (count / ratio, count % ratio)
}

impl Desk<'_> {
    /// Bonus issue (K6): every holding, short position and right times `ratio`.
    pub fn bonus_issue(&mut self, issuer: ShareIssuer, ratio: i64) {
        self.fit();
        let before = self.count(issuer);
        if i32::try_from(before.saturating_mul(ratio)).is_err() {
            return;
        }
        self.scale_holdings(issuer, |n| n * ratio);
        self.scale_rights(issuer, true, ratio);
        self.change_count(
            issuer,
            ShareChange::BonusIssue,
            before * (ratio - 1),
            (0, 0),
        );
    }

    /// Multiplies every row of `issuer` (and its short position) by `scale`.
    fn scale_holdings(&mut self, issuer: ShareIssuer, scale: impl Fn(i64) -> i64) {
        let (venture, asset) = match issuer {
            ShareIssuer::Facility(f) => {
                let table = self.world.get_mut::<ShareTable>();
                let rows = table.count.iter_mut().zip(&table.facility);
                for (count, _) in rows.filter(|&(_, &row)| row == f) {
                    *count = scale(i64::from(*count)) as i32;
                }
                (false, f)
            }
            ShareIssuer::Venture(v) => {
                let player = &mut self.world.get_mut::<VentureTable>().player_shares[v as usize];
                *player = scale(i64::from(*player)) as i32;
                let funds = self.world.get_mut::<FundVentureShares>();
                let rows = funds.shares.iter_mut().zip(&funds.venture);
                for (shares, _) in rows.filter(|&(_, &row)| row == v) {
                    *shares = scale(i64::from(*shares)) as i32;
                }
                (true, v)
            }
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => return,
        };
        let shorts = self.world.get_mut::<ShortTable>();
        for r in shorts.rows_of(venture, asset) {
            shorts.shares[r] = scale(i64::from(shorts.shares[r])) as i32;
        }
    }

    /// Consolidation (K6, K7): `ratio` shares become one for every holder; remainders are paid at
    /// the price without the premium, by the group (by the venture), and a short's from the
    /// deposit. Not carried out, returning false, when a remainder cannot be paid or the company
    /// would, or after a fund's sale might, keep no share.
    pub fn consolidate(&mut self, issuer: ShareIssuer, ratio: i64) -> bool {
        self.fit();
        let Some(first) = self.consolidation_plan(issuer, ratio) else {
            return false;
        };
        // A fund sells holdings for its remainder first; the plan carried out is taken after the
        // sales, and no sale falls between it and the holdings it sets.
        let paid_to = crate::agents::shorts::has_households(self.world, first.nation);
        let funds = first.short.iter();
        let funds = funds.filter(|e| e.0 != PLAYER_HOLDER && e.1 >= 0 && paid_to);
        let coins = &self.world.get::<FundTable>().coins;
        let selling = funds.clone().filter(|e| coins[e.1 as usize] < e.2);
        // A sale may leave the seller too few shares to keep one, and the households as well.
        let sold = first.rows.iter();
        let sold = sold.filter(|row| selling.clone().any(|e| e.0 == row.0));
        if first.after <= sold.map(|row| row.1).sum() {
            return false;
        }
        // What one of them raised is not on offer when the next one sells.
        self.offers.raising = funds.clone().map(|e| e.1).collect();
        for &(_, bank, cost, _) in funds {
            let r_turn = (self.r, self.turn);
            raise_bank_fund_coins(self.world, self.offers, r_turn, bank, cost);
        }
        self.offers.raising.clear();
        let Some(plan) = self.consolidation_plan(issuer, ratio) else {
            return false;
        };
        if !plan.payable(self.world) {
            return false;
        }
        let before = self.count(issuer);
        let player_coins = plan.pay(self.world, self.offers, (self.r, self.turn));
        self.close_remainders(issuer, &plan, player_coins);
        self.set_holdings(issuer, &plan);
        self.scale_rights(issuer, false, ratio);
        let coins = (-plan.total(), player_coins);
        self.change_count(
            issuer,
            ShareChange::Consolidation,
            plan.after - before,
            coins,
        );
        true
    }

    /// The remainders of the player's holding and short are closed for the coins they were settled
    /// for (DEC-152); called before the holdings change.
    fn close_remainders(&mut self, issuer: ShareIssuer, plan: &Consolidation, coins: i64) {
        let (venture, asset, held, short) = match issuer {
            ShareIssuer::Facility(f) => (false, f, Holding::Facility(f), Holding::ShortFacility(f)),
            ShareIssuer::Venture(v) => (true, v, Holding::Venture(v), Holding::ShortVenture(v)),
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => return,
        };
        let holders = self.holders(issuer);
        let whole = holders.iter().find(|h| h.0 == PLAYER_HOLDER);
        let whole = whole.map_or(0, |h| h.1);
        let sold = self.world.get::<ShortTable>();
        let sold = i64::from(sold.held(PLAYER_HOLDER, venture, asset));
        let owed = plan.short.iter().find(|e| e.0 == PLAYER_HOLDER);
        let owed = owed.map_or(0, |e| e.2);
        let (ratio, nation) = (plan.ratio, plan.nation);
        with_income(self.world, |s| {
            s.closed(held, split(whole, ratio).1, whole, coins, nation);
            s.closed(short, split(sold, ratio).1, sold, owed, nation);
        });
    }

    fn consolidation_plan(&self, issuer: ShareIssuer, ratio: i64) -> Option<Consolidation> {
        let (venture, asset, payer, price, nation) = match issuer {
            ShareIssuer::Facility(f) => {
                let group = self.company_group(issuer);
                let payer = (group >= 0).then_some(Account::Group(group))?;
                let price = share_fundamental(self.world, self.r, f as usize);
                (false, f, payer, price, self.facility_nation(f as usize))
            }
            ShareIssuer::Venture(v) => {
                let price = venture_fundamental(self.world, self.config(), v as usize);
                (
                    true,
                    v,
                    Account::Venture(v),
                    price,
                    self.venture_nation(v as usize),
                )
            }
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => return None,
        };
        let shorts = self.world.get::<ShortTable>();
        let short = shorted(self.world, venture, asset);
        // One entry a seller: each row is split on its own, and the households' row keeps the
        // sum of what the rows keep.
        let entries: Vec<ShortEntry> = shorts
            .rows_of(venture, asset)
            .into_iter()
            .map(|r| {
                let (kept, rest) = split(i64::from(shorts.shares[r]), ratio);
                (shorts.seller[r], shorts.bank[r], rest * price, kept)
            })
            .collect();
        let short_kept: i64 = entries.iter().map(|e| e.3).sum();
        let mut plan = Consolidation {
            ratio,
            payer,
            nation,
            payments: Vec::new(),
            rows: Vec::new(),
            short: entries,
            after: 0,
        };
        let homes = households_holder(nation);
        for (holder, count) in self.holders(issuer) {
            let lent = if holder == homes && !venture {
                short
            } else {
                0
            };
            let (kept, rest) = split(count - lent, ratio);
            plan.after += kept;
            plan.payments.push((holder, rest * price));
            plan.rows
                .push((holder, kept + if lent > 0 { short_kept } else { 0 }));
        }
        if !venture {
            plan.after += split(own_shares(self.world, self.config(), asset as usize), ratio).0;
        }
        (plan.after > 0).then_some(plan)
    }

    /// Sets every holding of `issuer` and its short position to what the plan keeps.
    fn set_holdings(&mut self, issuer: ShareIssuer, plan: &Consolidation) {
        let (venture, asset) = match issuer {
            ShareIssuer::Facility(f) => {
                let table = self.world.get_mut::<ShareTable>();
                for &(holder, kept) in &plan.rows {
                    let had = table.held(f, holder);
                    table.add(f, holder, kept as i32 - had);
                }
                (false, f)
            }
            ShareIssuer::Venture(v) => {
                for &(holder, kept) in &plan.rows {
                    self.set_venture_holding(v as usize, holder, kept);
                }
                (true, v)
            }
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => return,
        };
        let shorts = self.world.get_mut::<ShortTable>();
        for &(seller, bank, _, kept) in &plan.short {
            if let Some(r) = shorts.find(seller, venture, asset) {
                // The paid remainder leaves with its part of the proceeds; a row at zero goes.
                let rest = split(i64::from(shorts.shares[r]), plan.ratio).1;
                shorts.add(seller, venture, asset, bank, -(rest as i32));
            }
            if let Some(r) = shorts.find(seller, venture, asset) {
                shorts.shares[r] = kept as i32;
            }
        }
    }

    fn set_venture_holding(&mut self, v: usize, holder: i32, kept: i64) {
        if holder == PLAYER_HOLDER {
            self.world.get_mut::<VentureTable>().player_shares[v] = kept as i32;
        } else if let Some(bank) = fund_bank(holder) {
            let banks = self.world.get::<FundTable>().bank.clone();
            let funds = self.world.get_mut::<FundVentureShares>();
            let rows = funds
                .shares
                .iter_mut()
                .zip(funds.venture.iter().zip(&funds.fund));
            let mine = |&(_, (&row, &fund)): &(_, (&i32, &i32))| {
                row == v as i32 && banks[fund as usize] == bank
            };
            for (shares, _) in rows.filter(mine) {
                *shares = kept as i32;
            }
        }
    }

    /// Every holder of a company with its count; a venture's households hold what no one else does.
    fn holders(&self, issuer: ShareIssuer) -> Vec<(i32, i64)> {
        match issuer {
            ShareIssuer::Facility(f) => {
                let table = self.world.get::<ShareTable>();
                (0..table.count())
                    .filter(|&r| table.facility[r] == f)
                    .map(|r| (table.holder[r], i64::from(table.count[r])))
                    .collect()
            }
            ShareIssuer::Venture(v) => {
                let v = v as usize;
                let player = i64::from(self.world.get::<VentureTable>().player_shares[v]);
                let funds = self.world.get::<FundVentureShares>();
                let banks = &self.world.get::<FundTable>().bank;
                let mut rows: Vec<(i32, i64)> = (0..funds.fund.len())
                    .filter(|&r| funds.venture[r] == v as i32)
                    .map(|r| {
                        (
                            fund_holder(banks[funds.fund[r] as usize]),
                            i64::from(funds.shares[r]),
                        )
                    })
                    .collect();
                let households =
                    self.count(issuer) - player - rows.iter().map(|r| r.1).sum::<i64>();
                rows.push((PLAYER_HOLDER, player));
                rows.push((households_holder(self.venture_nation(v)), households));
                rows
            }
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => Vec::new(),
        }
    }

    /// K6 for one company: a bonus issue at ten times its reference price, a consolidation at a
    /// tenth of it or less.
    /// What belongs to the holders of `issuer` before it is divided by the shares.
    fn holders_value(&self, issuer: ShareIssuer) -> i64 {
        match issuer {
            ShareIssuer::Facility(f) => {
                asking_price(self.world, self.r, f as usize) - facility_debt(self.world, f as usize)
            }
            ShareIssuer::Venture(v) => {
                let ventures = self.world.get::<VentureTable>();
                let v = v as usize;
                ventures.cash[v]
                    + ventures.stake[v]
                    + i64::from(self.config().venture_value_years) * ventures.profit_year[v].max(0)
            }
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => 0,
        }
    }

    /// The farm of a house has no price on the market (dispositions design G6).
    fn is_closed(&self, issuer: ShareIssuer) -> bool {
        matches!(issuer, ShareIssuer::Facility(f) if unlisted(self.world, f as usize))
    }

    fn regrouping(&self, issuer: ShareIssuer) -> Option<(bool, i64)> {
        if self.holders_value(issuer) <= 0 || self.is_closed(issuer) {
            return None;
        }
        let ratio = i64::from(self.config().share_regroup_ratio);
        let (price, reference) = match issuer {
            ShareIssuer::Facility(f) => {
                let prices = &self.world.get::<ShareCapital>().facility_reference;
                (
                    share_fundamental(self.world, self.r, f as usize),
                    *prices.get(f as usize)?,
                )
            }
            ShareIssuer::Venture(v) => (
                venture_fundamental(self.world, self.config(), v as usize),
                self.config().venture_capital / i64::from(self.config().venture_shares).max(1),
            ),
            ShareIssuer::Bank(_) | ShareIssuer::Company(_) => return None,
        };
        if reference <= 0 || ratio <= 1 {
            return None;
        }
        let is_risen = price >= reference.saturating_mul(ratio);
        let is_fallen = price.saturating_mul(ratio) <= reference;
        (is_risen || is_fallen).then_some((is_risen, ratio))
    }

    pub(crate) fn consolidation_cost(&self, f: usize) -> i64 {
        let issuer = ShareIssuer::Facility(f as i32);
        let Some((false, ratio)) = self.regrouping(issuer) else {
            return 0;
        };
        self.consolidation_plan(issuer, ratio)
            .map_or(0, |plan| plan.total())
    }

    pub(crate) fn regroup(&mut self, issuer: ShareIssuer) {
        let Some((is_risen, ratio)) = self.regrouping(issuer) else {
            return;
        };
        if is_risen {
            self.bonus_issue(issuer, ratio);
        } else {
            self.consolidate(issuer, ratio);
        }
    }

    /// Weekly: every company's regrouping, after a new facility's reference price is set (K3, K6).
    pub fn regroup_due(&mut self) {
        self.fit();
        for f in 0..self.world.get::<FacilityTable>().count() {
            if self.world.get::<ShareCapital>().facility_reference[f] == 0 {
                let price = share_fundamental(self.world, self.r, f);
                self.world.get_mut::<ShareCapital>().facility_reference[f] = price;
            }
            self.regroup(ShareIssuer::Facility(f as i32));
        }
        for v in 0..self.world.get::<VentureTable>().count() {
            self.regroup(ShareIssuer::Venture(v as i32));
        }
    }

    /// Quarter end (K8): a facility with outside holders and cash above `share.buyback_cash_permille`
    /// of its working cash spends `share.buyback_permille` of the excess on the households' shares
    /// at the price, and cancels them. A venture never buys back.
    pub fn buy_back_facilities(&mut self) {
        self.fit();
        for f in 0..self.world.get::<FacilityTable>().count() {
            if let Some(order) = self.buy_back_order(f) {
                self.buy_back_facility(f, order);
            }
        }
    }

    fn buy_back_facility(&mut self, f: usize, (nation, count, price): (i32, i64, i64)) {
        let fi = f as i32;
        let payer = Account::Facility(fi);
        let kind = TransferKind::Transfer;
        let paid = transfer_to_nation_households(self.world, nation, payer, count * price, kind);
        if paid < count * price {
            return;
        }
        let holder = households_holder(nation);
        self.world
            .get_mut::<ShareTable>()
            .add(fi, holder, -(count as i32));
        let issuer = ShareIssuer::Facility(fi);
        self.change_count(issuer, ShareChange::BuyBack, -count, (-paid, 0));
    }

    fn buy_back_order(&self, f: usize) -> Option<(i32, i64, i64)> {
        let facilities = self.world.get::<FacilityTable>();
        let nation = self.facility_nation(f);
        if facilities.group[f] < 0
            || facilities.owner[f] != crate::agents::facilities::OWNER_NPC
            || nation < 0
            || owner_stopped(self.world, f).is_some()
        {
            return None;
        }
        let fi = f as i32;
        let real = i64::from(
            self.world
                .get::<ShareTable>()
                .held(fi, households_holder(nation)),
        ) - shorted(self.world, false, fi);
        let need = working_cash_need(self.world, self.r, f);
        let config = self.config();
        let line = need * i64::from(config.share_buyback_cash_permille) / 1000;
        let excess = facilities.cash[f] - line;
        if real <= 0 || need <= 0 || excess <= 0 {
            return None;
        }
        let price = share_price(self.world, self.r, f);
        let count = real.min(excess * i64::from(config.share_buyback_permille) / 1000 / price);
        (count > 0).then_some((nation, count, price))
    }

    /// The group pays `coins` into its facility as a paid issue to itself at the price, after a
    /// consolidation if one is due (K9, third case). That one takes its remainders from the group
    /// and stays; false when the group then lacks the coins, and nothing is paid in.
    /// The family of a house's farm gets no share for them.
    pub fn refill_as_paid_issue(&mut self, f: usize, group: i32, coins: i64) -> bool {
        if coins <= 0 {
            return true;
        }
        self.fit();
        let issuer = ShareIssuer::Facility(f as i32);
        self.regroup(issuer);
        if Account::Group(group).spendable(self.world).unwrap_or(0) < coins {
            return false;
        }
        let price = share_price(self.world, self.r, f);
        let paid = transfer(
            self.world,
            Account::Group(group),
            Account::Facility(f as i32),
            coins,
            TransferKind::Transfer,
        );
        if !self.is_closed(issuer) {
            self.change_count(issuer, ShareChange::PaidIssue, paid / price, (paid, 0));
        }
        true
    }
}

/// A short in a consolidation: (seller, bank, cost of its remainder, shares kept).
type ShortEntry = (i32, i32, i64, i64);

/// The coins a consolidation pays and the holdings it keeps, worked out before anything moves.
struct Consolidation {
    /// Shares that become one.
    ratio: i64,
    payer: Account,
    nation: i32,
    payments: Vec<(i32, i64)>,
    rows: Vec<(i32, i64)>,
    /// Per seller of a short: the seller, its bank, what its remainder costs and the shares it
    /// keeps.
    short: Vec<ShortEntry>,
    after: i64,
}

impl Consolidation {
    fn total(&self) -> i64 {
        self.payments.iter().map(|p| p.1).sum()
    }

    fn payable(&self, world: &WorldState) -> bool {
        let short_payable = self.short.iter().all(|&(seller, bank, cost, _)| {
            let account = if seller == PLAYER_HOLDER {
                Account::BankVault(bank)
            } else {
                Account::BankFund(bank)
            };
            let have = if seller == PLAYER_HOLDER {
                crate::agents::private_banks::deposits::free_in(world, account)
            } else {
                account.spendable(world).unwrap_or(0)
            };
            bank < 0 || have >= cost
        });
        self.payer.spendable(world).unwrap_or(0) >= self.total() && short_payable
    }

    /// Pays every remainder; returns what the player was paid.
    fn pay(&self, world: &mut WorldState, offers: &mut BondOffers, r_turn: (Refs, i32)) -> i64 {
        let mut player = 0;
        for &(holder, amount) in &self.payments {
            let payment = (self.payer, holder);
            let paid =
                pay_share_holder(world, self.nation, payment, amount, TransferKind::Transfer);
            if holder == PLAYER_HOLDER {
                player += paid;
            }
        }
        for &(seller, bank, cost, _) in &self.short {
            let payment = (seller, bank, self.nation);
            pay_for_short(world, offers, r_turn, payment, cost, false);
        }
        player
    }
}
