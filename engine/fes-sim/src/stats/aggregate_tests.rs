use super::aggregate::{QuarterStats, Scope, StatsHistory, YEAR_HISTORY};
use super::{set_facility_group, Account, Sector, TransferKind};
use crate::agents::{FacilityTable, GroupTable, PlayerState};
use crate::economy::CurrencyState;
use crate::stats::transfer;
use crate::world::NodeTable;
use fes_core::{Fx, WorldLevel};

mod escrow_tests;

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
fn linked_internal_fx_eliminates_principal_with_transaction_ownership_and_rates() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let seller_node = world.account_continent_node(1);
    world.get_mut::<FacilityTable>().node[0] = seller_node;
    world.get_mut::<GroupTable>().node[0] = world.account_continent_node(0);
    world.get_mut::<GroupTable>().cash[0] = 200;
    set_facility_group(world, 0, 0);
    world.journal.clear();

    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates[0] = Fx::ONE;
    rates[1] = Fx::from_int(2);
    let transaction_rates = rates.clone();
    let principal = TransferKind::Purchase;
    for (group, paid) in [(0, 40), (0, 42), (0, 39), (1, 40)] {
        set_facility_group(world, 0, group);
        let start = world.journal.records().len();
        for (payer, payee, amount, kind) in [
            (
                Account::Group(0),
                Account::InternationalReserve(0),
                paid,
                principal,
            ),
            (
                Account::InternationalReserve(1),
                Account::Facility(0),
                20,
                principal,
            ),
            (
                Account::Group(0),
                Account::InternationalReserve(0),
                4,
                TransferKind::Fee,
            ),
            (
                Account::InternationalReserve(1),
                Account::Facility(0),
                2,
                TransferKind::Fee,
            ),
        ] {
            assert_eq!(transfer(world, payer, payee, amount, kind), amount);
        }
        world.journal.link_foreign(0, 1, start);
        assert_eq!(
            transfer(
                world,
                Account::Group(0),
                Account::InternationalReserve(0),
                2,
                TransferKind::FxFee
            ),
            2
        );
    }
    world.journal.close_rate_span(&transaction_rates);
    world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_int(3);
    let source = world.journal.records().to_vec();
    let stats = super::aggregate::current_quarter(world, nodes);
    assert_eq!(world.journal.records(), source);

    assert_internal_fx_flows(world, &stats, seller_node, principal);
}

fn assert_internal_fx_flows(
    world: &crate::WorldState,
    stats: &QuarterStats,
    seller_node: i32,
    principal: TransferKind,
) {
    let payer = &stats.by_group[0].by_node[&world.account_continent_node(0)];
    assert_eq!(payer.cash_paid[&principal], 121);
    assert_eq!(payer.cash_paid[&TransferKind::Fee], 4);
    assert_eq!(payer.cash_paid[&TransferKind::FxFee], 8);
    assert_eq!(
        stats.by_group[1].by_node[&seller_node].cash_received[&TransferKind::Fee],
        2
    );
    assert_eq!(
        stats.by_group[0].by_node[&seller_node].cash_received[&principal],
        40
    );
    assert_eq!(
        stats.by_group[1].by_node[&seller_node].cash_received[&principal],
        20
    );
    let group_sector = Account::Group(0).sector(world.get::<GroupTable>());
    assert_eq!(
        stats.by_scope[&Scope::Continent(0)].cash[&(group_sector, Sector::S2, principal)],
        161
    );
    assert_eq!(
        stats.by_scope[&Scope::Continent(1)].cash[&(Sector::S2, Sector::S11, principal)],
        80
    );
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

#[cfg(feature = "serde")]
#[test]
fn quarter_filing_flags_unmatched_foreign_legs_and_missing_basis_after_reload() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .statistics_publish_lag_weeks = 0;
    ctx.clock_mut().turn = crate::clock::WEEKS_PER_QUARTER - 1;
    let world = &mut ctx.world;
    let home = world.account_continent_node(0);
    let market = world.account_continent_node(1);
    world.get_mut::<FacilityTable>().node[0] = market;
    let groups = world.get_mut::<GroupTable>();
    groups.node[0] = home;
    groups.is_player[0] = 1;
    groups.cash[0] = 200;
    set_facility_group(world, 0, 0);
    world.journal.clear();
    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates[0] = Fx::ONE;
    rates[1] = Fx::from_int(2);
    let kind = TransferKind::Purchase;
    post_unmatched_foreign_legs(world, kind);
    post_foreign_sales_after_transfer(world, kind);

    let records = world.journal.records().to_vec();
    let db = (*ctx.services.database).clone();
    let map = (*ctx.services.map).clone();
    crate::pipeline::finish_turn(ctx).unwrap();
    let loaded = crate::Simulation::load(db, map, &sim.save()).unwrap();
    let archive = loaded
        .world()
        .journal_archive
        .read_period(crate::clock::WEEKS_PER_QUARTER - 1)
        .unwrap()
        .unwrap();
    assert_eq!(archive.journal.records(), records);
    assert_eq!(
        super::aggregate::foreign_eliminations(loaded.context(), &archive)
            .unwrap()
            .len(),
        1
    );
    let filings = crate::views::company_filings(loaded.context());
    let filing = filings.iter().find(|filing| filing.group == 0).unwrap();
    let statement = filing.quarterly.unwrap();
    assert_eq!((statement.year, statement.quarter), (1, 1));
    assert_eq!(statement.income.cash_paid[&kind], 110);
    assert_eq!(statement.income.cash_paid[&TransferKind::Tax], 3);
    assert_eq!(statement.income.cash_received[&kind], 40);
    let filing = serde_json::to_value(filing).unwrap();
    assert_eq!(
        filing["quarterly_intragroup_reconciliation"],
        serde_json::json!({ "unmatched": 3, "missing_basis": 1 })
    );
}

