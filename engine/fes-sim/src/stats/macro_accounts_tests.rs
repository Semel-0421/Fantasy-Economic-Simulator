use super::aggregate::{current_quarter, reference_value, Scope};
use super::journal::Lane;
use super::journal_tests::{fixture, written_roads_fixture};
use super::macro_accounts::lines::{boundary_line, production_role, BoundaryLine, ProductionRole};
use super::macro_accounts::record::{line_total, record_week, BoundaryFlows, BoundaryTotals};
use super::office::is_wage;
use super::production_accounts::ProductionClass;
use super::series::period::PeriodRows;
use super::{Account, Journal, Record, TransferKind};
use crate::agents::{AgentTable, BankState, FacilityTable};
use crate::commands::{bonds::BuyBond, Command};
use crate::economy::CurrencyState;
use crate::world::{NodeBanks, NodeTable, RoadState, WorldState};
use crate::{SimContext, Simulation};
use fes_core::{Fx, WorldLevel};
use Account::*;

mod gdp;
mod money;
mod quantity;
mod real;

fn line(payer: Account, payee: Account, kind: TransferKind) -> Option<BoundaryLine> {
    boundary_line(&Record {
        payer,
        payee,
        amount: 1,
        kind,
        turn: 0,
    })
}

#[test]
fn every_production_class_has_the_role_of_the_boundary_table() {
    use ProductionClass::*;
    use ProductionRole::*;
    let table = [
        (FacilityOutput, MarketOutput),
        (FacilityListOutput, Comparator),
        (PurchasedInput, Intermediate),
        (StoredInput, Intermediate),
        (PurchasedAid, Intermediate),
        (StoredAid, Intermediate),
        (FacilityHaul, Intermediate),
        (TransportOutput, MarketOutput),
        (TransportPaid, Comparator),
        (HomeOutput, OwnAccountOutput),
        (ProductSubsidy, Memo),
        (StoredDeliveryQuote, Comparator),
        (DeliveredOffer, Comparator),
        (DeliveryFloatCoins, Comparator),
        (DeliveryBillFace, Comparator),
        (ConsignedOutput, Comparator),
        (TransportIntermediate, Memo),
        (AidSubsidy, Memo),
    ];
    let built = ProductionClass::ALL.map(|class| (class, production_role(class)));
    assert_eq!(built, table);
}

#[test]
fn a_reserve_wage_is_public_and_other_wages_are_private() {
    use TransferKind::{SurplusLevy, Upkeep, Wage, WeeklyWage};
    for kind in [Wage, WeeklyWage, Upkeep, SurplusLevy] {
        let of = |payer| line(payer, Households(0), kind);
        assert_eq!(of(BankReserve(0)), Some(BoundaryLine::PublicWages));
        // A state enterprise is in the state's sector and is no government.
        assert_eq!(of(Group(0)), Some(BoundaryLine::PrivateWages));
        assert_eq!(of(Facility(0)), Some(BoundaryLine::PrivateWages));
    }
}

#[test]
fn a_nobles_wage_is_no_company_wage() {
    for payer in [Noble(0), Player(0)] {
        let found = line(payer, Households(0), TransferKind::Wage);
        assert_eq!(found, Some(BoundaryLine::ServiceWages));
    }
}

#[test]
fn every_dividend_has_the_line_of_its_accounts() {
    use BoundaryLine::{CompanyDividends, Dividends, PassedOnDividends};
    let table = [
        (Venture(0), BankFund(0), CompanyDividends),
        (Facility(0), Group(0), CompanyDividends),
        (Venture(0), Households(0), Dividends),
        (Group(0), BankReserve(0), Dividends),
        (Group(0), CrownPurse(0), Dividends),
        (Group(0), Player(0), Dividends),
        (Group(0), BankVault(0), Dividends),
        (Group(0), NationalCustody(0), Dividends),
        (Group(0), InternationalReserve(0), Dividends),
        (Households(0), Player(0), PassedOnDividends),
        (Households(0), Group(0), PassedOnDividends),
    ];
    for (payer, payee, expected) in table {
        let found = line(payer, payee, TransferKind::Dividend);
        assert_eq!(found, Some(expected), "{payer:?} to {payee:?}");
    }
}

#[test]
fn a_crown_grant_has_no_line_and_the_states_purses_hold_no_money() {
    let grant = line(CrownPurse(0), BankReserve(0), TransferKind::CrownGrant);
    assert_eq!(grant, None);
    let sim = fixture();
    let groups = sim.world().get::<crate::agents::GroupTable>();
    for account in [BankReserve(0), DebtFund(0), CrownPurse(0)] {
        assert_eq!(
            account.money_class(groups),
            crate::stats::MoneyClass::BankOwn
        );
    }
}

type Rows = PeriodRows<(i32, u8), BoundaryTotals>;

