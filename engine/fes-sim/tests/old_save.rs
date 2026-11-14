//! A save recorded before the 98-good catalogue (the old free-mode data) is refused, not read.
use fes_core::testing::free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::Simulation;

const OLD_SAVE: &[u8] = include_bytes!("data/old_start.save");

#[test]
fn old_save_is_refused() {
    let source = FileDataSource::new(free_data_dir());
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    let error = Simulation::load(db, map, OLD_SAVE)
        .err()
        .expect("the old save does not load against the catalogue");
    let text = error.to_string();
    assert!(
        text.contains("Save data hash") && text.contains("differs from the definitions"),
        "unexpected message: {text}"
    );
}
