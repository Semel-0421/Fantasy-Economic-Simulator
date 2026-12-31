use crate::agents::buildings::BuildingState;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::hiring::pay_weekly_wages;
use crate::agents::intermediation::tax::{
    TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey,
};
use crate::agents::intermediation::tax_books;
use crate::agents::merchants::aggregate::{run_flow, FlowInputs, Pool};
use crate::agents::merchants::statics::Statics;
use crate::agents::{AgentTable, BankState, ContractTable, GroupTable, LodState, PolicyState};
use crate::economy::markets::InventoryBasis;
use crate::economy::MarketStore;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{Account, TransferKind};
use crate::world::{LandEntries, LandEntry, Levy, NodeTable, NodeTolls, RouteTable};
use crate::{SimContext, Simulation, SimulationBuilder};
use fes_core::{testing::written_roads_data_dir, Fx, RouteTerrain, SimDetail};
use fes_data::FileDataSource;
use std::collections::BTreeMap;
use std::sync::Arc;

fn enroll_merchant(ctx: &mut SimContext, row: usize, kind: u8, node: i32) -> i32 {
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(kind, node, -1, 30, false);
    place_merchant(ctx, row, node, group);
    let currency = ctx.services.get::<NodeTable>().continent[node as usize];
    let turn = ctx.turn();
    assert!(ctx
        .world
        .get_mut::<ContractTable>()
        .company_tax
        .open_period(
            TaxPeriodKey {
                taxpayer: Account::Group(group),
                start_turn: turn,
            },
            TaxJurisdictionPeriod {
                nation: 0,
                currency,
                rate_permille: 200,
                end_turn: None,
            },
        ));
    group
}

fn place_merchant(ctx: &mut SimContext, row: usize, node: i32, group: i32) {
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.owner[row] = OWNER_NPC;
    agents.home[row] = node;
    agents.node[row] = node;
    agents.group[row] = group;
    agents.cash[row] = 1_000;
}

fn isolate_route(ctx: &mut SimContext, foreign: bool) -> (usize, usize, usize, usize, usize) {
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let (route, from, to, source, dest) = (0..routes.count())
        .find_map(|r| {
            let from = routes.from[r] as usize;
            let to = routes.to[r] as usize;
            if (nodes.continent[from] != nodes.continent[to]) != foreign {
                return None;
            }
            let source = markets.market_cell_start[from] as usize;
            let end = source + markets.market_cell_count[from] as usize;
            (source..end).find_map(|cell| {
                let good = markets.cell_good[cell];
                markets
                    .try_find_cell(to, good)
                    .map(|dest| (r, from, to, cell, dest))
            })
        })
        .expect("a route with a shared market good");
    let routes = ctx.services.get_mut::<RouteTable>();
    routes.out_start[from] = routes
        .route_index
        .iter()
        .position(|&r| r == route as i32)
        .unwrap() as i32;
    routes.out_count[from] = 1;
    (route, from, to, source, dest)
}

fn run_single_route(ctx: &mut SimContext, route: usize, from: usize, to: usize, rate: Fx) {
    let nodes = ctx.services.get::<NodeTable>();
    let coins = nodes.continent_count() as usize;
    let size = nodes.count();
    let mut pool = Pool {
        capacity: vec![0; size],
        carriers: vec![Vec::new(); size],
        spend: vec![Fx::ONE_RAW; size],
        min_margin: vec![0; size],
        vehicle_unit: vec![Fx::ONE_RAW; size],
        vehicle_danger: vec![Fx::ONE_RAW; size],
        ..Pool::default()
    };
    pool.carriers[from].push((0, 100_000));
    pool.carriers[to].push((1, 100_000));
    pool.capacity[from] = 100_000;
    let routes = ctx.services.get::<RouteTable>().count();
    let mut expected_loss = vec![0; routes];
    expected_loss[route] = Fx::from_permille(333).raw();
    let origin = nodes.continent[from] as usize;
    let destination = nodes.continent[to] as usize;
    let mut coin_rate = vec![Fx::ONE_RAW; coins * coins];
    coin_rate[origin * coins + destination] = rate.raw();
    coin_rate[destination * coins + origin] = (Fx::ONE / rate).raw();
    let inputs = FlowInputs {
        statics: &Statics::new(ctx),
        coin_rate: &coin_rate,
        route_cost: &vec![Fx::ONE_RAW; routes],
        route_expected_loss: &expected_loss,
    };
    run_flow(ctx, &mut pool, &inputs);
}