fn region_of(nodes: &NodeTable, node: i32) -> i32 {
    super::aggregate::region_place(nodes, node)
}

/// The rows of one week made by `post`, which gets the world with an empty journal.
fn booked(post: impl FnOnce(&mut WorldState, &NodeTable)) -> (Simulation, Rows) {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    ctx.world.journal.clear();
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[0] = Fx::ONE;
    rates[1] = Fx::from_int(2);
    post(&mut ctx.world, nodes);
    let mut flows = BoundaryFlows::default();
    record_week(&mut flows, &ctx.world, nodes, 0);
    (sim, flows.current)
}

/// The world's (region, line, local coins) rows.
fn listed(rows: &Rows) -> Vec<(i32, u8, i128)> {
    let row = |(&(place, line), totals): (_, &BoundaryTotals)| (place, line, totals.local);
    rows.rows.iter().map(row).collect()
}

fn post(world: &mut WorldState, payer: Account, payee: Account, amount: i64, kind: TransferKind) {
    use crate::stats::transfer_from_buffer;
    let record = Record {
        payer,
        payee,
        amount,
        kind,
        turn: 0,
    };
    assert_eq!(transfer_from_buffer(world, record, &mut { amount }), amount);
}

/// A payment of 60 at home that arrives as 40 abroad.
fn post_foreign(world: &mut WorldState, payee: Account, kind: TransferKind, link: bool) {
    let home = world.account_continent_node(0);
    world.get_mut::<AgentTable>().home[0] = home;
    let start = world.journal.records().len();
    post(world, Merchant(0), InternationalReserve(0), 60, kind);
    post(world, InternationalReserve(1), payee, 40, kind);
    if link {
        world.journal.link_foreign(0, 1, start);
    }
}

fn check_foreign_once(kind: TransferKind, line: BoundaryLine) {
    for link in [true, false] {
        let mut home = -1;
        let (_, rows) = booked(|world, nodes| {
            let abroad = Households(world.account_continent_node(1));
            post_foreign(world, abroad, kind, link);
            home = region_of(nodes, world.account_continent_node(0));
        });
        let rows = listed(&rows);
        if link {
            assert_eq!(rows, [(home, line as u8, 60)]);
        } else {
            assert_eq!(rows.len(), 2);
        }
    }
}

#[test]
fn a_foreign_wage_is_counted_once() {
    check_foreign_once(TransferKind::Wage, BoundaryLine::PrivateWages);
}

#[test]
fn a_foreign_toll_is_counted_once() {
    check_foreign_once(TransferKind::RoadToll, BoundaryLine::RoadToll);
}

/// Two nodes of one continent in different regions, neither of them the first currency's seat.
fn two_regions(world: &WorldState, nodes: &NodeTable) -> (i32, i32) {
    let seat = world.account_continent_node(0);
    let mut found = (0..nodes.count() as i32).filter(|&node| {
        nodes.continent[node as usize] == 0
            && nodes.ancestor_at(node, WorldLevel::Region) >= 0
            && region_of(nodes, node) != region_of(nodes, seat)
    });
    let first = found.next().unwrap();
    let second = found.find(|&node| region_of(nodes, node) != region_of(nodes, first));
    (first, second.unwrap())
}

#[test]
fn a_refund_is_booked_where_the_tax_was() {
    let mut region = -1;
    let (_, rows) = booked(|world, nodes| {
        let (home, _) = two_regions(world, nodes);
        world.get_mut::<crate::agents::GroupTable>().node[0] = home;
        region = region_of(nodes, home);
        let (tax, refund) = (TransferKind::CompanyTax, TransferKind::CompanyTaxRefund);
        post(world, Group(0), BankReserve(0), 30, tax);
        post(world, CompanyTaxHold(0), Group(0), 10, refund);
    });
    assert_eq!(
        listed(&rows),
        [(region, BoundaryLine::CompanyTax as u8, 20)]
    );
}

#[test]
fn a_refund_lowers_company_tax() {
    let (sim, rows) = booked(|world, _| {
        let (tax, refund) = (TransferKind::CompanyTax, TransferKind::CompanyTaxRefund);
        post(world, Group(0), BankReserve(0), 30, tax);
        post(world, CompanyTaxHold(0), Group(0), 45, refund);
    });
    let nodes = sim.context().services.get::<NodeTable>();
    let node = sim.world().get::<crate::agents::GroupTable>().node[0];
    let continent = Scope::Continent(nodes.continent[node as usize]);
    let total = line_total(&rows, nodes, continent, BoundaryLine::CompanyTax);
    assert_eq!(total, -15 << 16);
}

