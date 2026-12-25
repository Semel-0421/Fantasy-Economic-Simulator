//! Worlds of the sets whose tiles hold the roads.
use fes_data::database::GameDatabase;
use fes_data::{DataSource, FileDataSource, InMemoryDataSource, MapDef, OverlaySource};
use fes_sim::{Simulation, SimulationBuilder};
use std::path::PathBuf;

/// A set on tiles with a flat start, which builds fast.
pub fn load(dir: PathBuf) -> (GameDatabase, MapDef) {
    let files = FileDataSource::new(dir);
    let config = files.read_text("config.csv").unwrap();
    let flat: Vec<&str> = config
        .lines()
        .map(|line| match line.split(',').next() {
            Some("world.sized_start") => "world.sized_start,0",
            Some("world.prehistory_weeks") => "world.prehistory_weeks,0",
            _ => line,
        })
        .collect();
    let mut top = InMemoryDataSource::new();
    top.add("config.csv", &flat.join("\n"));
    let source = OverlaySource::new(top, files);
    let db = GameDatabase::load(&source).expect("database");
    (db, MapDef::load(&source).expect("map"))
}

pub fn build(dir: PathBuf) -> Simulation {
    let (db, map) = load(dir);
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build")
}