fn flow_simulation() -> Simulation {
    let data = FileDataSource::new(written_roads_data_dir());
    let mut sim = SimulationBuilder::from_data(&data, 42)
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = 3;
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.merchant_flow_wage = Fx::from_permille(500);
    config.merchant_flow_share = Fx::ONE;
    config.merchant_cross_flow = Fx::ONE;
    sim
}

fn stock_markets(ctx: &mut SimContext, from: usize, to: usize, source: usize, dest: usize) -> i32 {
    ctx.services.get_mut::<LodState>().detail[from] = SimDetail::Aggregate as u8;
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff[to] = Fx::from_permille(100).raw();
    tolls.specialty_surcharge[to] = 0;
    ctx.world.get_mut::<PolicyState>().licensed.fill(0);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.lots = Default::default();
    markets.price[source] = 10;
    markets.price[dest] = 30;
    let good = markets.cell_good[source];
    let seller = Account::Households(from as i32);
    // Five of the six purchased units come from the first lot, and four of these survive.
    for units in [5, 1, 94] {
        assert!(markets.lots.consign_at(source, seller, units, 10));
    }
    ctx.world.journal.clear();
    good
}

#[test]
fn foreign_aggregate_import_releases_loss_and_keeps_payroll_distinct() {
    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    Arc::make_mut(&mut ctx.services.database)
        .config
        .exchange_fee = Fx::from_permille(120);
    let (route, from, to, source, dest) = isolate_route(ctx, true);
    let carrier = enroll_merchant(ctx, 0, KIND_CARRIER, from as i32);
    let importer = enroll_merchant(ctx, 1, KIND_TRADING_COMPANY, to as i32);
    let nodes = ctx.services.get::<NodeTable>();
    let (origin, destination) = (nodes.continent[from], nodes.continent[to]);
    let cash = &mut ctx.world.get_mut::<BankState>().international_reserve;
    cash.fill(0);
    cash[origin as usize] = 66;
    let good = stock_markets(ctx, from, to, source, dest);
    run_single_route(ctx, route, from, to, Fx::ONE);

    let buyer = Account::Merchant(1);
    let entries = ctx.world.journal.records();
    for (kind, amount) in [
        (TransferKind::Purchase, 60),
        (TransferKind::Fee, 6),
        (TransferKind::FxFee, 8),
        (TransferKind::ShipperToll, 18),
    ] {
        assert!(entries
            .iter()
            .any(|line| line.payer == buyer && line.kind == kind && line.amount == amount));
    }
    assert_eq!(&ctx.world.get::<AgentTable>().cash[..2], &[1_003, 908]);
    assert!(entries.iter().any(|line| line.payer == Account::Merchant(0)
        && line.kind == TransferKind::Wage
        && line.amount == 3));
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(
        (markets.sold_owned[source], markets.deposited_owned[dest]),
        (6, 4)
    );
    let lot = markets.lots.quote(dest, Account::Genesis, 6)[0];
    assert_eq!(
        (lot.owner, lot.units, lot.basis.unwrap().book),
        (buyer, 4, 60)
    );
    let key = CarryingLossKey {
        group: Some(importer),
        node: from as i32,
        good,
        owner: buyer,
        currency: destination,
        cause: CarryingLossCause::RoadTheft,
    };
    let loss = ctx
        .world
        .loss_evidence
        .carrying
        .current
        .get(&key)
        .expect("lost import basis");
    assert_eq!(
        (loss.known_units, loss.legal_cost, loss.group_cost),
        (2, 32, 32)
    );

    assert_company_tax_and_payroll(ctx, buyer, destination, [carrier, importer]);
}

