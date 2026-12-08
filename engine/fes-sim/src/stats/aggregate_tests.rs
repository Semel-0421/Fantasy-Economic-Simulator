use super::aggregate::{QuarterStats, Scope, StatsHistory, YEAR_HISTORY};
use super::{set_facility_group, Account, Sector, TransferKind};
use crate::agents::{FacilityTable, GroupTable, PlayerState};
use crate::economy::CurrencyState;
use crate::stats::transfer;
use crate::world::NodeTable;
use fes_core::{Fx, WorldLevel};

#[test]
fn history_keeps_four_quarters_and_years() {
    let mut history = StatsHistory::default();
    for year in 1..=YEAR_HISTORY as i32 + 2 {
        for quarter in 1..=4 {
            history.push(QuarterStats {
                year,
                quarter,
                ..Default::default()
            });
        }
    }
    assert_eq!(history.quarters.len(), 4);
    assert_eq!(
        history.quarters.front().unwrap().year,
        YEAR_HISTORY as i32 + 2
    );
    assert_eq!(history.quarters.front().unwrap().quarter, 1);
    assert_eq!(history.yearly.len(), YEAR_HISTORY);
    assert_eq!(history.yearly.front().unwrap().year, 3);
}

#[test]
fn fold_sums_by_scope() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = (0..nodes.count() as i32)
        .find(|&node| {
            nodes.ancestor_at(node, WorldLevel::Region) >= 0
                && ctx.world.household_account_node(node) == node
        })
        .expect("a core household in a region");
    let region = nodes.ancestor_at(node, WorldLevel::Region);
    let nation = nodes.ancestor_at(node, WorldLevel::Nation);
    let continent = nodes.continent[node as usize];
    let group = ctx.world.get::<GroupTable>().count() - 1;
    ctx.world.get_mut::<GroupTable>().node[group] = node;
    let payer = Account::Group(group as i32);
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.cash[group] = 20;
    let lane = (payer.sector(groups), Sector::S14, TransferKind::Wage);
    ctx.world.journal.clear();
    transfer(
        &mut ctx.world,
        payer,
        Account::Households(node),
        20,
        TransferKind::Wage,
    );

    let stats = super::fold_quarter(&mut ctx.world, nodes);
    for scope in [
        Scope::Continent(continent),
        Scope::Nation(nation),
        Scope::Region(region),
    ] {
        assert_eq!(stats.by_scope[&scope].cash[&lane], 20);
    }
    let world_value =
        ctx.world.get::<CurrencyState>().exchange_rate[continent as usize].mul_int(20);
    assert_eq!(stats.by_scope[&Scope::World].cash[&lane], world_value);
    assert!(ctx.world.journal.records().is_empty());
}

#[test]
fn cross_continent_is_rest_of_world_and_cancels_at_world() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    ctx.world.journal.clear();
    let world = &mut ctx.world;
    let payer = Account::Player(0);
    let payee = Account::Player(1);
    world.get_mut::<PlayerState>().coins[0] = 30;
    transfer(
        world,
        payer,
        Account::InternationalReserve(0),
        30,
        TransferKind::Transfer,
    );
    transfer(
        world,
        Account::InternationalReserve(1),
        payee,
        20,
        TransferKind::Transfer,
    );
    world.journal.link_foreign(0, 1, 0);
    let nodes = ctx.services.get::<NodeTable>();
    let stats = super::fold_quarter(world, nodes);
    let kind = TransferKind::Transfer;
    assert_eq!(
        stats.by_scope[&Scope::Continent(0)].cash[&(Sector::S14, Sector::S2, kind)],
        30
    );
    assert_eq!(
        stats.by_scope[&Scope::Continent(1)].cash[&(Sector::S2, Sector::S14, kind)],
        20
    );
    assert!(stats
        .by_scope
        .get(&Scope::World)
        .is_none_or(|flows| flows.cash.is_empty()));
}

#[test]
fn group_lines_split_facility_vs_seat() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let facility_node = world.get::<FacilityTable>().node[0];
    let seat = i32::from(facility_node == 0);
    world.get_mut::<GroupTable>().node[0] = seat;
    set_facility_group(world, 0, 0);
    world.journal.clear();
    world.get_mut::<FacilityTable>().cash[0] = 20;
    let facility = Account::Facility(0);
    let household = Account::Households(facility_node);
    transfer(world, facility, household, 5, TransferKind::Wage);
    transfer(world, facility, household, 5, TransferKind::Dividend);
    set_facility_group(world, 0, 1);
    transfer(world, facility, household, 7, TransferKind::Wage);

    let stats = super::fold_quarter(world, ctx.services.get::<NodeTable>());
    let previous = &stats.by_group[0].by_node;
    assert_eq!(previous[&facility_node].cash_paid[&TransferKind::Wage], 5);
    assert_eq!(previous[&seat].cash_paid[&TransferKind::Dividend], 5);
    assert_eq!(
        stats.by_group[1].by_node[&facility_node].cash_paid[&TransferKind::Wage],
        7
    );
}

#[test]
fn world_valuation_uses_unchanged_rates_for_earlier_postings() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    world.get_mut::<CurrencyState>().exchange_rate[0] = Fx::ONE;
    let first_rates = world.get::<CurrencyState>().exchange_rate.clone();
    world.get_mut::<PlayerState>().coins[0] = 200;
    world.journal.clear();
    let payer = Account::Player(0);
    let payee = Account::InternationalReserve(0);
    let lane = (Sector::S14, Sector::S12, TransferKind::Deposit);
    transfer(world, payer, payee, 100, lane.2);
    world.journal.close_rate_span(&first_rates);
    world.get_mut::<CurrencyState>().exchange_rate[0] = Fx::from_int(2);
    transfer(world, payer, payee, 100, lane.2);

    let stats = super::fold_quarter(world, ctx.services.get::<NodeTable>());
    assert_eq!(stats.by_scope[&Scope::World].cash[&lane], 300);
    assert_eq!(stats.by_scope[&Scope::Continent(0)].cash[&lane], 200);
}
