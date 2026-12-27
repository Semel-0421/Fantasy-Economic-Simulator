//! Food groups over whole turns: home produce, the save, the start.
use crate::common;
use common::seasons::{build, database, seed_data};
use fes_core::WorldLevel;
use fes_sim::agents::FacilityTable;
use fes_sim::economy::pricing::fresh::FreshGroups;
use fes_sim::economy::{HouseholdCash, HouseholdState, MarketStore};
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

/// The village cells that trade a grade of `key`, with their markets.
fn village_cells(sim: &Simulation, key: &str) -> Vec<(usize, usize)> {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    (0..nodes.count())
        .filter(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .flat_map(|n| {
            let first = markets.market_cell_start[n] as usize;
            (first..first + markets.market_cell_count[n] as usize).map(move |c| (n, c))
        })
        .filter(|&(_, c)| {
            ctx.services.database.goods[markets.cell_good[c] as usize].base_key == key
        })
        .collect()
}

#[test]
fn home_produce_is_eaten_once_at_any_price() {
    let mut eaten = [2, 5].map(|times| {
        let mut sim = build(seed_data()).expect("start");
        sim.step().unwrap();
        let produce = village_cells(&sim, "produce");
        assert!(!produce.is_empty());
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        for &(_, c) in &produce {
            markets.price[c] = markets.good_base_price[markets.cell_good[c] as usize] * times;
        }
        sim.step().unwrap();
        let world = sim.world();
        let state = world.get::<HouseholdState>();
        let groups = world.get::<FreshGroups>();
        for &(n, c) in &produce {
            let left = world.get::<HouseholdCash>().home_grown[c];
            assert_eq!(left, 0, "the rest is on the shelf or lost");
            assert!(
                state.necessity_met[n] <= state.necessity_wanted[n],
                "village {n}"
            );
        }
        let home = |&(_, c): &(usize, usize)| groups.portion(c).unwrap().home;
        produce.iter().map(home).sum::<i64>()
    });
    assert!(eaten[0] > 0);
    eaten.sort_unstable();
    assert_eq!(eaten[0], eaten[1], "no price keeps it off the table");
}

/// The `testing` feature holds every reader of the wish (the survey, the merchants' threads, the
/// bid pass) against its serial twin in each of these turns.
#[test]
fn the_groups_survive_save_and_load() {
    let mut sim = build(seed_data()).expect("start");
    for _ in 0..12 {
        sim.step().unwrap();
    }
    let (db, map) = seed_data();
    let mut loaded = Simulation::load(db, map, &sim.save()).unwrap();
    let groups = |sim: &Simulation| sim.world().get::<FreshGroups>().clone();
    assert_ne!(groups(&sim), FreshGroups::default());
    assert_eq!(groups(&loaded), groups(&sim));
    for _ in 0..4 {
        sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(sim.world_hash(), loaded.world_hash());
    }
}

/// After the prehistory every continent with a fishery lands fish.
#[test]
fn the_normal_start_has_working_fisheries() {
    let mut sim = build(database("free")).expect("start");
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let fishery = db
        .facilities
        .iter()
        .position(|d| d.key == "fishery")
        .unwrap() as i32;
    let continent = |sim: &Simulation, node: i32| {
        sim.context().services.get::<NodeTable>().continent[node as usize]
    };
    let table = sim.world().get::<FacilityTable>();
    let mut idle: std::collections::BTreeSet<i32> = (0..table.count())
        .filter(|&f| table.def_index[f] == fishery && table.level[f] > 0)
        .map(|f| continent(&sim, table.node[f]))
        .collect();
    assert!(!idle.is_empty());
    for _ in 0..4 {
        sim.step().unwrap();
        let made: Vec<_> = sim
            .world()
            .production_evidence()
            .current
            .totals
            .keys()
            .copied()
            .collect();
        for (node, facility, good, _) in made.into_iter().filter(|key| key.2 >= 0) {
            let key = &db.goods[good as usize].base_key;
            if facility == fishery && key == "fish" {
                idle.remove(&continent(&sim, node));
            }
        }
    }
    assert!(idle.is_empty(), "continents without fish: {idle:?}");
}