#[test]
fn domestic_aggregate_flow_releases_its_lost_basis() {
    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, false);
    let company = enroll_merchant(ctx, 0, KIND_TRADING_COMPANY, from as i32);
    // Six units at 10 purchase + 3 toll + 8 flow wage each.
    ctx.world.get_mut::<AgentTable>().cash[0] = 126;
    let currency = ctx.services.get::<NodeTable>().continent[from];
    let good = stock_markets(ctx, from, to, source, dest);
    run_single_route(ctx, route, from, to, Fx::ONE);

    let buyer = Account::Merchant(0);
    let markets = ctx.world.get::<MarketStore>();
    let lot = markets.lots.quote(dest, Account::Genesis, 6)[0];
    assert_eq!(
        (lot.owner, lot.units, lot.basis.unwrap().book),
        (buyer, 4, 84)
    );
    let key = CarryingLossKey {
        group: Some(company),
        node: from as i32,
        good,
        owner: buyer,
        currency,
        cause: CarryingLossCause::RoadTheft,
    };
    let loss = ctx
        .world
        .loss_evidence
        .carrying
        .current
        .get(&key)
        .expect("lost domestic basis");
    assert_eq!(
        (loss.known_units, loss.legal_cost, loss.group_cost),
        (2, 42, 42)
    );
    let nodes = ctx.services.get::<NodeTable>();
    tax_books::accrue_week(&mut ctx.world, nodes);
    let amounts: Vec<_> = ctx
        .world
        .get::<ContractTable>()
        .company_tax
        .accruals()
        .iter()
        .filter(|line| line.actor == buyer)
        .map(|line| (line.kind, line.amount))
        .collect();
    let loss = (TaxEntryKind::CargoLoss, TaxAmount::from_coins(21));
    assert_eq!(amounts, [loss, loss]);
}

#[test]
fn aggregate_carrier_does_not_buy_domestic_stock_or_import_on_own_account() {
    for foreign in [false, true] {
        let mut sim = flow_simulation();
        let ctx = sim.context_mut();
        let (route, from, to, source, dest) = isolate_route(ctx, foreign);
        let buyer = if foreign {
            enroll_merchant(ctx, 0, KIND_CARRIER, from as i32);
            enroll_merchant(ctx, 1, KIND_CARRIER, to as i32)
        } else {
            enroll_merchant(ctx, 0, KIND_CARRIER, from as i32)
        };
        ctx.world
            .get_mut::<BankState>()
            .international_reserve
            .fill(10_000);
        stock_markets(ctx, from, to, source, dest);
        run_single_route(ctx, route, from, to, Fx::ONE);
        assert_eq!(ctx.world.get::<MarketStore>().sold_owned[source], 0);
        assert!(ctx.world.journal.goods().is_empty());

        ctx.world.get_mut::<GroupTable>().kind[buyer as usize] = KIND_TRADING_COMPANY;
        run_single_route(ctx, route, from, to, Fx::ONE);
        assert!(ctx.world.get::<MarketStore>().sold_owned[source] > 0);
        assert!(!ctx.world.journal.goods().is_empty());
    }
}

#[test]
fn aggregate_carrier_can_fill_funded_procurement() {
    use crate::agents::requests::{NewRequest, Poster, RequestBoard};
    use crate::testing::requests::post_funded;
    use fes_core::QualityGrade;

    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, false);
    enroll_merchant(ctx, 0, KIND_CARRIER, from as i32);
    let good = stock_markets(ctx, from, to, source, dest);
    ctx.services.get_mut::<LodState>().detail[to] = SimDetail::Aggregate as u8;
    let turn = ctx.turn();
    let request = NewRequest {
        poster: Poster::Town(to as i32),
        node: to as i32,
        good,
        min_grade: QualityGrade::Low,
        quantity: 2,
        reward: 100,
        posted: turn - 1,
        deadline: turn + 60,
    };
    post_funded(&mut ctx.world, request, Account::Noble(to as i32));
    run_single_route(ctx, route, from, to, Fx::ONE);
    let request = ctx.world.get::<RequestBoard>().requests()[0];
    assert_eq!((request.open, request.reserved), (0, 2));
    assert!(ctx.world.journal.records().iter().any(|entry| {
        matches!(entry.payer, Account::RequestEscrow(_))
            && entry.payee == Account::Merchant(0)
            && entry.kind == TransferKind::Fee
            && entry.amount > 0
    }));
}