#[test]
fn a_wage_paid_to_another_region_stays_with_the_payer() {
    let mut region = -1;
    let (_, rows) = booked(|world, nodes| {
        let (work, home) = two_regions(world, nodes);
        world.get_mut::<FacilityTable>().node[0] = work;
        region = region_of(nodes, work);
        post(world, Facility(0), Households(home), 9, TransferKind::Wage);
    });
    assert_eq!(
        listed(&rows),
        [(region, BoundaryLine::PrivateWages as u8, 9)]
    );
}

#[test]
fn a_road_toll_is_no_tax_line() {
    let (_, rows) = booked(|world, _| {
        for kind in [TransferKind::RoadToll, TransferKind::Tax] {
            post(world, Merchant(0), BankReserve(0), 5, kind);
        }
    });
    let lines: Vec<_> = listed(&rows).into_iter().map(|(_, l, n)| (l, n)).collect();
    let expected = [BoundaryLine::RoadToll, BoundaryLine::TaxMerchants];
    assert_eq!(lines, expected.map(|line| (line as u8, 5)));
}

/// The world's cash of a quarter in Q16, by the quarter fold and the paid legs it leaves out.
fn folded(
    world: &WorldState,
    nodes: &NodeTable,
    journal: &Journal,
    (stats, closing): (&super::aggregate::QuarterStats, &[Fx]),
    counts: fn(TransferKind) -> bool,
) -> i128 {
    let cash = &stats.by_scope[&Scope::World].cash;
    let local = cash.iter().filter(|((.., kind), _)| counts(*kind));
    let local: i128 = local.map(|(_, &amount)| i128::from(amount)).sum();
    let paid = journal.foreign_flows().iter().flat_map(|flow| &flow.paid);
    let paid = paid.filter_map(|&index| {
        let record = journal.records()[index];
        let node = journal.recorded_node(record.payer, Lane::Cash, index);
        let node = node.unwrap_or_else(|| record.payer.node(world));
        let rates = journal.rates(Lane::Cash, index, closing);
        let currency = Some(nodes.continent[node as usize]);
        counts(record.kind).then(|| reference_value(rates, currency, record.amount))
    });
    (local + paid.map(i128::from).sum::<i128>()) << 16
}

/// The played quarter and one made by hand, which has a foreign posting of the kind.
fn check_agreement(counts: fn(TransferKind) -> bool, kind: TransferKind, lines: &[BoundaryLine]) {
    let total = |rows: &Rows, nodes: &NodeTable| -> i128 {
        let of = |&line: &BoundaryLine| line_total(rows, nodes, Scope::World, line);
        lines.iter().map(of).sum()
    };
    let mut sim = fixture();
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let period = world.journal_archive.read_period(12).unwrap().unwrap();
    let stats = world.stats_history.quarters.back().unwrap();
    let rows = world.stats_series.boundary.quarters.back().unwrap();
    let fold = (stats, period.closing_rates.as_slice());
    let expected = folded(world, nodes, &period.journal, fold, counts);
    // The fixture builds nothing in its first quarter; the quarter made by hand does.
    assert!(expected > 0 || kind == TransferKind::Construction);
    assert_eq!(total(rows, nodes), expected);

    let (sim, rows) = booked(|world, _| {
        let abroad = Households(world.account_continent_node(1));
        if kind != TransferKind::Dividend {
            post_foreign(world, abroad, kind, true);
        }
        post(world, Facility(0), abroad, 7, kind);
    });
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let stats = current_quarter(world, nodes);
    let fold = (
        &stats,
        world.get::<CurrencyState>().exchange_rate.as_slice(),
    );
    let expected = folded(world, nodes, &world.journal, fold, counts);
    assert!(expected > 0);
    assert_eq!(total(&rows, nodes), expected);
}

#[test]
fn wages_agree_with_the_quarter_fold() {
    use BoundaryLine::{PrivateWages, PublicWages, ServiceWages};
    let lines = [PublicWages, PrivateWages, ServiceWages];
    check_agreement(is_wage, TransferKind::Wage, &lines);
}

#[test]
fn dividends_agree_with_the_quarter_fold() {
    use BoundaryLine::{CompanyDividends, Dividends, PassedOnDividends};
    let lines = [Dividends, CompanyDividends, PassedOnDividends];
    let kind = TransferKind::Dividend;
    check_agreement(|kind| kind == TransferKind::Dividend, kind, &lines);
}

#[test]
fn construction_agrees_with_the_quarter_fold() {
    let kind = TransferKind::Construction;
    let lines = [BoundaryLine::Construction];
    check_agreement(|kind| kind == TransferKind::Construction, kind, &lines);
}

/// Buys a bond of nation 0 for the player.
fn buy_state_bond(ctx: &mut SimContext) {
    for coins in &mut ctx.world.get_mut::<crate::agents::PlayerState>().coins {
        *coins += 100_000;
    }
    // Room for the sale: a state borrows against its expected tax.
    ctx.world
        .get_mut::<crate::economy::fiscal::Fiscal>()
        .expected[0] = 100_000_000;
    BuyBond {
        issuer: !0,
        amount: 10_000,
    }
    .apply(ctx);
}

