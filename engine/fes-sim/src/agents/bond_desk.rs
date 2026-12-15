//! What households and groups offer for bonds and shares this week (C# `BondDesk.OffersOf`,
//! `SumByNation`, `TakeFromHouseholds`). The offers are an unsaved per-turn cache: the first asker
//! of a turn rebuilds them, later askers draw down what is left (see `plan4-audit.md`).
use super::asset_prices::facility_value;
use super::credit::{BondOffers, BondTable};
use super::facilities::{FacilityTable, OWNER_NPC};
use super::groups::{
    group_start_cash, GroupTable, KIND_CARRIER, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use super::purses::PurseState;
use crate::economy::HouseholdCash;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_data::database::GameDatabase;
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
    if offers.groups.len() < groups.count() {
        offers.groups = vec![0; groups.count() + 64];
    }
    offers.groups[groups.count()..].fill(0);
    for n in 0..offers.houses.len() {
        let spare = cash.cash[n] - i64::from(config.bond_keep_weeks) * cash.desired[n];
        offers.houses[n] = config.bond_buy_share.mul_int(spare.max(0));
    }
    for g in 0..groups.count() {
        offers.groups[g] = if groups.is_player[g] != 0
            || groups.blocks_new_business(g as i32)
            || matches!(
                groups.kind[g],
                KIND_WHOLESALER | KIND_TRADING_COMPANY | KIND_CARRIER
            ) {
            0
        } else {
            let keep =
                i64::from(config.bond_group_keep_times) * group_start_cash(config, groups.kind[g]);
            config
                .bond_buy_share
                .mul_int((groups.cash[g] - keep).max(0))
        };
    }
    sum_by_nation(offers, world.get::<PurseState>(), groups);
}

