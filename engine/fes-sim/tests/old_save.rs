//! Legacy format and mismatched definitions are rejected at their respective boundaries.
use fes_core::testing::free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, write_save, SaveError};
use fes_sim::{SimError, Simulation, SimulationBuilder};

const OLD_SAVE: &[u8] = include_bytes!("data/old_start.save");

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(free_data_dir());
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

#[test]
fn old_save_is_refused() {
    let (db, map) = definitions();
    assert!(matches!(
        Simulation::load(db, map, OLD_SAVE),
        Err(SimError::Save(SaveError::UnsupportedFormat(1)))
    ));
}

#[test]
fn current_save_with_a_different_data_hash_is_refused() {
    let (db, map) = definitions();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (mut header, sections) = read_save(&sim.save()).unwrap();
    header.data_hash ^= 1;
    let save = write_save(&header, &sections);
    assert!(matches!(
        Simulation::load(db, map, &save),
        Err(SimError::Invalid(text))
            if text.contains("Save data hash") && text.contains("differs from the definitions")
    ));
}

#[test]
fn unassignable_legacy_cash_or_stock_cannot_resume_play() {
    use fes_sim::agents::PurseState;
    use fes_sim::economy::MarketStore;
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    for (reason, cash) in [("pooled cash", true), ("anonymous market stock", false)] {
        sim.context_mut().world.get_mut::<PurseState>().float[0] = i64::from(cash);
        sim.context_mut().world.get_mut::<MarketStore>().stock[0] = i32::from(!cash);
        let original = sim.save();
        let copy = original.clone();
        assert!(matches!(Simulation::load(db.clone(),map.clone(),&original),
            Err(SimError::Invalid(message)) if message.contains(reason)));
        assert_eq!(original, copy);
    }
}