#[test]
fn a_request_toll_is_a_road_toll() {
    use crate::agents::requests::{NewRequest, Poster, RequestBoard};
    use crate::testing::requests::post_funded;

    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, false);
    enroll_merchant(ctx, 0, KIND_CARRIER, from as i32);
    let good = stock_markets(ctx, from, to, source, dest);
    ctx.services.get_mut::<LodState>().detail[to] = SimDetail::Aggregate as u8;
    let turn = ctx.turn();
    let request = NewRequest {
        poster: Poster::Town(to as i32),
        node: to as i32,
        good,
        min_grade: fes_core::QualityGrade::Low,
        quantity: 2,
        reward: 100,
        posted: turn - 1,
        deadline: turn + 60,
    };
    post_funded(&mut ctx.world, request, Account::Noble(to as i32));
    run_single_route(ctx, route, from, to, Fx::ONE);
    let filled = ctx.world.get::<RequestBoard>().requests()[0].reserved;
    let tolls: Vec<_> = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| {
            matches!(r.payer, Account::RequestEscrow(_))
                && matches!(r.payee, Account::BankReserve(_))
        })
        .collect();
    assert!(filled > 0 && !tolls.is_empty());
    assert!(tolls.iter().all(|r| r.kind == TransferKind::RoadToll));
    // A tenth of the price of 10, for each unit.
    assert_eq!(tolls.iter().map(|r| r.amount).sum::<i64>(), filled);
}

#[test]
fn same_group_import_preserves_tax_cost_without_a_book_basis() {
    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    Arc::make_mut(&mut ctx.services.database)
        .config
        .exchange_fee = Fx::from_permille(120);
    let (route, from, to, source, dest) = isolate_route(ctx, true);
    let company = enroll_merchant(ctx, 1, KIND_TRADING_COMPANY, to as i32);
    place_merchant(ctx, 0, from as i32, company);
    let nodes = ctx.services.get::<NodeTable>();
    let (origin, destination) = (nodes.continent[from], nodes.continent[to]);
    let reserve = &mut ctx.world.get_mut::<BankState>().international_reserve;
    reserve.fill(0);
    reserve[origin as usize] = 66;
    let good = stock_markets(ctx, from, to, source, dest);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[dest] = 60;
    markets.lots = Default::default();
    let seller = Account::Merchant(0);
    assert!(markets.lots.consign_at(source, seller, 3, 10));
    // This lot already carries 7.5 coins of tax cost, worth 15 in the buyer's currency.
    let carried = i128::from(Fx::ONE_RAW) * 15 / 2;
    assert!(markets.lots.consign_with_basis(
        source,
        seller,
        2,
        10,
        InventoryBasis::tax_only(company, carried)
    ));
    assert!(markets.lots.consign_at(source, seller, 95, 10));
    run_single_route(ctx, route, from, to, Fx::from_int(2));

    let markets = ctx.world.get::<MarketStore>();
    let lots = markets.lots.quote(dest, Account::Genesis, 6);
    // Freight 12 + FX fee 16 + toll 36 are capitalized across all six units.
    let arrived: Vec<_> = lots
        .iter()
        .map(|lot| {
            let basis = lot.basis.expect("known tax basis");
            (lot.units, basis.book_cost(), basis.tax_cost_raw(company))
        })
        .collect();
    assert_eq!(
        arrived,
        [
            (3, None, TaxAmount::from_coins(32).raw()),
            (1, None, TaxAmount::from_coins(18).raw()),
        ]
    );
    let buyer = Account::Merchant(1);
    let key = CarryingLossKey {
        group: Some(company),
        node: from as i32,
        good,
        owner: buyer,
        currency: destination,
        cause: CarryingLossCause::RoadTheft,
    };
    let loss = ctx
        .world
        .loss_evidence
        .carrying
        .current
        .get(&key)
        .expect("unpriced carrying loss");
    assert_eq!(
        (loss.known_units, loss.unknown_units, loss.legal_cost),
        (0, 2, 0)
    );
    let charges: Vec<_> = ctx
        .world
        .get::<ContractTable>()
        .company_tax
        .accruals()
        .iter()
        .filter(|entry| entry.actor == buyer && entry.kind == TaxEntryKind::CargoLoss)
        .map(|entry| entry.amount)
        .collect();
    assert_eq!(
        charges,
        [TaxAmount::from_coins(18), TaxAmount::from_coins(11)]
    );
}

