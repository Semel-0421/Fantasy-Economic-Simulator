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

/// A bank section of version 3 or older held the last dividend as coins per share or as a total
/// in the same column: it is refused, not converted (pre-release rule, as for statistics).
#[test]
fn a_private_banks_section_before_the_dividend_total_is_refused() {
    let (db, map) = definitions();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (header, sections) = read_save(&sim.save()).unwrap();
    let at = sections
        .iter()
        .position(|s| s.key == "agents.private_banks")
        .expect("the section");
    assert_eq!(sections[at].version, 4, "the dividend is saved as a total");
    for version in [2, 3] {
        let mut old = sections.clone();
        old[at].version = version;
        match Simulation::load(db.clone(), map.clone(), &write_save(&header, &old)) {
            Err(SimError::Invalid(message)) => {
                assert!(
                    message.contains(&format!("agents.private_banks section version {version}")),
                    "{message}"
                );
            }
            Err(other) => panic!("refused for another reason: {other:?}"),
            Ok(_) => panic!("a version-{version} bank section loaded with the new layout"),
        }
    }
}

#[test]
fn a_statistics_section_from_before_the_outside_equity_line_is_refused() {
    let (db, map) = definitions();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let section = sections
        .iter_mut()
        .find(|s| s.key == fes_save::STATISTICS_SECTION_KEY)
        .expect("the section");
    assert_eq!(section.version, 23, "filings hold the outside equity line");
    section.version = 22;
    let old = write_save(&header, &sections);
    match Simulation::load(db, map, &old) {
        Err(SimError::Invalid(message)) => {
            assert!(message.contains("section version 22"), "{message}");
        }
        Err(other) => panic!("refused for another reason: {other:?}"),
        Ok(_) => panic!("an older statistics section loaded with the new layout"),
    }
}
