//! Seasons stage 1, Task 1: harvests, spoilage, food groups, climate and their config keys.
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{Climate, GoodId, Hemisphere, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{GoodDef, GoodTags};
use fes_data::food_groups::FoodGroupDef;
use fes_data::{
    CsvTable, DataError, DataSource, FileDataSource, InMemoryDataSource, MapDef, SimulationConfig,
};
use std::collections::BTreeMap;

const GRAIN_AND_BREAD: &str = "key,category,era,stage,class,tags,base_price,base_demand\n\
    grain,crops,1,raw,,,10,0\n\
    bread,food,1,product,necessity,consumer,20,5\n\
    jam,food,1,product,necessity,consumer,20,5\n\
    pickles,food,1,product,necessity,consumer|preserved,20,5\n\
    silk,textile,1,product,luxury,consumer|preserved,20,5\n";

fn shipped() -> [FileDataSource; 2] {
    [free_data_dir(), fullscale_data_dir()].map(FileDataSource::new)
}

fn load(source: &dyn DataSource) -> GameDatabase {
    GameDatabase::load(source).expect("data loads")
}

fn base(db: &GameDatabase, key: &str) -> i32 {
    db.try_get_good(key, QualityGrade::Low)
        .unwrap_or_else(|| panic!("no good {key}"))
        .base_index()
}

fn good<'a>(db: &'a GameDatabase, key: &str) -> &'a GoodDef {
    db.good(GoodId::from(base(db, key), QualityGrade::Low))
}

fn keys(db: &GameDatabase, wanted: impl Fn(&GoodDef) -> bool) -> Vec<String> {
    db.goods
        .iter()
        .filter(|g| g.grade() == QualityGrade::Low && wanted(g))
        .map(|g| g.base_key.clone())
        .collect()
}

/// The shipped files with one of them edited (or removed, when the edit gives nothing).
struct Edited<'a> {
    base: &'a dyn DataSource,
    file: &'a str,
    text: Option<String>,
}

impl DataSource for Edited<'_> {
    fn exists(&self, name: &str) -> bool {
        if name == self.file {
            self.text.is_some()
        } else {
            self.base.exists(name)
        }
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        match &self.text {
            Some(text) if name == self.file => Ok(text.clone()),
            _ => self.base.read_text(name),
        }
    }
}

fn small(files: &[(&str, &str)]) -> InMemoryDataSource {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GRAIN_AND_BREAD);
    source.add("market_profiles.csv", "level,category,grades,tag\n");
    for (name, text) in files {
        source.add(name, text);
    }
    source
}

fn error_of(files: &[(&str, &str)]) -> String {
    GameDatabase::load(&small(files))
        .expect_err("load fails")
        .to_string()
}

#[test]
fn harvest_rows_are_the_specs() {
    for source in shipped() {
        let db = load(&source);
        let row = |key: &str, climate| {
            let h = db.harvest(base(&db, key), climate).expect("a harvest");
            (h.start_week, h.length_weeks)
        };
        assert_eq!(row("grain", Climate::Warm), (32, 8));
        assert_eq!(row("grain", Climate::Temperate), (36, 6));
        assert_eq!(row("grain", Climate::Cold), (38, 4));
        assert_eq!(row("produce", Climate::Warm), (14, 30));
        assert_eq!(row("produce", Climate::Temperate), (24, 16));
        assert_eq!(row("produce", Climate::Cold), (28, 10));
        let seasonal = keys(&db, |g| db.is_seasonal(g.id.base_index()));
        assert_eq!(seasonal, ["grain", "produce"]);
    }
}

