//! Worlds that start in one era and hold later ones, and what their nations know.
use super::credibility::add_supply;
use super::{clear_market_cell, market_seller, sample_config};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeLine;
use fes_data::research::Tech;
use fes_data::EraSpan;
use fes_sim::agents::{
    DemandForecast, FacilityTable, GroupTable, InputStore, LodState, PurseState,
};
use fes_sim::economy::MarketStore;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};
use std::sync::Arc;

/// Era 1 with era 2 held.
pub const ERAS: (u8, u8) = (1, 2);

pub fn db(sim: &Simulation) -> Arc<GameDatabase> {
    sim.context().services.database.clone()
}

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

/// The open workshops of a type.
pub fn open_rows(sim: &Simulation, key: &str) -> Vec<usize> {
    let (db, table) = (db(sim), sim.world().get::<FacilityTable>());
    (0..table.count())
        .filter(|&f| db.facilities[table.def_index[f] as usize].key == key && table.level[f] > 0)
        .collect()
}

/// The sample world of two known eras in which nothing works but one workshop of each of `kinds`,
/// all at one place, beside empty shelves. Gives their rows, in table order as in `kinds`.
pub fn still_place(kinds: &[&str]) -> (Simulation, Vec<usize>) {
    still_in(ERAS, kinds)
}

/// `still_place` in a world that holds `span`; two eras are known.
pub fn still_in(span: (u8, u8), kinds: &[&str]) -> (Simulation, Vec<usize>) {
    let (mut sim, rows) = still_unlearned(span, kinds);
    know_all(&mut sim, 2);
    (sim, rows)
}

/// `still_in` before any node is finished.
pub fn still_unlearned(span: (u8, u8), kinds: &[&str]) -> (Simulation, Vec<usize>) {
    still(build_with(span, 42, &STILL), kinds)
}

/// What a workshop makes and pays is the same every week.
pub const STILL: [&str; 2] = [
    "production.variance_permille,0",
    "facility.output_wage_permille,0",
];

/// `still_unlearned` of a world built with `STILL`.
pub fn still(mut sim: Simulation, kinds: &[&str]) -> (Simulation, Vec<usize>) {
    let (first, db) = (open_rows(&sim, "bakery")[0], db(&sim));
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    // Rows that stand become the others, so that no table has to learn of a new one.
    let others = (0..table.count()).filter(|&f| f != first);
    let mut rows: Vec<usize> = others.take(kinds.len() - 1).chain([first]).collect();
    rows.sort_unstable();
    let node = table.node[first];
    table.level.fill(0);
    for (&f, kind) in rows.iter().zip(kinds) {
        let def = db.facilities.iter().position(|def| def.key == *kind);
        (table.node[f], table.def_index[f]) = (node, def.expect("a type") as i32);
        (table.level[f], table.cash[f]) = (1, 1_000_000);
        table.efficiency[f] = Fx::ONE_RAW;
    }
    let world = &mut sim.context_mut().world;
    *world.get_mut::<InputStore>() = InputStore::default();
    world.get_mut::<DemandForecast>().plan.fill(Fx::ONE_RAW);
    let markets = world.get_mut::<MarketStore>();
    (0..markets.cell_count()).for_each(|cell| clear_market_cell(markets, cell));
    let services = &mut sim.context_mut().services;
    services.get_mut::<LodState>().detail.fill(0);
    (sim, rows)
}

/// What was made of each base good in the last run, in any grade.
pub fn made<const N: usize>(sim: &Simulation, keys: [&str; N]) -> [i64; N] {
    let markets = sim.world().get::<MarketStore>();
    let produced = &sim.world().get::<DemandForecast>().produced;
    keys.map(|key| {
        let base = mid(sim, key).base_index();
        let cells = markets.cell_good.iter().zip(produced);
        let of_good = cells.filter(|(&good, _)| GoodId(good).base_index() == base);
        of_good.map(|(_, &units)| units).sum()
    })
}

/// What `price_by_grade` asks for a unit: more for a better grade, so that a quality aid pays.
fn price(good: GoodId) -> i64 {
    100 * (1 + good.grade() as i64)
}

/// The lines of a run at `price_by_grade`.
pub fn worth(lines: &[RecipeLine]) -> i64 {
    let each = |l: &RecipeLine| i64::from(l.quantity) * price(l.good);
    lines.iter().map(each).sum()
}

/// Every market asks the same for a grade, whatever the good.
pub fn price_by_grade(sim: &mut Simulation) {
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cells = markets.price.iter_mut().zip(&markets.cell_good);
    cells.for_each(|(asked, &good)| *asked = price(GoodId(good)) as i32);
}