fn assert_company_tax_and_payroll(
    ctx: &mut SimContext,
    buyer: Account,
    destination: i32,
    employers: [i32; 2],
) {
    let nodes = ctx.services.get::<NodeTable>();
    assert!(pay_weekly_wages(&mut ctx.world, nodes, 11) >= 22);
    for group in employers {
        assert!(ctx.world.journal.records().iter().any(|line| {
            line.payer == Account::Group(group)
                && line.kind == TransferKind::WeeklyWage
                && line.amount == 11
        }));
    }
    tax_books::accrue_week(&mut ctx.world, nodes);
    let accruals = ctx.world.get::<ContractTable>().company_tax.accruals();
    let buyer_entries: Vec<_> = accruals
        .iter()
        .filter(|line| line.actor == buyer)
        .map(|line| (line.week, line.currency, line.kind, line.amount))
        .collect();
    let loss = (
        3,
        destination,
        TaxEntryKind::CargoLoss,
        TaxAmount::from_coins(16),
    );
    assert_eq!(buyer_entries, [loss, loss]);
    assert!(accruals
        .iter()
        .all(|line| line.actor != Account::Merchant(0)));
    for group in employers {
        let wage_entries: Vec<_> = accruals
            .iter()
            .filter(|line| line.actor == Account::Group(group))
            .map(|line| (line.kind, line.amount))
            .collect();
        assert_eq!(
            wage_entries,
            [(TaxEntryKind::Wage, TaxAmount::from_coins(11))]
        );
    }
}

/// Coins a week's flow over one route pays to states and the units it sells.
/// The one route becomes a way over the tiles that enters the region of its end on tile 7, where
/// nobody asks for the toll.
fn slip_in(ctx: &mut SimContext, route: usize) {
    let routes = ctx.services.get_mut::<RouteTable>();
    let (from, to) = (routes.from[route], routes.to[route]);
    let levy = Levy {
        toll: Some(to),
        surcharge: None,
        market: to,
    };
    let entry = LandEntry {
        from,
        to,
        weeks: routes.travel_turns[route],
        charge: routes.cost_per_unit[route],
        base_fee: 0,
        road: false,
        arrives_by_road: false,
        danger: Fx::ZERO,
        tiles: vec![6, 7],
        gates: Vec::new(),
        untolled: vec![(7, levy)],
    };
    routes.land = Some(LandEntries {
        first_route: route,
        entries: vec![entry],
        water_danger: vec![0; routes.from.len()],
        levies: vec![Vec::new(); routes.from.len()],
    });
}

#[test]
fn a_flow_without_a_gate_counts_the_tolls_it_would_have_paid() {
    for foreign in [false, true] {
        let mut sim = flow_simulation();
        let ctx = sim.context_mut();
        let (route, from, to, source, dest) = isolate_route(ctx, foreign);
        slip_in(ctx, route);
        enroll_merchant(ctx, 0, KIND_TRADING_COMPANY, from as i32);
        enroll_merchant(ctx, 1, KIND_TRADING_COMPANY, to as i32);
        stock_markets(ctx, from, to, source, dest);
        run_single_route(ctx, route, from, to, Fx::ONE);
        // A tenth of the price of 30 at the core, for each unit.
        let sold = i64::from(ctx.world.get::<MarketStore>().sold_owned[source]);
        assert!(sold > 0);
        let missed = &ctx.world.get::<BuildingState>().untolled_year;
        let due = BTreeMap::from([(7, 3 * sold)]);
        assert_eq!(missed, &due, "foreign {foreign}");
    }
}

