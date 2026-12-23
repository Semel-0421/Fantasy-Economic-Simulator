use super::{quarterly_role_candidates, retail_route, Opportunities, RoleReservations, TradeBuyer};
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::{KIND_CARRIER, KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::CarriageMode;
use crate::agents::intermediation::expected_profit::SpecialistRole;
use crate::agents::merchants::traits::{trait_of, AGGRESSIVE, EXPEDITION};
use crate::agents::{AgentTable, GroupTable, LodState};
use crate::clock::WEEKS_PER_QUARTER;
use crate::commands::travel::find_route;
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, NodeTolls, RouteHazards, RouteTable};
use crate::{SimContext, Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_core::{QualityGrade, RouteTerrain, SimDetail, WorldLevel};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};
use std::collections::BTreeSet;

fn reload(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap()
}

fn set_detail(ctx: &mut SimContext, detail: SimDetail) {
    // These services are derived and start fresh when a world is reloaded.
    ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
    ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
}

fn trade_fixture(ctx: &mut SimContext) -> (usize, i32) {
    let nodes = ctx.services.get::<NodeTable>();
    let origin = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
    let destination = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    let good = ctx
        .services
        .database
        .try_get_good("grain", QualityGrade::Low)
        .unwrap()
        .0;
    let groups = ctx.world.get_mut::<GroupTable>();
    let carrier = groups.add(KIND_CARRIER, origin, -1, 2_000, false);
    let vendor = groups.add(KIND_PRIVATE_ENTERPRISE, origin, -1, 0, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.mode.fill(0);
    let row = agents.add(origin, OWNER_NPC, 0, MODE_AUTOMATED, 1_000);
    agents.group[row] = carrier;

    let markets = ctx.world.get_mut::<MarketStore>();
    let source = markets.try_find_cell(origin as usize, good).unwrap();
    let target = markets.try_find_cell(destination as usize, good).unwrap();
    let units = markets.consign_room(source).min(32);
    assert!(units > 0);
    assert!(markets.consign_owned(source, Account::Group(vendor), units));
    markets.price[source] = 1;
    markets.price[target] = 100;
    markets.weekly_demand[target] = 100;
    let payer = ctx.world.household_account_node(destination);
    let below_target = 100_000 - ctx.world.get::<HouseholdCash>().cash[payer as usize];
    assert!(below_target >= 0);
    transfer(
        &mut ctx.world,
        Account::Genesis,
        Account::Households(payer),
        below_target,
        TransferKind::Seeding,
    );
    let households = ctx.world.get_mut::<HouseholdCash>();
    households.pending_units[target] = 100;
    (row, carrier)
}

fn assert_specialty(sim: &Simulation, row: usize, group: i32, kind: u8) {
    assert_eq!(sim.world().get::<AgentTable>().group[row], group);
    assert_eq!(sim.world().get::<GroupTable>().kind[group as usize], kind);
}

#[test]
fn live_opportunity_changes_role_at_quarter_opening_after_reload() {
    for (mode, detail, carriage) in [
        (1, SimDetail::Detailed, CarriageMode::Detailed),
        (2, SimDetail::Aggregate, CarriageMode::Aggregate),
    ] {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.lod_mode = mode;
        db.config.merchant_upkeep.fill(0);
        db.config.labor_weekly_wage = 1;
        db.config.licensed_merchant_permille = 0;
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let (row, group) = trade_fixture(sim.context_mut());
        set_detail(sim.context_mut(), detail);

        // The fixture is immediately before Q2. The preceding week's opening has no role review.
        sim.ctx.clock_mut().turn = WEEKS_PER_QUARTER - 1;
        crate::pipeline::begin_turn(sim.context_mut()).unwrap();
        assert_specialty(&sim, row, group, KIND_CARRIER);
        sim.ctx.clock_mut().turn = WEEKS_PER_QUARTER;

        let mut restored = reload(&sim);
        set_detail(restored.context_mut(), detail);
        for branch in [&mut sim, &mut restored] {
            assert_specialty(branch, row, group, KIND_CARRIER);
            let ctx = branch.context_mut();
            assert_eq!(CarriageMode::for_row(ctx, row as i32), Some(carriage));
            let candidate = quarterly_role_candidates(
                ctx,
                false,
                &BTreeSet::new(),
                &mut super::RoleReservations::default(),
            )
            .into_iter()
            .find(|candidate| candidate.row == row as i32)
            .expect("the current stock and funded demand offer a viable role");
            assert_eq!(candidate.turn, WEEKS_PER_QUARTER);
            assert!(candidate.formation.is_none());
            assert_eq!(
                candidate.forecasts.choose(ctx, &[row as i32], Some(group)),
                Some(SpecialistRole::TradingCompany)
            );
            crate::pipeline::begin_turn(ctx).unwrap();
            assert_specialty(branch, row, group, KIND_TRADING_COMPANY);
        }
        assert!(
            sim.save() == restored.save(),
            "reload changed the quarter opening"
        );
        assert_specialty(&reload(&restored), row, group, KIND_TRADING_COMPANY);
    }
}

fn competing_candidates(ctx: &mut SimContext, origin: i32) -> Vec<super::survey::Candidate> {
    use super::survey::Candidate;

    let mut items = Vec::new();
    for kind in [
        KIND_CARRIER,
        KIND_CARRIER,
        KIND_CARRIER,
        KIND_PRIVATE_ENTERPRISE,
    ] {
        let group = ctx
            .world
            .get_mut::<GroupTable>()
            .add(kind, origin, -1, 10_000, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(origin, OWNER_NPC, 0, MODE_AUTOMATED, 10_000);
        agents.group[row] = group;
        items.push(if kind == KIND_CARRIER {
            Candidate::Company(group, vec![row as i32])
        } else {
            Candidate::Entrant(row as i32)
        });
    }
    items
}

#[test]
fn competing_surveys_reserve_one_load_in_serial_order() {
    use super::survey;
    use super::{
        facility_market_holder, CarriageIntake, CarriageLoad, Opportunities, RoleReservations,
    };

    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    db.config.merchant_upkeep.fill(0);
    db.config.labor_weekly_wage = 1;
    db.config.licensed_merchant_permille = 0;
    let good = db.try_get_good("grain", QualityGrade::Low).unwrap().0;
    let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    set_detail(ctx, SimDetail::Detailed);
    let nodes = ctx.services.get::<NodeTable>();
    let origin = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
    let destination = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    // No purchases or sales can invalidate a survey. Only the freight is contested.
    ctx.world.get_mut::<MarketStore>().price.fill(0);
    let items = competing_candidates(ctx, origin);
    let shipper = Account::Group(ctx.world.get_mut::<GroupTable>().add(
        KIND_PRIVATE_ENTERPRISE,
        origin,
        -1,
        10_000,
        false,
    ));
    let load = CarriageLoad {
        shipper,
        source_holder: facility_market_holder(origin),
        origin,
        destination,
        intake: CarriageIntake::MarketShelf,
        good,
        units: 1,
        unit_value: 10_000,
        latest_deadline: ctx.turn() + WEEKS_PER_QUARTER,
    };
    let key = (shipper, 0);
    for workers in [1, 2, 4] {
        sim.set_workers(workers);
        let ctx = sim.context();
        let mut market =
            Opportunities::new(ctx, [(key, (load, 10_000))], RoleReservations::default());
        let mut reference = market.fork();
        let expected = survey::serial(&mut reference, &items);
        assert_eq!(expected.len(), 1);
        assert_eq!(reference.reservations.used_loads, BTreeSet::from([key]));

        ctx.world.probe().open();
        // Even one worker must survey the full batch before applying the first pick.
        let actual = survey::candidates(&mut market, &items, 1);
        survey::check(&actual, &expected);
        assert_eq!(market.reservations, reference.reservations);
        #[cfg(feature = "probe")]
        assert!(
            ctx.world
                .probe()
                .counters()
                .into_iter()
                .any(|(name, n)| { name == "opening_candidates.resurveyed" && n > 0 }),
            "no stale survey with {workers} workers"
        );
    }
}

/// No map gives one pair two routes, so one of other places is laid beside the village road, as
/// long and as dear a unit, but with a fee and more weeks of its own.
#[test]
fn a_forecast_prices_the_route_it_asked_the_licence_of() {
    let mut sim = SimulationBuilder::from_data(&FileDataSource::new(flat_free_data_dir()), 42)
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    set_detail(ctx, SimDetail::Detailed);
    let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
    config.merchant_upkeep.fill(0);
    config.labor_weekly_wage = 1;
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(0);
    tolls.specialty_surcharge.fill(0);
    let (row, group) = trade_fixture(ctx);
    let origin = ctx.world.get::<AgentTable>().home[row];
    let nodes = ctx.services.get::<NodeTable>();
    let destination = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    let routes = ctx.services.get_mut::<RouteTable>();
    let road = find_route(routes, origin, destination) as usize;
    let apart = |r: &usize| ![routes.from[*r], routes.to[*r]].contains(&origin);
    let beside = (road + 1..routes.count()).find(apart).unwrap();
    (routes.from[beside], routes.to[beside]) = (origin, destination);
    routes.terrain[beside] = routes.terrain[road];
    routes.cost_per_unit[beside] = routes.cost_per_unit[road];
    routes.travel_turns[beside] = routes.travel_turns[road];
    routes.base_fee[beside] = routes.base_fee[road] + 20;
    routes.rebuild_out_lists(routes.out_start.len());
    let buyer = TradeBuyer {
        row: row as i32,
        company: Some(group),
        cash: 1_000,
        rate: 0,
        position: None,
    };
    let working = |ctx: &SimContext, route: usize| {
        let mut market = Opportunities::new(ctx, [], RoleReservations::default());
        let mut best = None;
        market.compare_route(route, buyer, &mut best);
        let trade = best.expect("a trade").1;
        (trade.units, trade.working)
    };
    let (by_road, by_other) = (working(ctx, road), working(ctx, beside));
    assert_eq!(by_road.0, by_other.0);
    assert!(by_other.1 > by_road.1, "{by_road:?} {by_other:?}");
    let routes = ctx.services.get_mut::<RouteTable>();
    routes.travel_turns[beside] = WEEKS_PER_QUARTER;
    let mut market = Opportunities::new(ctx, [], RoleReservations::default());
    let mut best = None;
    market.compare_route(beside, buyer, &mut best);
    assert!(best.is_none(), "no quarter is long enough for that route");
}

/// The forecast asks for the trade licence where the job does: at a border road, not on a trail.
#[test]
fn a_forecast_crosses_a_border_by_trail_without_a_licence() {
    let mut sim = SimulationBuilder::from_data(&FileDataSource::new(flat_free_data_dir()), 42)
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
    config.international_merchant_permille = 0;
    set_detail(ctx, SimDetail::Detailed);
    // The free map has one nation on each continent: a sea route's far nation moves over here.
    let routes = ctx.services.get::<RouteTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let nation = |node: i32| nodes.ancestor_at(node, WorldLevel::Nation);
    let route = (0..routes.count())
        .find(|&r| {
            let (from, to) = (routes.from[r], routes.to[r]);
            nodes.continent[from as usize] != nodes.continent[to as usize]
                && nation(from) >= 0
                && nation(to) >= 0
        })
        .expect("a sea route between nations");
    let (home, destination) = (routes.from[route], routes.to[route]);
    let (here, moved) = (nodes.continent[home as usize], nation(destination));
    let continent = nodes.parent[nation(home) as usize];
    let nodes = ctx.services.get_mut::<NodeTable>();
    nodes.parent[moved as usize] = continent;
    nodes.continent[destination as usize] = here;
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 1_000);
    agents.trait_id[row] = trait_of(AGGRESSIVE, EXPEDITION);
    let buyer = TradeBuyer {
        row: row as i32,
        company: None,
        cash: 1_000,
        rate: 0,
        position: None,
    };
    let answers = [RouteTerrain::Road, RouteTerrain::Trail].map(|terrain| {
        ctx.services.get_mut::<RouteTable>().terrain[route] = terrain as u8;
        retail_route(ctx, buyer, route)
    });
    assert_eq!(answers, [false, true]);
    // A trail beside the road leaves the road its border post.
    let routes = ctx.services.get_mut::<RouteTable>();
    routes.terrain[route] = RouteTerrain::Road as u8;
    let trail = usize::from(route == 0);
    routes.from[trail] = home;
    routes.to[trail] = destination;
    routes.terrain[trail] = RouteTerrain::Trail as u8;
    routes.rebuild_out_lists(routes.out_start.len());
    let answers = [route, trail].map(|way| retail_route(ctx, buyer, way));
    assert_eq!(answers, [false, true]);
}
