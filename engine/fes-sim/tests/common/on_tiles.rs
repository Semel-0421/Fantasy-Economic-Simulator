//! Worlds of the sets whose tiles hold the roads.
use fes_data::database::GameDatabase;
use fes_data::{DataSource, FileDataSource, InMemoryDataSource, MapDef, OverlaySource};
use fes_sim::{Simulation, SimulationBuilder};
use std::path::PathBuf;

/// A set on tiles with a flat start, which builds fast.
pub fn load(dir: PathBuf) -> (GameDatabase, MapDef) {
    read(dir, InMemoryDataSource::new())
}

/// `load` with one of its files changed.
pub fn load_changed(
    dir: PathBuf,
    file: &str,
    change: impl Fn(String) -> String,
) -> (GameDatabase, MapDef) {
    let text = FileDataSource::new(dir.clone()).read_text(file).unwrap();
    let mut top = InMemoryDataSource::new();
    top.add(file, &change(text));
    read(dir, top)
}

fn read(dir: PathBuf, mut top: InMemoryDataSource) -> (GameDatabase, MapDef) {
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
    top.add("config.csv", &flat.join("\n"));
    let source = OverlaySource::new(top, files);
    let db = GameDatabase::load(&source).expect("database");
    (db, MapDef::load(&source).expect("map"))
}

pub fn build(dir: PathBuf) -> Simulation {
    start(load(dir))
}

pub fn start((db, map): (GameDatabase, MapDef)) -> Simulation {
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build")
}