fn sum_by_nation(offers: &mut BondOffers, purses: &PurseState, groups: &GroupTable) {
    if offers.nations.len() != purses.nation_count {
        offers.nations = vec![0; purses.nation_count];
    }
    for n in 0..offers.nations.len() {
        offers.nations[n] = purses.nation_nodes[n]
            .iter()
            .map(|&node| offers.houses[node as usize])
            .sum();
    }
    for g in 0..groups.count() {
        let nation = purses.node_float[groups.node[g] as usize] as usize;
        if nation < offers.nations.len() {
            offers.nations[nation] += offers.groups[g];
        }
    }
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
fn willing(amount: i64, sentiment: i32) -> i64 {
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
    decision: (TransferKind, i32),
    minimum: i64,
) -> i64 {
    let (kind, sentiment) = decision;
    let (payee, amount, unit_price) = payment;
    offers_of(offers, world, config, turn);
    let nodes = world.get::<PurseState>().nation_nodes[nation as usize].clone();
    let offered: i64 = nodes.iter().map(|&n| offers.houses[n as usize]).sum();
    let want = amount.min(willing(offered, sentiment));
    if want <= 0 {
        return 0;
    }
    let part = |offer: i64| want / offered * offer + want % offered * offer / offered;
    let cash = &world.get::<HouseholdCash>().cash;
    let total: i64 = nodes
        .iter()
        .map(|&node| part(offers.houses[node as usize]).min(cash[node as usize].max(0)))
        .sum();
    let mut remaining = total - total % unit_price;
    if remaining < minimum {
        return 0;
    }
    let mut taken = 0;
    for node in nodes {
        if remaining == 0 {
            break;
        }
        let n = node as usize;
        let planned = part(offers.houses[n]).min(remaining);
        let part = transfer(world, Account::Households(node), payee, planned, kind);
        offers.houses[n] -= part;
        offers.nations[nation as usize] -= part;
        world.get_mut::<HouseholdCash>().saved_year[n] += part;
        remaining -= part;
        taken += part;
    }
    taken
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
    let nation = world.get::<PurseState>().node_float[households] as usize;
    offers.houses[households] -= part;
    if nation < offers.nations.len() {
        offers.nations[nation] -= part;
    }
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

    fn push_holding(&mut self, issuer: i32, holder: i32, face: i64) -> usize {
        let r = self.count();
        self.issuer.push(issuer);
        self.holder.push(holder);
        self.face.push(face);
        self.interest.push(0);
        self.behind_weeks.push(0);
        r
    }

    fn issue_rows(&self, issuer: i32) -> BTreeMap<i32, usize> {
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

/// C# `BondDesk.Offered`: what a nation's holders would pay for this week's bonds, apart from the
/// issuer itself (-1 for a state issue).
pub fn offered(
    offers: &mut BondOffers,
    world: &WorldState,
    config: &SimulationConfig,
    turn: i32,
    nation: i32,
    issuer: i32,
) -> i64 {
    offers_of(offers, world, config, turn);
    let pool = bond_pool(offers, world, nation, issuer);
    if issuer < 0 {
        return pool;
    }
    willing(pool, buyer_sentiment(world, config, nation, Some(issuer)))
}

fn bond_pool(offers: &BondOffers, world: &WorldState, nation: i32, issuer: i32) -> i64 {
    let groups = world.get::<GroupTable>();
    let float = &world.get::<PurseState>().node_float;
    let issuer_buys = issuer >= 0
        && (issuer as usize) < groups.count()
        && float[groups.node[issuer as usize] as usize] == nation;
    offers.nations[nation as usize]
        - if issuer_buys {
            offers.groups[issuer as usize]
        } else {
            0
        }
}

fn group_subscribers(world: &WorldState, nation: i32, issuer: i32) -> Vec<usize> {
    let groups = world.get::<GroupTable>();
    let float = &world.get::<PurseState>().node_float;
    (0..groups.count())
        .filter(|&g| {
            g as i32 != issuer
                && !groups.blocks_new_business(g as i32)
                && float[groups.node[g] as usize] == nation
        })
        .collect()
}

/// C# `BondDesk.Raise`: sells up to `amount` of bonds, in proportion to what holders offer.
/// Returns the coins transferred to the payee.
pub fn raise(
    world: &mut WorldState,
    offers: &mut BondOffers,
    config: &SimulationConfig,
    turn: i32,
    issuer: i32,
    nation: i32,
    payment: (Account, i64),
) -> i64 {
    let (payee, amount) = payment;
    let kind = if matches!(payee, Account::Player(_)) {
        TransferKind::Transfer // The player is reselling a holding.
    } else {
        TransferKind::BondIssue
    };
    if kind == TransferKind::BondIssue && world.get::<GroupTable>().blocks_new_business(issuer) {
        return 0;
    }
    offers_of(offers, world, config, turn);
    let offered = bond_pool(offers, world, nation, issuer);
    let sentiment = if issuer >= 0 {
        buyer_sentiment(world, config, nation, Some(issuer))
    } else {
        0
    };
    let want = amount.min(willing(offered, sentiment));
    if want <= 0 {
        return 0;
    }
    let share = |offer: i64| want / offered * offer + want % offered * offer / offered;
    // One issue only appends holdings; no row can move until this local index is dropped.
    let mut rows = world.get::<BondTable>().issue_rows(issuer);
    let nodes = world.get::<PurseState>().nation_nodes[nation as usize].clone();
    let mut raised = 0;
    for node in nodes {
        let n = node as usize;
        let part = transfer(
            world,
            Account::Households(node),
            payee,
            share(offers.houses[n]),
            kind,
        );
        if part <= 0 {
            continue;
        }
        offers.houses[n] -= part;
        offers.nations[nation as usize] -= part;
        world.get_mut::<HouseholdCash>().saved_year[n] += part;
        world
            .get_mut::<BondTable>()
            .add_issued(issuer, node, part, &mut rows);
        raised += part;
    }
    for g in group_subscribers(world, nation, issuer) {
        let part = transfer(
            world,
            Account::Group(g as i32),
            payee,
            share(offers.groups[g]),
            kind,
        );
        if part <= 0 {
            continue;
        }
        offers.groups[g] -= part;
        offers.nations[nation as usize] -= part;
        world
            .get_mut::<BondTable>()
            .add_issued(issuer, group_holder(g as i32), part, &mut rows);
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
        let mut offers = BondOffers {
            turn: 0,
            houses: vec![0; world.get::<HouseholdCash>().cash.len()],
            groups: vec![0; world.get::<GroupTable>().count()],
            nations: vec![0; purses.nation_count],
        };
        offers.houses[node] = 100;
        offers.nations[nation as usize] = 100;
        world.get_mut::<HouseholdCash>().cash[node] = 100;
        assert_eq!(offered(&mut offers, world, config, 0, nation, 0), 100);
        let paper = Paper::Gazette;
        let article = Article {
            paper,
            continent,
            subject: Some(0),
            kind: ArticleKind::Contract,
            sentiment: -500,
        };
        world.newspapers.issues.insert(
            (continent, paper),
            Issue {
                turn: 0,
                articles: vec![article],
            },
        );
        assert_eq!(offered(&mut offers, world, config, 0, nation, 0), 50);
        assert_eq!(
            raise(
                world,
                &mut offers,
                config,
                0,
                0,
                nation,
                (Account::Group(0), 50)
            ),
            50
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
            20
        );
        assert_eq!(world.get::<HouseholdCash>().cash[node], 30);
        assert_eq!(offers.nations[nation as usize], 30);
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
        let mut rows = indexed.issue_rows(issuer);
        for (holder, face) in [(3, 5), (-2, 7), (99, 11), (99, 0), (3, -1)] {
            scanned.add(issuer, holder, face);
            indexed.add_issued(issuer, holder, face, &mut rows);
            assert_eq!(indexed, scanned);
        }
    }
}
