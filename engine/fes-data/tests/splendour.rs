//! The keys of splendour and the goods that last (splendour design 8.1 and 8.8).
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::QualityGrade;
use fes_data::config::SplendourRules;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use fes_data::{CsvTable, FileDataSource, SimulationConfig};

fn config(rows: &str) -> Result<SimulationConfig, fes_data::DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

#[test]
fn the_keys_keep_their_bounds() {
    for (key, least, most) in [
        ("used_weeks", 1, None),
        ("lasting_weeks", 1, None),
        ("treasure_permille", 0, Some(1000)),
        ("named_permille", 1000, None),
        ("race_permille", 0, Some(1000)),
        ("owner_keep_weeks", 1, None),
        ("owner_permille", 0, Some(1000)),
        ("voice_permille", 0, Some(1000)),
    ] {
        let load = |value: i64| config(&format!("splendour.{key},{value}\n"));
        for value in [Some(least - 1), most.map(|most| most + 1)] {
            let Some(value) = value else { continue };
            let said = load(value).expect_err(key).to_string();
            assert!(said.contains(key), "{said}");
        }
        for value in [Some(least), most].into_iter().flatten() {
            assert!(load(value).is_ok(), "{key} {value}");
        }
    }
}

#[test]
fn both_files_state_every_key_at_its_first_value() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let text = std::fs::read_to_string(dir.join("config.csv")).unwrap();
        let table = CsvTable::parse("config.csv", &text).unwrap();
        let config = SimulationConfig::load(Some(&table)).unwrap();
        assert_eq!(config.splendour, SplendourRules::default());
        let keys = text.lines().filter(|line| line.starts_with("splendour."));
        assert_eq!(keys.count(), 8, "{dir:?}");
    }
}

#[test]
fn a_good_reads_the_tag_of_what_lasts() {
    let db = GameDatabase::load(&FileDataSource::new(free_data_dir())).unwrap();
    let has = |key| {
        let good = db.try_get_good(key, QualityGrade::High).unwrap();
        db.good(good).tags.has(GoodTags::LASTING)
    };
    assert!(has("furniture") && !has("ale"));
}