fn post_unmatched_foreign_legs(world: &mut crate::WorldState, kind: TransferKind) {
    for (paid, received) in [(40, 20), (42, 20), (7, 0)] {
        let start = world.journal.records().len();
        assert_eq!(
            transfer(
                world,
                Account::Group(0),
                Account::InternationalReserve(0),
                paid,
                kind
            ),
            paid
        );
        if received > 0 {
            assert_eq!(
                transfer(
                    world,
                    Account::InternationalReserve(1),
                    Account::Facility(0),
                    received,
                    kind
                ),
                received
            );
        }
        world.journal.link_foreign(0, 1, start);
    }
    assert_eq!(
        transfer(
            world,
            Account::Group(0),
            Account::InternationalReserve(0),
            9,
            kind
        ),
        9
    );
    let start = world.journal.records().len();
    assert_eq!(
        transfer(
            world,
            Account::Group(0),
            Account::InternationalReserve(0),
            3,
            TransferKind::Tax
        ),
        3
    );
    world.journal.link_foreign(0, 1, start);
}

fn post_foreign_sales_after_transfer(world: &mut crate::WorldState, kind: TransferKind) {
    set_facility_group(world, 0, 1);
    let start = world.journal.records().len();
    assert_eq!(
        transfer(
            world,
            Account::Group(0),
            Account::InternationalReserve(0),
            40,
            kind
        ),
        40
    );
    assert_eq!(
        transfer(
            world,
            Account::InternationalReserve(1),
            Account::Facility(0),
            20,
            kind
        ),
        20
    );
    world.journal.link_foreign(0, 1, start);

    let start = world.journal.records().len();
    assert_eq!(
        transfer(
            world,
            Account::Group(0),
            Account::InternationalReserve(0),
            12,
            kind
        ),
        12
    );
    assert_eq!(
        transfer(
            world,
            Account::InternationalReserve(1),
            Account::Facility(0),
            6,
            kind
        ),
        6
    );
    world.journal.link_foreign(0, 1, start);
    let mut duplicate_credit = world.journal.foreign.last().unwrap().clone();
    duplicate_credit.paid.clear();
    world.journal.foreign.push(duplicate_credit);
}

