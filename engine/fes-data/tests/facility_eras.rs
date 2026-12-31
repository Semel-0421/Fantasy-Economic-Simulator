use fes_core::testing::free_data_dir;
use fes_data::database::{data_hash, GameDatabase};
use fes_data::defs::Method;
use fes_data::{DataError, EraSpan, FileDataSource, InMemoryDataSource, MapDef};
use std::collections::BTreeSet;

const GOODS: &str = "key,category,base_price,base_demand,stage,era,tags\n\
wheat,grain,10,0,raw,1,crop\n\
flour,grain,15,0,material,1,\n\
bread,food,20,4,product,1,consumer\n\
steel,metal,40,0,material,3,\n\
machine,tools,90,0,product,4,capital\n";

const RECIPES: &str = "recipe,role,good,grade,qty\n\
farm,out,wheat,Mid,10\n\
mill1,in,wheat,Mid,10\n\
mill1,out,flour,Mid,8\n\
mill3,in,wheat,Mid,10\n\
mill3,out,flour,Mid,12\n\
bake,in,flour,Mid,4\n\
bake,out,bread,Mid,6\n\
forge,in,flour,Mid,1\n\
forge,out,steel,Mid,2\n\
build,in,flour,Mid,2\n\
build,out,machine,Mid,1\n";

/// What each recipe that opens a node makes first: its trade.
const TRADES: [(&str, &str); 3] = [("mill3", "grain"), ("forge", "metal"), ("build", "tools")];

const SPECIALTIES: &str = "tag,good,kind\nplains,wheat,affinity\nhills,flour,affinity\n";

fn source(facilities: &str, specialties: Option<&str>) -> InMemoryDataSource {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GOODS);
    source.add("recipes.csv", RECIPES);
    source.add("facilities.csv", facilities);
    source.add("market_profiles.csv", "level,category,grades,tag\n");
    source.add("research.csv", &tree_of(facilities));
    if let Some(text) = specialties {
        source.add("specialties.csv", text);
    }
    source
}

/// One node for each trade and era after the first in which a facility has a recipe of its own.
fn tree_of(facilities: &str) -> String {
    let mut nodes = BTreeSet::new();
    for row in facilities.lines().skip(1) {
        for (era, recipe) in (1..).zip(row.split(',').skip(2).take(4)) {
            let trade = TRADES.iter().find(|(key, _)| *key == recipe);
            nodes.extend(trade.filter(|_| era > 1).map(|(_, trade)| (era, *trade)));
        }
    }
    let rows = nodes
        .iter()
        .map(|(era, trade)| format!("{trade},{era},100,\n"));
    std::iter::once("trade,era,points,before\n".to_string())
        .chain(rows)
        .collect()
}

fn load(facilities: &str, specialties: Option<&str>, era: u8) -> Result<GameDatabase, DataError> {
    GameDatabase::load_at_era(&source(facilities, specialties), era)
}

fn error_text(facilities: &str, specialties: Option<&str>, era: u8) -> String {
    load(facilities, specialties, era)
        .expect_err("load fails")
        .to_string()
}

const ERA_HEADER: &str = "key,tier,recipe_e1,recipe_e2,recipe_e3,recipe_e4\n";

fn load_span(facilities: &str, start: u8, last: u8) -> Result<GameDatabase, DataError> {
    GameDatabase::load_eras(&source(facilities, None), EraSpan { start, last })
}

fn recipe_of(db: &GameDatabase, def: usize, era: u8) -> &str {
    &db.recipes[db.facilities[def].method(era).recipe].key
}

fn methods_of(db: &GameDatabase, methods: &[Method]) -> Vec<(u8, String)> {
    let key = |m: &Method| (m.era, db.recipes[m.recipe].key.clone());
    methods.iter().map(key).collect()
}

fn spans() -> impl Iterator<Item = EraSpan> {
    (1..=4).flat_map(|start| (start..=4).map(move |last| EraSpan { start, last }))
}

#[test]
fn a_type_keeps_every_recipe_up_to_the_last_era() {
    let facilities = format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\n");
    let first = (1, "mill1".to_string());
    let third = (3, "mill3".to_string());
    let db = load_span(&facilities, 1, 4).unwrap();
    let mill = &db.facilities[0];
    assert_eq!(methods_of(&db, &mill.methods), [first.clone(), third]);
    assert_eq!(mill.methods_to(2), &mill.methods[..1]);
    assert_eq!(mill.methods_to(3), mill.methods);
    let db = load_span(&facilities, 1, 2).unwrap();
    assert_eq!(methods_of(&db, &db.facilities[0].methods), [first]);
}

#[test]
fn the_newest_known_method_is_picked() {
    let facilities =
        format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\nsmelter,Secondary,,,forge,\n");
    let db = load_span(&facilities, 1, 4).unwrap();
    for (era, expected) in [(1, "mill1"), (2, "mill1"), (3, "mill3"), (4, "mill3")] {
        assert_eq!(recipe_of(&db, 0, era), expected, "era {era}");
        assert_eq!(recipe_of(&db, 1, era), "forge", "era {era}");
    }
    assert!(db.facilities[1].methods_to(2).is_empty());
}

