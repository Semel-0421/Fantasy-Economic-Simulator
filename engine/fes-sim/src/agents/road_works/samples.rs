//! A small random map whose tiles hold the roads, with the whole engine on it.
use crate::world::land_samples::random_map;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, TileTerrain};

/// Every settlement has every terrain tag, so that only the tiles decide what fits.
pub(crate) fn tile_sim(seed: u64) -> Simulation {
    let db = GameDatabase::load(&FileDataSource::new(flat_free_data_dir())).unwrap();
    let mut map = random_map(seed);
    let known = |terrain: &TileTerrain| db.tag_bit(terrain.name()).is_some();
    let tags = TileTerrain::ALL.into_iter().filter(known);
    let tags: Vec<String> = tags.map(|terrain| terrain.name().to_string()).collect();
    for node in &mut map.nodes {
        node.tags.clone_from(&tags);
    }
    let builder = SimulationBuilder::new(db, map, seed);
    builder.with_default_modules().unwrap().build().unwrap()
}