#[test]
fn a_year_of_boundary_rows_is_the_sum_of_its_quarters() {
    let mut sim = fixture();
    for _ in 0..52 {
        sim.step().unwrap();
    }
    let boundary = &sim.world().stats_series.boundary;
    let mut sum = Rows::default().rows;
    for quarter in &boundary.quarters {
        for (&key, &totals) in &quarter.rows {
            sum.entry(key).or_default().add(totals);
        }
    }
    assert_eq!(boundary.yearly.back().unwrap().rows, sum);
}

#[test]
fn public_wages_by_source_add_up_to_public_wages() {
    use BoundaryLine::*;
    let mut sim = written_roads_fixture();
    let ctx = sim.context_mut();
    ctx.world.get_mut::<BankState>().reserve[0] += 100_000_000;
    let owner = &mut ctx.world.get_mut::<RoadState>().owner;
    owner[0] = 0;
    for week in 0..26 {
        if week % 13 == 0 {
            buy_state_bond(sim.context_mut());
        }
        sim.step().unwrap();
    }
    let nodes = sim.context().services.get::<NodeTable>();
    let sources = [WagesFromExcess, WagesToTowns, WagesFromBonds, WagesForRoads];
    let mut seen = [0; 4];
    for quarter in &sim.world().stats_series.boundary.quarters {
        let regions = quarter.rows.keys().map(|&(place, _)| Scope::Region(place));
        let nations = (0..nodes.count() as i32).map(Scope::Nation);
        let continents = (0..nodes.continent_count()).map(Scope::Continent);
        for scope in regions
            .chain(nations)
            .chain(continents)
            .chain([Scope::World])
        {
            let by_source = sources.map(|line| line_total(quarter, nodes, scope, line));
            let public = line_total(quarter, nodes, scope, PublicWages);
            assert_eq!(by_source.iter().sum::<i128>(), public, "{scope:?}");
        }
        for (seen, line) in seen.iter_mut().zip(sources) {
            *seen += line_total(quarter, nodes, Scope::World, line);
        }
    }
    assert!(seen.iter().all(|&total| total > 0), "{seen:?}");
}

/// The nation's rows of a week in which only the bond is booked.
fn bond_wages(sim: &mut Simulation) -> i128 {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let mut flows = BoundaryFlows::default();
    record_week(&mut flows, &ctx.world, nodes, ctx.turn());
    let line = BoundaryLine::WagesFromBonds;
    flows
        .current
        .rows
        .iter()
        .filter(|((_, l), _)| *l == line as u8)
        .map(|(_, t)| t.local)
        .sum()
}

#[test]
fn a_bought_state_bond_is_marked_as_bond_wages() {
    let mut sim = fixture();
    sim.step().unwrap();
    buy_state_bond(sim.context_mut());
    assert_eq!(bond_wages(&mut sim), 10_000);
    let services = &sim.context().services;
    let (db, map) = (&services.database, &services.map);
    let mut loaded = Simulation::load((**db).clone(), (**map).clone(), &sim.save()).unwrap();
    assert_eq!(bond_wages(&mut loaded), 10_000);
    for sim in [&mut sim, &mut loaded] {
        sim.step().unwrap();
        let nodes = sim.context().services.get::<NodeTable>();
        let series = &sim.world().stats_series;
        let nation = nodes.continent[Account::BankReserve(0).node(sim.world()) as usize];
        let rows = &series.boundary.current;
        let line = BoundaryLine::WagesFromBonds;
        let total = line_total(rows, nodes, Scope::Continent(nation), line);
        assert!(total >= 100 << 16);
        assert!(series.public_wages.ranges.is_empty());
    }
    assert_eq!(sim.world().stats_series, loaded.world().stats_series);
}

#[test]
fn a_preview_leaves_no_mark() {
    let mut sim = fixture();
    sim.step().unwrap();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let mut places = 0..nodes.count() as i32;
    let desk = places.find(|&node| banks.branch_nation(nodes, node) == 0);
    ctx.world.get_mut::<crate::agents::PlayerState>().node = desk.unwrap();
    buy_state_bond(ctx);
    let marks = sim.world().stats_series.public_wages.clone();
    assert_eq!(marks.ranges.len(), 1);
    let before = super::save_section(sim.world());
    let order = BuyBond {
        issuer: !0,
        amount: 10_000,
    };
    assert_eq!(sim.preview_queued(&order).error, None);
    assert_eq!(sim.world().stats_series.public_wages, marks);
    assert_eq!(super::save_section(sim.world()).bytes, before.bytes);
}