#[test]
fn internal_foreign_resale_keeps_the_withheld_exchange_fee() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let origin = world.account_continent_node(0);
    let destination = world.account_continent_node(1);
    let groups = world.get_mut::<GroupTable>();
    groups.node[0] = origin;
    groups.cash[0] = 100;
    let merchants = world.get_mut::<crate::agents::AgentTable>();
    merchants.home[0] = destination;
    merchants.group[0] = 0;
    let opening = merchants.cash[0];
    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates[0] = Fx::from_ratio(3, 2);
    rates[1] = Fx::ONE;
    world.journal.clear();
    let purchase = TransferKind::Purchase;
    post_foreign_resale(world, purchase);
    let stats = super::aggregate::current_quarter(world, ctx.services.get::<NodeTable>());
    let flows = &stats.by_group[0].by_node;
    assert!(!flows.contains_key(&origin));
    assert!(flows[&destination].cash_received.is_empty());
    assert_eq!(flows[&destination].cash_paid[&TransferKind::FxFee], 4);
    assert_eq!(
        world.get::<crate::agents::AgentTable>().cash[0],
        opening + 34
    );
    world.get_mut::<crate::agents::AgentTable>().group[0] = 1;
    let external = super::aggregate::current_quarter(world, ctx.services.get::<NodeTable>());
    assert_eq!(
        external.by_group[0].by_node[&origin].cash_paid[&purchase],
        25
    );
    let seller = &external.by_group[1].by_node[&destination];
    assert_eq!(seller.cash_received[&purchase], 38);
    assert_eq!(seller.cash_paid[&TransferKind::FxFee], 4);
    world.get_mut::<crate::agents::AgentTable>().group[0] = 0;
    assert_eq!(world.journal.records().len(), 2);
    let raw = world.journal.records().to_vec();
    let close = crate::clock::WEEKS_PER_QUARTER - 1;
    world.get_mut::<crate::SimClock>().turn = close;
    let (db, map) = (
        (*ctx.services.database).clone(),
        (*ctx.services.map).clone(),
    );
    let mut sim = crate::Simulation::load(db.clone(), map.clone(), &sim.save()).unwrap();
    crate::pipeline::finish_turn(sim.context_mut()).unwrap();
    let sim = crate::Simulation::load(db, map, &sim.save()).unwrap();
    let archive = sim
        .world()
        .journal_archive
        .read_period(close)
        .unwrap()
        .unwrap();
    assert_eq!(archive.journal.records(), raw);
    let audit = super::aggregate::foreign_eliminations(sim.context(), &archive).unwrap();
    assert_eq!(
        (
            audit[0].paid,
            audit[0].received,
            audit[0].reference_residual_q16
        ),
        (25, 38, -i128::from(Fx::ONE_RAW / 2))
    );
}

fn post_foreign_resale(world: &mut crate::WorldState, purchase: TransferKind) {
    assert_eq!(
        transfer(
            world,
            Account::Group(0),
            Account::InternationalReserve(0),
            25,
            purchase
        ),
        25
    );
    assert_eq!(
        transfer(
            world,
            Account::InternationalReserve(1),
            Account::Merchant(0),
            34,
            purchase
        ),
        34
    );
    world.journal.link_resale(0, 1, 0, 4);
}

#[test]
fn rounded_mixed_foreign_purchases_reconcile_after_archive_reload() {
    use crate::agents::BankState;
    use crate::clock::WEEKS_PER_QUARTER;
    use crate::{SimClock, Simulation};

    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let home = world.account_continent_node(0);
    let market = world.account_continent_node(1);
    let groups = world.get_mut::<GroupTable>();
    groups.node[0] = home;
    groups.cash[0] = 200;
    groups.node[1] = market;
    let outside_opening = groups.cash[1];
    world.get_mut::<FacilityTable>().node[0] = market;
    set_facility_group(world, 0, 0);
    world.journal.clear();
    world.get_mut::<SimClock>().turn = WEEKS_PER_QUARTER - 1;
    let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
    rates[0] = Fx::ONE;
    rates[1] = Fx::from_ratio(3, 2);
    let original_rates = rates.clone();
    let facility_opening = world.get::<FacilityTable>().cash[0];
    let bank_opening = world.get::<BankState>().international_reserve.clone();
    let kind = TransferKind::Purchase;
    post_mixed_purchases(world, kind);
    post_compound_purchases(world, &original_rates);
    let raw = world.journal.records().to_vec();
    assert_eq!(world.get::<GroupTable>().cash[0], 71);
    assert_eq!(world.get::<GroupTable>().cash[1] - outside_opening, 25);
    assert_eq!(world.get::<FacilityTable>().cash[0] - facility_opening, 54);
    let bank = &world.get::<BankState>().international_reserve;
    assert_eq!(
        (bank[0] - bank_opening[0], bank[1] - bank_opening[1]),
        (129, -79)
    );
    let nodes = ctx.services.get::<NodeTable>();
    let active = super::aggregate::current_quarter(world, nodes);
    let payer = &active.by_group[0].by_node[&home];
    assert_eq!(payer.cash_paid[&kind], 37);
    assert_eq!(payer.cash_paid[&TransferKind::FxFee], 12);
    assert!(!active.by_group[0].by_node.contains_key(&market));
    assert_eq!(active.by_group[1].by_node[&market].cash_received[&kind], 25);
    let group_sector = Account::Group(0).sector(world.get::<GroupTable>());
    assert_eq!(
        active.by_scope[&Scope::Continent(0)].cash[&(group_sector, Sector::S2, kind)],
        116
    );
    assert_eq!(world.journal.records(), raw);
    let db = (*ctx.services.database).clone();
    let map = (*ctx.services.map).clone();
    let mut sim = Simulation::load(db.clone(), map.clone(), &sim.save()).unwrap();
    let ctx = sim.context_mut();
    assert_eq!(ctx.world.journal.quoted_purchases, [0, 1, 2, 3]);
    crate::pipeline::finish_turn(ctx).unwrap();

    let loaded = Simulation::load(db, map, &sim.save()).unwrap();
    assert_mixed_purchase_archive(&loaded, &raw, &active, kind);
}