fn levied(foreign: bool, terrain: RouteTerrain) -> (i64, i32) {
    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, foreign);
    ctx.services.get_mut::<RouteTable>().terrain[route] = terrain as u8;
    enroll_merchant(ctx, 0, KIND_TRADING_COMPANY, from as i32);
    enroll_merchant(ctx, 1, KIND_TRADING_COMPANY, to as i32);
    stock_markets(ctx, from, to, source, dest);
    run_single_route(ctx, route, from, to, Fx::ONE);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<crate::world::NodeBanks>();
    let customs = crate::agents::money_ledger::state_account(nodes, banks, to as i32);
    let records = ctx.world.journal.records().iter();
    let paid = records.filter(|r| r.payee == customs).map(|r| r.amount);
    (
        paid.sum(),
        ctx.world.get::<MarketStore>().sold_owned[source],
    )
}

#[test]
fn a_flow_pays_no_tariff_for_a_trail_arrival() {
    for foreign in [false, true] {
        let road = levied(foreign, RouteTerrain::Road);
        assert!(road.0 > 0 && road.1 > 0, "foreign {foreign}: {road:?}");
        let trail = levied(foreign, RouteTerrain::Trail);
        assert_eq!(trail.0, 0, "foreign {foreign}");
        assert!(trail.1 >= road.1, "foreign {foreign}");
    }
}

/// What the state at a request's place takes of the reward when the goods come by this way, and what
/// the books say it missed.
fn request_tolls(way: impl Fn(&mut SimContext, usize)) -> (i64, i64) {
    use crate::agents::requests::{NewRequest, Poster, RequestBoard};
    use crate::testing::requests::post_funded;

    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, false);
    enroll_merchant(ctx, 0, KIND_CARRIER, from as i32);
    let good = stock_markets(ctx, from, to, source, dest);
    ctx.services.get_mut::<LodState>().detail[to] = SimDetail::Aggregate as u8;
    way(ctx, route);
    let turn = ctx.turn();
    let request = NewRequest {
        poster: Poster::Town(to as i32),
        node: to as i32,
        good,
        min_grade: fes_core::QualityGrade::Low,
        quantity: 2,
        reward: 100,
        posted: turn - 1,
        deadline: turn + 9,
    };
    post_funded(&mut ctx.world, request, Account::Noble(to as i32));
    run_single_route(ctx, route, from, to, Fx::ONE);
    assert_eq!(ctx.world.get::<RequestBoard>().requests()[0].reserved, 2);
    let records = ctx.world.journal.records().iter();
    let paid = records
        .filter(|r| matches!(r.payer, Account::RequestEscrow(_)))
        .filter(|r| r.kind == TransferKind::RoadToll)
        .map(|r| r.amount);
    let missed = &ctx.world.get::<BuildingState>().untolled_year;
    (paid.sum(), missed.values().sum())
}

#[test]
fn a_request_filled_by_flow_pays_no_tariff_for_a_trail_arrival() {
    let terrain = |terrain: RouteTerrain| {
        move |ctx: &mut SimContext, route: usize| {
            ctx.services.get_mut::<RouteTable>().terrain[route] = terrain as u8;
        }
    };
    let (paid, missed) = request_tolls(terrain(RouteTerrain::Road));
    assert!(paid > 0 && missed == 0);
    assert_eq!(request_tolls(terrain(RouteTerrain::Trail)), (0, 0));
    // Over the tiles the books say what a gate would have asked: by the price of 30 at the core,
    // not by that of 10 at the source.
    assert_eq!(request_tolls(slip_in), (0, 3 * paid));
}

#[cfg(test)]
mod sovereign_flow_tests;

/// A dear good in a large stock: the price times the units is past 2^47.
#[test]
fn a_large_stock_of_a_dear_good_flows_by_its_margin() {
    let half = |sell: i64| (sell / 2) << Fx::FRACTION_BITS;
    for (units, sell) in [
        (100, 40),
        (50_000_000, 7_360_500),
        (i64::from(i32::MAX), 1 << 30),
    ] {
        assert_eq!(super::earned_units(units, half(sell), sell), units / 2);
    }
}