#[test]
fn a_harvest_row_needs_a_raw_good_and_all_three_climates() {
    let header = "good,climate,start_week,length_weeks\n";
    let with = |rows: &str| error_of(&[("harvest.csv", &format!("{header}{rows}"))]);
    let cases = [
        (
            "bread",
            "bread,warm,1,4\nbread,temperate,1,4\nbread,cold,1,4\n",
        ),
        ("grain", "grain,warm,1,4\ngrain,temperate,1,4\n"),
        (
            "grain",
            "grain,warm,1,4\ngrain,warm,1,4\ngrain,cold,1,4\ngrain,temperate,1,4\n",
        ),
        (
            "grain",
            "grain,warm,52,4\ngrain,temperate,1,4\ngrain,cold,1,4\n",
        ),
        (
            "grain",
            "grain,warm,1,0\ngrain,temperate,1,4\ngrain,cold,1,4\n",
        ),
        (
            "grain",
            "grain,warm,1,41\ngrain,temperate,1,4\ngrain,cold,1,4\n",
        ),
        ("rye", "rye,warm,1,4\nrye,temperate,1,4\nrye,cold,1,4\n"),
    ];
    for (key, rows) in cases {
        let text = with(rows);
        assert!(text.contains("harvest.csv") && text.contains(key), "{text}");
    }
    let db = load(&small(&[]));
    assert!(db.harvests.is_empty());
    assert!(!db.is_seasonal(base(&db, "grain")));
}

#[test]
fn spoilage_is_the_specs() {
    let expected = BTreeMap::from([
        ("grain", 1),
        ("produce", 80),
        ("meat", 150),
        ("fish", 250),
        ("flour", 2),
    ]);
    for source in shipped() {
        for g in &load(&source).goods {
            let wanted = expected.get(g.base_key.as_str()).copied().unwrap_or(0);
            assert_eq!(g.traits.spoil_permille, wanted, "{}", g.base_key);
        }
    }
    let with = |rate: i32| {
        let goods = format!(
            "key,category,era,stage,class,tags,base_price,base_demand,spoil_permille\n\
             grain,crops,1,raw,,,10,0,{rate}\n"
        );
        GameDatabase::load(&small(&[("goods.csv", &goods)]))
    };
    assert!(with(-1).is_err() && with(1001).is_err());
    assert_eq!(
        good(&with(1000).unwrap(), "grain").traits.spoil_permille,
        1000
    );
}

#[test]
fn preserved_goods_are_tagged() {
    for source in shipped() {
        let db = GameDatabase::load_at_era(&source, 3).unwrap();
        let mut preserved = keys(&db, |g| g.traits.is_preserved);
        preserved.sort();
        assert_eq!(
            preserved,
            ["canned_food", "cheese", "pickles", "salt_fish", "sausage"]
        );
    }
}

#[test]
fn the_preserved_tag_changes_nothing_else() {
    let [source, _] = shipped();
    let text = source.read_text("goods.csv").unwrap();
    let row = text.lines().find(|l| l.starts_with("cheese,")).unwrap();
    let plain = Edited {
        base: &source,
        file: "goods.csv",
        text: Some(text.replace(row, &row.replace("|preserved", ""))),
    };
    let (with, without) = (load(&source), load(&plain));
    for (a, b) in with.goods.iter().zip(&without.goods) {
        let mut b = b.clone();
        if a.base_key == "cheese" {
            assert!(a.traits.is_preserved && !b.traits.is_preserved);
            b.tags = b.tags.with(GoodTags::PRESERVED);
            b.traits.is_preserved = true;
        }
        assert_eq!(*a, b);
    }
}

#[test]
fn food_groups_are_the_specs() {
    for source in shipped() {
        let groups = |era: u8| {
            let db = GameDatabase::load_at_era(&source, era).unwrap();
            let name = |g: i32| db.good(GoodId::from(g, QualityGrade::Low)).base_key.clone();
            db.food_groups
                .iter()
                .map(|g| {
                    let preserved: Vec<_> = g.preserved.iter().map(|&p| name(p)).collect();
                    format!("{}: {} | {}", g.key, name(g.fresh), preserved.join(","))
                })
                .collect::<Vec<_>>()
        };
        let rest = ["meat: meat | sausage", "fish: fish | salt_fish"];
        assert_eq!(
            groups(1),
            [&["greens: produce | pickles"], &rest[..]].concat()
        );
        assert_eq!(
            groups(3),
            [&["greens: produce | pickles,canned_food"], &rest[..]].concat()
        );
    }
}

const GROUPS: &str = "group,fresh,preserved\n";

#[test]
fn a_food_group_member_must_be_a_household_necessity() {
    for row in ["g,grain,pickles\n", "g,bread,silk\n"] {
        let text = error_of(&[("food_groups.csv", &format!("{GROUPS}{row}"))]);
        assert!(
            text.contains("food_groups.csv") && text.contains("necessity"),
            "{text}"
        );
    }
}

