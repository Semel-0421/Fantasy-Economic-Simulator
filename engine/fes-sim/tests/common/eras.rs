//! Worlds that start in one era and hold later ones, and what their nations know.
use super::credibility::add_supply;
use super::{market_seller, sample_config};
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::research::Tech;
use fes_data::EraSpan;
use fes_sim::agents::{GroupTable, PurseState};
use fes_sim::economy::MarketStore;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};

/// The sample world that starts in era `start` and holds the eras up to `last`.
pub fn build_in(span: (u8, u8), seed: u64) -> Simulation {
    build_with(span, seed, &[])
}

/// `build_in` with these `key,value` rows of `config.csv` replaced.
pub fn build_with((start, last): (u8, u8), seed: u64, lines: &[&str]) -> Simulation {
    SimulationBuilder::from_data_in(&sample_config(lines), EraSpan { start, last }, seed)
        .expect("builder")
        .build()
        .expect("build")
}

/// Finishes every node of `era` and of the eras before it in `nation`.
pub fn know(sim: &mut Simulation, nation: i32, era: u8) {
    finish(sim, nation, |_, tech| tech.era <= era);
}

/// Finishes every node up to `era` in every nation.
pub fn know_all(sim: &mut Simulation, era: u8) {
    let nations = sim.world().get::<PurseState>().nation_nodes.len();
    for nation in 0..nations {
        know(sim, nation as i32, era);
    }
}

/// Finishes the node of `trade` in `era` in `nation`, whatever comes before it.
pub fn know_one(sim: &mut Simulation, nation: i32, trade: &str, era: u8) {
    finish(sim, nation, |db, tech| {
        tech.era == era && Some(tech.trade) == db.category(trade)
    });
}

fn finish(sim: &mut Simulation, nation: i32, wanted: impl Fn(&GameDatabase, &Tech) -> bool) {
    let db = sim.context().services.database.clone();
    let techs = db.techs().iter().enumerate();
    let ids: Vec<_> = techs.filter(|(_, tech)| wanted(&db, tech)).collect();
    assert!(!ids.is_empty(), "a node to finish");
    for (id, _) in ids {
        fes_sim::testing::eras::finish(&mut sim.context_mut().world, nation, id as u8);
    }
}

/// The mid grade of a base good.
pub fn mid(sim: &Simulation, key: &str) -> GoodId {
    let db = &sim.context().services.database;
    db.try_get_good(key, QualityGrade::Mid).expect("a good")
}

/// Puts `units` of a graded good on the shelf of the market at `node`.
pub fn shelve(sim: &mut Simulation, node: usize, good: GoodId, units: i32) {
    let owner = market_seller(sim, node);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node, good.0).expect("a cell");
    assert!(markets.consign_owned(cell, owner, units));
}

/// Gives a group new coins.
pub fn fund(sim: &mut Simulation, group: usize, coins: i64) {
    let node = sim.world().get::<GroupTable>().node[group] as usize;
    let continent = sim.context().services.get::<NodeTable>().continent[node] as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<GroupTable>().cash[group] += coins;
    add_supply(world, continent, coins);
}