#[test]
fn a_type_that_changes_its_first_good_is_refused() {
    let facilities = format!("{ERA_HEADER}mill,Secondary,mill1,bake,,\n");
    assert!(load_span(&facilities, 1, 1).is_ok());
    let text = load_span(&facilities, 1, 2).unwrap_err().to_string();
    for part in ["facilities.csv row 1", "mill", "flour", "bread"] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn goods_and_types_of_later_eras_are_held() {
    let facilities =
        format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\nplant,Secondary,,,,build\n");
    let db = load_span(&facilities, 1, 4).unwrap();
    assert_eq!((db.era(), db.last_era()), (1, 4));
    assert!(db
        .try_get_good("machine", fes_core::QualityGrade::Mid)
        .is_some());
    assert_eq!(db.facilities[1].era, 4);
}

#[test]
fn one_era_loads_as_before() {
    let shipped = FileDataSource::new(free_data_dir());
    let first = GameDatabase::load(&shipped).unwrap();
    let same = GameDatabase::load_eras(&shipped, EraSpan::FIRST).unwrap();
    assert_eq!((first.era(), first.last_era()), (1, 1));
    assert!(first.techs().is_empty());
    assert_eq!(first.goods, same.goods);
    assert_eq!(first.facilities, same.facilities);
    assert!(first.facilities.iter().all(|def| def.methods.len() == 1));
    let third = GameDatabase::load_at_era(&shipped, 3).unwrap();
    let span = EraSpan { start: 3, last: 3 };
    let same = GameDatabase::load_eras(&shipped, span).unwrap();
    assert_eq!((third.era(), third.last_era()), (3, 3));
    assert_eq!(third.goods, same.goods);
    assert_eq!(third.content_hash(), same.content_hash());
}

/// The recipe a type is written with is that of the era in use, whatever is held beyond it.
#[cfg(feature = "parity")]
#[test]
fn the_parity_text_shows_the_recipe_in_use() {
    let shipped = FileDataSource::new(free_data_dir());
    let first = GameDatabase::load(&shipped).unwrap().to_parity_json(&[]);
    let held = GameDatabase::load_eras(&shipped, EraSpan { start: 1, last: 4 })
        .unwrap()
        .to_parity_json(&[]);
    let recipe = |json: &serde_json::Value| json["Facilities"][0]["Recipe"]["Key"].clone();
    assert_eq!(recipe(&first), "grain_farm_e1");
    assert_eq!(recipe(&held), recipe(&first));
}

#[test]
fn an_opening_supply_only_changes_games_starting_in_its_era() {
    let facilities = format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\n");
    let world = |rows: &str| {
        let mut src = source(&facilities, None);
        src.add(
            "config.csv",
            &format!("key,value\ncurrency.coin_supply,500\n{rows}"),
        );
        src
    };
    let base = world("");
    let later = world("currency.coin_supply_era_3,550\ncurrency.coin_supply_era_4,700\n");
    for span in spans() {
        let original = GameDatabase::load_eras(&base, span).unwrap();
        let db = GameDatabase::load_eras(&later, span).unwrap();
        let coins = [500, 500, 550, 700][span.start as usize - 1];
        assert_eq!(db.config.initial_coin_supply, coins);
        assert_eq!(
            db.config.effective_values()["currency.coin_supply"],
            coins.to_string()
        );
        assert_eq!(
            db.content_hash() == original.content_hash(),
            span.start <= 2
        );
    }
    for value in ["-1", "1125899906842625", "1.5"] {
        let bad = world(&format!("currency.coin_supply_era_4,{value}\n"));
        assert!(GameDatabase::load(&bad).is_err(), "{value}");
    }
}

#[test]
fn finding_a_late_start_reads_the_definitions_once() {
    use fes_data::DataSource;
    use std::cell::Cell;

    struct Source(FileDataSource, Cell<usize>);
    impl DataSource for Source {
        fn exists(&self, name: &str) -> bool {
            self.0.exists(name)
        }
        fn read_text(&self, name: &str) -> Result<String, DataError> {
            if name == "goods.csv" {
                self.1.set(self.1.get() + 1);
            }
            self.0.read_text(name)
        }
    }
    let src = Source(FileDataSource::new(free_data_dir()), Cell::new(0));
    let span = EraSpan { start: 4, last: 4 };
    let db = GameDatabase::load_eras(&src.0, span).unwrap();
    let hash = data_hash(&db, &MapDef::load(&src.0).unwrap());
    assert_eq!(EraSpan::of_hash(&src, hash), Some(span));
    assert_eq!(src.1.get(), 1);
}

#[test]
fn every_span_has_its_own_hash_and_is_found_by_it() {
    let shipped = FileDataSource::new(free_data_dir());
    let map = MapDef::load(&shipped).unwrap();
    let mut hashes = BTreeSet::new();
    for span in spans() {
        let db = GameDatabase::load_eras(&shipped, span).unwrap();
        let hash = data_hash(&db, &map);
        assert_eq!(EraSpan::of_hash(&shipped, hash), Some(span));
        hashes.insert(hash);
    }
    assert_eq!(hashes.len(), 10);
    let other = (0..).find(|hash| !hashes.contains(hash)).unwrap();
    assert_eq!(EraSpan::of_hash(&shipped, other), None);
    assert_eq!(EraSpan::of_hash(&InMemoryDataSource::new(), other), None);
}

#[test]
fn a_span_out_of_order_is_refused() {
    let facilities = format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\n");
    for (start, last) in [(3, 2), (0, 1), (1, 5)] {
        let result = load_span(&facilities, start, last);
        assert!(
            matches!(result, Err(DataError::Format(_))),
            "{start} {last}"
        );
    }
}

#[test]
fn facility_recipe_follows_era() {
    let facilities = format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\n");
    for (era, expected) in [(1, "mill1"), (2, "mill1"), (3, "mill3"), (4, "mill3")] {
        let db = load(&facilities, None, era).unwrap();
        assert_eq!(db.era(), era);
        assert_eq!(db.facilities.len(), 1, "era {era}");
        let def = &db.facilities[0];
        assert_eq!(recipe_of(&db, 0, era), expected, "era {era}");
        assert_eq!(def.era, 1);
        assert_eq!(def.terrain_mask, 0);
    }
}

#[test]
fn later_era_facility_not_loaded() {
    let facilities = format!(
        "{ERA_HEADER}farm,Primary,farm,,,\nmill,Secondary,mill1,,,\nsmelter,Secondary,,,forge,\nplant,Secondary,,,,build\n"
    );
    let db = load(&facilities, None, 2).unwrap();
    let keys: Vec<&str> = db.facilities.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["farm", "mill"]);
    let db = load(&facilities, None, 3).unwrap();
    let keys: Vec<&str> = db.facilities.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["farm", "mill", "smelter"]);
    let smelter = &db.facilities[2];
    assert_eq!((smelter.index, smelter.era), (2, 3));
    assert!(db
        .try_get_good("steel", fes_core::QualityGrade::Mid)
        .is_some());
    assert!(db
        .try_get_good("machine", fes_core::QualityGrade::Mid)
        .is_none());
    let db = load(&facilities, None, 4).unwrap();
    assert_eq!(db.facilities.len(), 4);
}