#[test]
fn a_good_sits_in_one_group() {
    for rows in ["a,bread,pickles\nb,jam,pickles\n", "a,pickles,pickles\n"] {
        let text = error_of(&[("food_groups.csv", &format!("{GROUPS}{rows}"))]);
        assert!(
            text.contains("food_groups.csv") && text.contains("pickles"),
            "{text}"
        );
    }
}

#[test]
fn a_preserved_member_needs_the_tag() {
    let text = error_of(&[("food_groups.csv", &format!("{GROUPS}g,bread,jam\n"))]);
    assert!(
        text.contains("food_groups.csv") && text.contains("jam"),
        "{text}"
    );
}

#[test]
fn fish_is_bought_by_households() {
    for source in shipped() {
        let db = load(&source);
        for grade in QualityGrade::ALL {
            let fish = db.good(GoodId::from(base(&db, "fish"), *grade));
            assert!(fish.tags.has(GoodTags::CONSUMER));
            assert!(!fish.traits.is_luxury && !fish.traits.is_semi);
            assert_eq!(fish.base_demand, 4);
        }
    }
}

fn group_weight(db: &GameDatabase, group: &FoodGroupDef, level: WorldLevel) -> i32 {
    let member = |b: i32| b == group.fresh || group.preserved.contains(&b);
    let rules = &db.market_profiles;
    let carried = |g: &GoodDef| rules.iter().any(|r| r.level == level && r.matches(g));
    db.goods
        .iter()
        .filter(|g| member(g.id.base_index()) && carried(g))
        .map(|g| g.base_demand)
        .sum()
}

#[test]
fn group_weights_by_market_level() {
    for source in shipped() {
        for (era, city, village) in [
            (1, [64, 60, 36], [37, 37, 25]),
            (3, [76, 60, 36], [48, 37, 25]),
        ] {
            let db = GameDatabase::load_at_era(&source, era).unwrap();
            let weights = |level| -> Vec<i32> {
                db.food_groups
                    .iter()
                    .map(|g| group_weight(&db, g, level))
                    .collect()
            };
            assert_eq!(weights(WorldLevel::City), city, "city, era {era}");
            assert_eq!(weights(WorldLevel::Village), village, "village, era {era}");
        }
    }
}

#[test]
fn every_continent_has_a_climate_and_a_hemisphere() {
    let order = [
        (Climate::Temperate, Hemisphere::North),
        (Climate::Warm, Hemisphere::North),
        (Climate::Cold, Hemisphere::North),
        (Climate::Temperate, Hemisphere::South),
        (Climate::Warm, Hemisphere::South),
    ];
    for source in shipped() {
        let map = MapDef::load(&source).unwrap();
        let mut continents: Vec<_> = map
            .nodes
            .iter()
            .filter(|n| n.level == WorldLevel::Continent)
            .collect();
        continents.sort_by(|a, b| a.key.cmp(&b.key));
        for (i, n) in continents.iter().enumerate() {
            let (climate, hemisphere) = order[i % order.len()];
            assert_eq!(
                (n.climate, n.hemisphere),
                (Some(climate), Some(hemisphere)),
                "{}",
                n.key
            );
        }
    }
}

fn map_error(rows: &str) -> String {
    let mut source = InMemoryDataSource::new();
    source.add(
        "map_nodes.csv",
        &format!("key,level,parent,climate,hemisphere\n{rows}"),
    );
    MapDef::load(&source).expect_err("load fails").to_string()
}

#[test]
fn a_continent_without_one_is_rejected() {
    for row in [
        "aa,Continent,,,north\n",
        "aa,Continent,,warm,\n",
        "aa,Continent,,mild,north\n",
    ] {
        let text = map_error(row);
        assert!(text.contains("map_nodes.csv"), "{text}");
    }
    assert!(map_error("aa,Continent,,,\n").contains("'aa'"));
}

#[test]
fn a_village_with_a_climate_is_rejected() {
    for row in ["vv,Village,aa,warm,\n", "vv,City,aa,,south\n"] {
        let text = map_error(&format!("aa,Continent,,warm,north\n{row}"));
        assert!(
            text.contains("map_nodes.csv") && text.contains("'vv'"),
            "{text}"
        );
    }
}

fn config_with(rows: &str) -> Result<SimulationConfig, DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

