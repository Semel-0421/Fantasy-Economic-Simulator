//! The C# unit tests ported
//! (`MoneyTests.RichMerchant_PaysWages_ScaledByEmployment`,
//! `StateProjectTests.Defense_PassesWhatItBuysThroughSupply_SoStockFallsOnce`,
//! `InfrastructureTests.NationRoads_*`, `MoneyTests.Employment_FollowsRealSpending`).
use crate::common;

use common::{build_sample, build_written_roads};
use fes_core::Fx;
use fes_sim::agents::defense::DefenseSystem;
use fes_sim::agents::labor_market::levy_surplus;
use fes_sim::agents::merchants::capital_start;
use fes_sim::agents::roads::{RoadLost, RoadSystem};
use fes_sim::agents::{AgentTable, BankState, LaborState, PurseState};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::world::roads::{MAX_CONDITION, NO_OWNER};
use fes_sim::world::{NodeBanks, NodeTable, RoadState, RouteTable};
use fes_sim::{Simulation, System};

fn wage(employment_permille: i64) -> i64 {
    let mut sim = build_sample(&[]);
    let seed = sim.context().seed();
    let config = sim.context().services.database.config.clone();
    let world = &mut sim.context_mut().world;
    let (a, purse, node) = {
        let agents = world.get::<AgentTable>();
        let purses = world.get::<PurseState>();
        let a = (0..agents.count())
            .filter(|&i| common::on_own_account(world, i))
            .find(|&i| (purses.node_float[agents.node[i] as usize] as usize) < purses.nation_count)
            .expect("merchant in a nation");
        let node = agents.node[a] as usize;
        (a, purses.node_float[node] as usize, node)
    };
    let start = capital_start(&config, seed, a as i32);
    world.get_mut::<AgentTable>().cash[a] = start + 1_000_000;
    world.get_mut::<HouseholdCash>().cash[node] -= 1_000_000;
    world.get_mut::<LaborState>().employment[purse] = Fx::from_permille(employment_permille).raw();
    levy_surplus(sim.context_mut());
    start + 1_000_000 - sim.world().get::<AgentTable>().cash[a]
}

#[test]
fn rich_merchant_pays_wages_scaled_by_employment() {
    let (full, half) = (wage(1000), wage(500));
    assert!((full - 100_000).abs() <= 20, "{full}");
    assert!((half - 50_000).abs() <= 20, "{half}");
}

#[test]
fn defense_passes_what_it_buys_through_supply() {
    let mut sim = build_sample(&[]);
    let city = node(&sim, "aur_n1_r1_c1") as usize;
    let cell = sim.world().get::<MarketStore>().market_cell_start[city] as usize;
    common::set_market_offer(&mut sim, cell, 1000);
    let world = &mut sim.context_mut().world;
    world.get_mut::<BankState>().reserve.fill(1_000_000_000_000);
    let before = world.get::<MarketStore>().clone();
    let mut defense = DefenseSystem::default();
    defense.initialize(sim.context_mut()).expect("init");
    defense.execute(sim.context_mut()).expect("defense");
    let after = sim.world().get::<MarketStore>();
    let mut bought = 0;
    for c in 0..before.stock.len() {
        let units = before.owned_units(c) - after.owned_units(c);
        bought += units;
        assert_eq!(
            before.sold_owned[c] + units,
            after.sold_owned[c],
            "sales {c}"
        );
        assert_eq!(before.stock[c], after.stock[c], "pooled stock {c}");
        assert_eq!(before.supply[c], after.supply[c], "pooled supply {c}");
        assert_eq!(before.demand[c], after.demand[c], "pooled demand {c}");
    }
    assert!(bought > 0);
}

fn node(sim: &Simulation, key: &str) -> i32 {
    let nodes = sim.context().services.get::<NodeTable>();
    nodes.try_find(key).expect(key).0
}

/// C# `TravelCosts.FindRoute`.
fn route(sim: &Simulation, from: &str, to: &str) -> usize {
    let (from, to) = (node(sim, from), node(sim, to));
    let routes = sim.context().services.get::<RouteTable>();
    (0..routes.count())
        .find(|&r| routes.from[r] == from && routes.to[r] == to)
        .expect("a route")
}