fn assert_mixed_purchase_archive(
    loaded: &crate::Simulation,
    raw: &[super::Record],
    active: &QuarterStats,
    kind: TransferKind,
) {
    use crate::clock::WEEKS_PER_QUARTER;
    let world = loaded.world();
    let mut archive = world
        .journal_archive
        .read_period(WEEKS_PER_QUARTER - 1)
        .unwrap()
        .unwrap();
    assert_eq!(archive.journal.records(), raw);
    assert_eq!(archive.journal.quoted_purchases, [0, 1, 2, 3]);
    assert!(world
        .journal_archive
        .reconciliation(WEEKS_PER_QUARTER - 1, 0)
        .is_none());
    assert!(world
        .journal_archive
        .reconciliation(WEEKS_PER_QUARTER - 1, 1)
        .is_none());
    assert_eq!(world.stats_history.quarters.back(), Some(active));
    let adjustments = super::aggregate::foreign_eliminations(loaded.context(), &archive).unwrap();
    let adjusted: std::collections::BTreeMap<_, _> = adjustments
        .iter()
        .map(|row| {
            (
                (row.flow, row.kind),
                (row.paid, row.received, row.reference_residual_q16),
            )
        })
        .collect();
    let half = i128::from(Fx::ONE_RAW / 2);
    assert_eq!(
        adjusted,
        [
            ((0, kind), (38, 25, half)),
            ((1, kind), (38, 25, half)),
            ((2, kind), (2, 1, half)),
            ((2, TransferKind::Fee), (1, 1, -half)),
            ((3, kind), (1, 1, half)),
            ((3, TransferKind::Fee), (0, 1, -half)),
        ]
        .into_iter()
        .collect()
    );
    let mut shared_anchor = archive.journal.foreign[3].clone();
    shared_anchor.received.clear();
    archive.journal.foreign.push(shared_anchor);
    let ambiguous = super::aggregate::foreign_eliminations(loaded.context(), &archive).unwrap();
    assert!(ambiguous.iter().all(|row| row.flow < 3));
}

fn post_mixed_purchases(world: &mut crate::WorldState, kind: TransferKind) {
    for (debit, fee, outside) in [(38, 4, false), (75, 8, true)] {
        let start = world.journal.records().len();
        assert_eq!(
            transfer(
                world,
                Account::Group(0),
                Account::InternationalReserve(0),
                debit,
                kind
            ),
            debit
        );
        assert_eq!(
            transfer(
                world,
                Account::InternationalReserve(1),
                Account::Facility(0),
                25,
                kind
            ),
            25
        );
        if outside {
            assert_eq!(
                transfer(
                    world,
                    Account::InternationalReserve(1),
                    Account::Group(1),
                    25,
                    kind
                ),
                25
            );
        }
        world.journal.link_quoted_purchase(0, 1, start);
        assert_eq!(
            transfer(
                world,
                Account::Group(0),
                Account::InternationalReserve(0),
                fee,
                TransferKind::FxFee
            ),
            fee
        );
    }
}

fn post_compound_purchases(world: &mut crate::WorldState, original_rates: &[Fx]) {
    let compound = |world: &mut crate::WorldState, goods, freight| {
        let start = world.journal.records().len();
        for (paid, kind) in [
            (goods, TransferKind::Purchase),
            (freight, TransferKind::Fee),
        ] {
            assert_eq!(
                transfer(
                    world,
                    Account::Group(0),
                    Account::InternationalReserve(0),
                    paid,
                    kind
                ),
                paid
            );
            assert_eq!(
                transfer(
                    world,
                    Account::InternationalReserve(1),
                    Account::Facility(0),
                    1,
                    kind
                ),
                1
            );
        }
        world.journal.link_quoted_purchase(0, 1, start);
    };
    compound(world, 2, 1);
    world.journal.close_rate_span(original_rates);
    world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_ratio(1, 2);
    compound(world, 1, 0);
    let lower_rates = world.get::<CurrencyState>().exchange_rate.clone();
    world.journal.close_rate_span(&lower_rates);
    world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_int(3);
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