#[test]
fn recipe_with_later_good_is_error_when_used() {
    // The recipe `forge` makes era-3 steel: unused at era 1, it just does not load.
    let unused = format!("{ERA_HEADER}farm,Primary,farm,,,\n");
    let db = load(&unused, None, 1).unwrap();
    assert!(db.recipes.iter().all(|r| r.key != "forge"));
    // A facility whose era-1 recipe is that recipe is an error naming both.
    let used = format!("{ERA_HEADER}smelter,Secondary,forge,,,\n");
    let text = error_text(&used, None, 1);
    assert!(text.contains("smelter") && text.contains("forge"), "{text}");
    assert!(load(&used, None, 3).is_ok());
}

#[test]
fn unknown_terrain_tag_is_error() {
    let facilities = "key,tier,recipe_e1,terrain\nfarm,Primary,farm,plains|swamp\n";
    let text = error_text(facilities, Some(SPECIALTIES), 1);
    assert!(text.contains("swamp") && text.contains("row 1"), "{text}");
    let ok = "key,tier,recipe_e1,terrain\nfarm,Primary,farm,plains|hills\n";
    let db = load(ok, Some(SPECIALTIES), 1).unwrap();
    assert_eq!(db.tags(), ["hills", "plains"]);
    assert_eq!(db.tag_bit("hills"), Some(1));
    assert_eq!(db.tag_bit("plains"), Some(2));
    assert_eq!(db.tag_bit("swamp"), None);
    assert_eq!(db.facilities[0].terrain_mask, 3);
}

#[test]
fn exclusive_good_needs_matching_terrain() {
    let specialties = "tag,good,kind\nplains,wheat,exclusive\nhills,flour,affinity\n";
    for terrain in ["plains|hills", "hills", ""] {
        let facilities = format!("key,tier,recipe_e1,terrain\nfarm,Primary,farm,{terrain}\n");
        let text = error_text(&facilities, Some(specialties), 1);
        assert!(
            text.contains("wheat") && text.contains("plains") && text.contains("farm"),
            "{terrain}: {text}"
        );
    }
    let facilities = "key,tier,recipe_e1,terrain\nfarm,Primary,farm,plains\n";
    let db = load(facilities, Some(specialties), 1).unwrap();
    assert_eq!(db.exclusive_tag_mask(), db.tag_bit("plains").unwrap());
}

/// Plan 4m Task 5 (spec A1): the works that makes an exclusive good without a vein.
#[test]
fn works_may_make_an_exclusive_good_off_its_tag() {
    let specialties = "tag,good,kind\nplains,wheat,exclusive\nhills,flour,affinity\n";
    for tier in ["Secondary", "Tertiary"] {
        let facilities = format!("key,tier,recipe_e1,terrain\nworks,{tier},farm,\n");
        assert!(load(&facilities, Some(specialties), 1).is_ok(), "{tier}");
    }
}