fn city_nation(sim: &Simulation) -> usize {
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    services
        .get::<NodeBanks>()
        .nation_of(nodes, node(sim, "aur_n1_r1_c1")) as usize
}

#[test]
fn nation_roads_are_kept_from_the_reserve_or_decay() {
    let mut sim = build_written_roads(&[]);
    let config = sim.context().services.database.config.clone();
    let nation = city_nation(&sim);
    let roads = sim.world().get::<RoadState>();
    let own = (0..roads.condition.len())
        .filter(|&r| roads.is_paved(r) && roads.owner[r] == nation as i32)
        .count() as i64;
    assert_eq!(4, own);

    let reserve = sim.world().get::<BankState>().reserve[nation];
    RoadSystem.execute(sim.context_mut()).expect("roads");
    let after = sim.world().get::<BankState>().reserve[nation];
    assert_eq!(reserve - own * config.road_upkeep, after);

    let paved = route(&sim, "aur_n1_r1_c1", "aur_n1_r1_c2");
    sim.context_mut().world.get_mut::<BankState>().reserve[nation] = 0;
    RoadSystem.execute(sim.context_mut()).expect("roads");
    let condition = sim.world().get::<RoadState>().condition[paved];
    assert_eq!(MAX_CONDITION - config.road_decay_permille, condition);

    sim.context_mut().world.get_mut::<RoadState>().condition[paved] = config.road_decay_permille;
    RoadSystem.execute(sim.context_mut()).expect("roads");
    sim.context_mut()
        .dispatch_events()
        .expect("road loss event");
    let roads = sim.world().get::<RoadState>();
    assert_eq!(0, roads.condition[paved]);
    assert_eq!(NO_OWNER, roads.owner[paved]);
    let from = node(&sim, "aur_n1_r1_c1");
    let lost = sim
        .context()
        .events
        .turn_log()
        .iter()
        .filter_map(|e| (**e).as_any().downcast_ref::<RoadLost>().copied())
        .any(|e| e.from == from);
    assert!(lost);
}

#[test]
fn nation_roads_are_not_kept_with_the_players_deposit() {
    let mut sim = build_written_roads(&[]);
    let config = sim.context().services.database.config.clone();
    let nation = city_nation(&sim);
    let paved = route(&sim, "aur_n1_r1_c1", "aur_n1_r1_c2");
    let bank = sim.context_mut().world.get_mut::<BankState>();
    bank.reserve[nation] = 0;
    common::banks::set_deposit(bank, nation, 100_000);
    RoadSystem.execute(sim.context_mut()).expect("roads");
    let condition = sim.world().get::<RoadState>().condition[paved];
    assert_eq!(MAX_CONDITION - config.road_decay_permille, condition);
    assert_eq!(
        sim.world().get::<BankState>().player_deposit[nation],
        100_000
    );
}

/// C# `MoneyTests.Employment_FollowsRealSpending`, over the ported pipeline.
#[test]
fn employment_follows_real_spending() {
    let mut sim = build_sample(&[]);
    let quarter = 13;
    for _ in 0..quarter * 2 {
        sim.step().expect("step");
    }
    let rate = |sim: &Simulation| sim.world().get::<LaborState>().rate(0).raw();
    let steady = rate(&sim);

    sim.context_mut()
        .world
        .get_mut::<LaborState>()
        .long_run_activity[0] *= 4;
    for _ in 0..quarter {
        sim.step().expect("step");
    }
    assert!(rate(&sim) < steady, "spending far below its long-run level");

    let low = rate(&sim);
    sim.context_mut()
        .world
        .get_mut::<LaborState>()
        .long_run_activity[0] /= 16;
    for _ in 0..quarter {
        sim.step().expect("step");
    }
    assert!(rate(&sim) > low, "spending far above its long-run level");
    let max = sim.context().services.database.config.labor_max_employment;
    assert!(rate(&sim) <= max.raw());
}