#[test]
fn the_lead_must_hold_the_forecast_and_the_longest_season() {
    let c = SimulationConfig::defaults();
    assert_eq!(
        (
            c.seasons_harvest_year_lead_weeks,
            c.seasons_forecast_lead_weeks
        ),
        (10, 8)
    );
    for lead in [9, 11] {
        let text = config_with(&format!("seasons.harvest_year_lead_weeks,{lead}\n"))
            .expect_err("rejected")
            .to_string();
        assert!(
            text.contains("seasons.harvest_year_lead_weeks")
                && text.contains("seasons.forecast_lead_weeks"),
            "{text}"
        );
    }
    assert!(config_with("seasons.forecast_lead_weeks,-1\n").is_err());
}

#[test]
fn the_season_keys_have_defaults_and_validate() {
    let c = SimulationConfig::defaults();
    assert_eq!(c.households_fresh_premium_permille, 1500);
    assert_eq!(
        (c.seasons_drought_permille, c.seasons_bumper_permille),
        (880, 1130)
    );
    assert_eq!(
        (c.seasons_keep_spoil_permille, c.seasons_min_offer_weeks),
        (5, 4)
    );
    for row in [
        "households.fresh_premium_permille,1000\n",
        "seasons.drought_permille,1131\n",
        "seasons.keep_spoil_permille,-1\n",
        "seasons.min_offer_weeks,0\n",
    ] {
        assert!(config_with(row).is_err(), "{row}");
    }
}

#[test]
fn the_new_files_change_the_data_hash() {
    let [source, _] = shipped();
    let whole = load(&source).content_hash();
    for file in ["harvest.csv", "food_groups.csv"] {
        let without = Edited {
            base: &source,
            file,
            text: None,
        };
        assert_ne!(load(&without).content_hash(), whole, "{file}");
    }
    let map = MapDef::load(&source).unwrap();
    let mut other = map.clone();
    other.nodes[0].climate = Some(Climate::Cold);
    assert_ne!(map.compute_hash(), other.compute_hash());
    other = map.clone();
    other.nodes[0].hemisphere = Some(Hemisphere::South);
    assert_ne!(map.compute_hash(), other.compute_hash());
}

#[test]
fn drought_and_bumper_harvest_are_gone() {
    let [free, full] = shipped().map(|s| load(&s).events);
    let has =
        |events: &[fes_data::defs::WorldEventDef], key: &str| events.iter().any(|e| e.key == key);
    for events in [&free, &full] {
        assert!(!has(events, "drought") && !has(events, "bumper_harvest"));
        assert!(has(events, "festival"));
    }
    assert!(has(&free, "mine_collapse"));
}

#[test]
fn the_old_decay_keys_are_rejected() {
    for key in ["market.decay_permille", "market.decay_cover_weeks"] {
        let [source, _] = shipped();
        let config = source.read_text("config.csv").unwrap();
        let old = Edited {
            base: &source,
            file: "config.csv",
            text: Some(format!("{config}\n{key},0\n")),
        };
        let error = GameDatabase::load(&old).unwrap_err().to_string();
        assert!(
            error.contains(key) && error.contains("spoil_permille"),
            "{error}"
        );
    }
}

#[test]
fn a_fresh_member_must_not_be_preserved() {
    let text = error_of(&[("food_groups.csv", &format!("{GROUPS}g,pickles,\n"))]);
    assert!(
        text.contains("food_groups.csv") && text.contains("pickles") && text.contains("fresh"),
        "{text}"
    );
}

#[test]
fn a_food_group_has_a_key_of_its_own() {
    for rows in [
        ",bread,pickles\n",
        "a,bread,pickles\na,jam,pickles\n",
        "a,bread,pickles\n a ,jam,\n",
    ] {
        let text = error_of(&[("food_groups.csv", &format!("{GROUPS}{rows}"))]);
        assert!(
            text.contains("food_groups.csv") && text.contains("key"),
            "{text}"
        );
    }
}

#[test]
fn a_food_group_key_is_stored_trimmed() {
    let [source, _] = shipped();
    let groups = Edited {
        base: &source,
        file: "food_groups.csv",
        text: Some(format!("{GROUPS} greens ,produce,pickles\n")),
    };
    assert_eq!(load(&groups).food_groups[0].key, "greens");
}
