//! `buildings.csv` and the keys of the building race (building race design 8.9).
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::{
    CsvTable, DataError, EraSpan, FileDataSource, InMemoryDataSource, OverlaySource,
    SimulationConfig,
};

const HEADER: &str = "key,price,weeks,levels,weight,bill\n";
const OWN_KEYS: [&str; 5] = ["temple.", "wall.", "checkpoint.", "building.", "site."];

fn load(text: &str) -> Result<GameDatabase, DataError> {
    let mut top = InMemoryDataSource::new();
    top.add("buildings.csv", text);
    let source = OverlaySource::new(top, FileDataSource::new(free_data_dir()));
    GameDatabase::load(&source)
}

fn shipped_rows() -> Vec<String> {
    let text = std::fs::read_to_string(free_data_dir().join("buildings.csv")).unwrap();
    let rows = text.lines().filter(|line| !line.starts_with('#')).skip(1);
    rows.map(str::to_string).collect()
}

/// The shipped file with another row for `key`.
fn with_row(key: &str, row: &str) -> String {
    let rows = shipped_rows().into_iter();
    let own = format!("{key},");
    let rows = rows.map(|r| if r.starts_with(&own) { row.into() } else { r });
    HEADER.to_string() + &rows.collect::<Vec<String>>().join("\n")
}

fn refusal(text: &str) -> String {
    match load(text) {
        Err(DataError::Format(why)) => why,
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
}

#[test]
fn both_sets_hold_the_table_of_the_spec() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = GameDatabase::load(&FileDataSource::new(dir)).unwrap();
        for (key, price, weeks, levels, weight) in [
            ("temple", 500_000, 16, 3, 500),
            ("wall", 800_000, 26, 2, 250),
            ("checkpoint", 60_000, 8, 1, 250),
            ("villa", 300_000, 16, 3, 1000),
            ("castle", 600_000, 26, 5, 1000),
            ("farmland", 0, 0, 0, 250),
            ("mine", 0, 0, 0, 0),
            ("harbour", 0, 0, 0, 0),
            ("road", 0, 0, 0, 250),
            ("paving", 0, 0, 0, 250),
            ("highway", 0, 0, 0, 0),
        ] {
            let def = db.buildings.get(key);
            assert_eq!(def.key, key);
            assert_eq!((def.price, def.weeks), (price, weeks), "{key}");
            assert_eq!((def.levels, def.weight_permille), (levels, weight), "{key}");
            assert!(def.is_known, "{key}");
        }
    }
}

#[test]
fn a_bill_names_goods_by_their_share() {
    let db = load(&with_row("", "")).unwrap();
    let bill = |key: &str| -> Vec<(&str, i64)> {
        let named = |&(good, share)| {
            let good = GoodId::from(good, QualityGrade::Mid);
            (db.good(good).base_key.as_str(), share)
        };
        db.buildings.get(key).bill.iter().map(named).collect()
    };
    let temple = [("cut_stone", 500), ("brick", 300), ("lumber", 200)];
    assert_eq!(bill("temple"), temple);
    assert_eq!(bill("highway"), [("cut_stone", 1000)]);
    assert_eq!(bill("mine"), [("lumber", 600), ("hand_tools", 400)]);
}

#[test]
fn bad_rows_are_refused() {
    let temple = |rest: &str| with_row("temple", &format!("temple,{rest}"));
    let good = "500000,16,3,500";
    for (text, why) in [
        (
            temple(&format!("{good},cut_stone:500|brick:300|lumber:199")),
            "temple",
        ),
        (
            temple(&format!("{good},cut_stone:500|marble:500")),
            "marble",
        ),
        (
            temple(&format!("{good},brick:300|cut_stone:500|brick:200")),
            "brick",
        ),
        (temple(&format!("{good},cut_stone:1000|brick:0")), "brick"),
        (temple(&format!("{good},cut_stone")), "cut_stone"),
        (temple("0,16,3,500,cut_stone:1000"), "price"),
        (temple(",16,3,500,cut_stone:1000"), "price"),
        (temple("500000,0,3,500,cut_stone:1000"), "weeks"),
        (temple("500000,16,-1,500,cut_stone:1000"), "levels"),
        (temple("500000,16,3,1001,cut_stone:1000"), "weight"),
        (
            with_row("mine", "mine,5,,0,0,lumber:1000"),
            "price", // the price of an old kind stands in config.csv
        ),
        (with_row("mine", "pit,,,0,0,lumber:1000"), "pit"),
        (with_row("mine", "road,,,0,0,lumber:1000"), "road"),
        (with_row("mine", ""), "mine"),
    ] {
        let said = refusal(&text);
        assert!(
            said.contains("buildings.csv") && said.contains(why),
            "{said}"
        );
    }
}

/// K-j: such a kind stays in the table, and nobody can build it yet.
#[test]
fn a_bill_with_a_good_of_a_later_era_makes_an_unknown_kind() {
    let text = with_row("wall", "wall,1,1,2,250,cut_stone:500|mill_gear:500");
    let db = load(&text).unwrap();
    assert!(!db.buildings.get("wall").is_known);
    assert!(db.buildings.get("temple").is_known);
}

#[test]
fn goods_of_todays_works_are_known_in_every_era() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        for era in 1..=4 {
            let span = EraSpan {
                start: era,
                last: era,
            };
            let source = FileDataSource::new(dir.clone());
            let db = GameDatabase::load_eras(&source, span).unwrap();
            for key in ["road", "paving", "highway", "harbour", "farmland", "mine"] {
                assert!(db.buildings.get(key).is_known, "{key} in era {era}");
            }
        }
    }
}

fn config(rows: &str) -> Result<SimulationConfig, DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

#[test]
fn the_keys_keep_their_bounds() {
    for (key, least, most) in [
        ("temple.calm_permille", 0, Some(1000)),
        ("temple.chest_weeks", 1, None),
        ("wall.keep_permille", 0, Some(1000)),
        ("building.royal_scale", 1, None),
        ("site.material_permille", 0, Some(1000)),
        ("site.price_cap_permille", 1000, None),
        ("site.idle_weeks", 1, None),
        ("building.upkeep_permille", 0, Some(1000)),
    ] {
        let mut wrong = vec![least - 1];
        wrong.extend(most.map(|most| most + 1));
        for value in wrong {
            let said = config(&format!("{key},{value}\n")).expect_err(key);
            assert!(said.to_string().contains(key), "{said}");
        }
        for value in [Some(least), most].into_iter().flatten() {
            assert!(config(&format!("{key},{value}\n")).is_ok(), "{key} {value}");
        }
    }
}

#[test]
fn both_files_state_every_key_of_the_buildings() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let text = std::fs::read_to_string(dir.join("config.csv")).unwrap();
        let table = CsvTable::parse("config.csv", &text).unwrap();
        let config = SimulationConfig::load(Some(&table)).unwrap();
        let own = |key: &&String| OWN_KEYS.iter().any(|prefix| key.starts_with(prefix));
        let keys: Vec<_> = config.effective_values().keys().filter(own).collect();
        assert_eq!(keys.len(), 14, "{keys:?}");
        for key in keys {
            assert!(text.contains(&format!("\n{key},")), "{dir:?} lacks {key}");
        }
    }
}
