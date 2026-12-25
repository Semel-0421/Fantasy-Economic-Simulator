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

/// `agents.bonds` version 1 has no overdue principal (package C1b): refused, not filled with 0.
#[test]
fn a_bond_section_before_overdue_principal_is_refused() {
    let (db, map) = definitions();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let section = sections
        .iter_mut()
        .find(|s| s.key == "agents.bonds")
        .expect("the section");
    assert_eq!(section.version, 2, "bond rows carry overdue principal");
    section.version = 1;
    match Simulation::load(db, map, &write_save(&header, &sections)) {
        Err(SimError::Invalid(message)) => {
            assert!(
                message.contains("agents.bonds section version 1"),
                "{message}"
            );
        }
        Err(other) => panic!("refused for another reason: {other:?}"),
        Ok(_) => panic!("a version-1 bond section loaded with the new layout"),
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
    assert_eq!(section.version, 27, "the statistics series");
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

/// The shipped data with the run fixture's config rows appended (a repeated key takes the last).
struct RunConfig(FileDataSource);

impl fes_data::DataSource for RunConfig {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, fes_data::DataError> {
        let text = self.0.read_text(name)?;
        if name != fes_data::database::CONFIG_FILE {
            return Ok(text);
        }
        Ok(format!(
            "{}\nworld.sized_start,0\nworld.prehistory_weeks,0\n",
            text.trim_end()
        ))
    }
}

/// A real save from before the aid habits (outer format 2, `agents.groups` and
/// `agents.development` at version 1): those two sections, read on their own, give every group
/// customary and no aid policy or count (aid redesign, Review Focus 5). The whole save is refused
/// since the stock market package (`agents.asset_markets` below version 4, no converter).
#[test]
fn a_save_from_before_aid_habits_reads_its_old_sections_and_is_refused_whole() {
    use fes_core::io::DotNetReader;
    use fes_core::testing::fixtures_dir;
    use fes_sim::agents::groups::HABIT_CUSTOMARY;
    use fes_sim::agents::{DevelopmentState, GroupTable};
    use fes_sim::Component;
    let path = fixtures_dir().join("runs/Default_Seed1_ThirtyYears/start.save");
    let bytes = std::fs::read(path).expect("start.save");
    let (mut header, sections) = read_save(&bytes).unwrap();
    let section = |key: &str| {
        let section = sections.iter().find(|s| s.key == key).expect("section");
        assert_eq!(section.version, 1, "{key} is from before the aid habits");
        section
    };
    let old = section("agents.groups");
    let mut groups = GroupTable::default();
    groups
        .read(&mut DotNetReader::new(&old.bytes), old.version)
        .expect("version 1 groups read");
    assert!(groups.count() > 0);
    assert!(groups.aid_habit.iter().all(|&h| h == HABIT_CUSTOMARY));
    let old = section("agents.development");
    let mut development = DevelopmentState::new(0, 0, 0, 0, 0);
    development
        .read(&mut DotNetReader::new(&old.bytes), old.version)
        .expect("version 1 development reads");
    assert!(development.aid_policies.is_empty());
    assert!(development.aid_runs.is_empty());
    assert!(development.aid_aided.is_empty());
    assert!(development.aid_lined.is_empty());
    let source = RunConfig(FileDataSource::new(free_data_dir()));
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    // The definitions changed since the save was recorded: it takes their hash, so the section
    // versions are what refuses it.
    let current = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    header.data_hash = read_save(&current.save()).unwrap().0.data_hash;
    match Simulation::load(db, map, &write_save(&header, &sections)) {
        Err(SimError::Invalid(message)) => assert!(
            message.contains("unsupported agents.asset_markets section version"),
            "{message}"
        ),
        Err(other) => panic!("refused for another reason: {other:?}"),
        Ok(_) => panic!("a save from before the stock market loaded"),
    }
}

/// `agents.contracts` before version 14 has no partnership or exit books, and 14 none of the shares
/// owed to partners: refused, not converted.
#[test]
fn a_contracts_section_before_the_books_is_refused() {
    let (db, map) = definitions();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (header, sections) = read_save(&sim.save()).unwrap();
    let at = sections
        .iter()
        .position(|s| s.key == "agents.contracts")
        .expect("the section");
    assert_eq!(sections[at].version, 15);
    for version in 11..=14 {
        let mut old = sections.clone();
        old[at].version = version;
        match Simulation::load(db.clone(), map.clone(), &write_save(&header, &old)) {
            Err(SimError::Invalid(message)) => assert!(
                message.contains(&format!("agents.contracts section version {version}")),
                "{message}"
            ),
            Err(other) => panic!("refused for another reason: {other:?}"),
            Ok(_) => panic!("a version-{version} contracts section loaded with the new layout"),
        }
    }
}
