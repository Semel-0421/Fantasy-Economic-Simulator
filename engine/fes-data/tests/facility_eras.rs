use fes_data::database::GameDatabase;
use fes_data::{DataError, InMemoryDataSource};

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
build,in,steel,Mid,2\n\
build,out,machine,Mid,1\n";

const SPECIALTIES: &str = "tag,good,kind\nplains,wheat,affinity\nhills,flour,affinity\n";

fn source(facilities: &str, specialties: Option<&str>) -> InMemoryDataSource {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GOODS);
    source.add("recipes.csv", RECIPES);
    source.add("facilities.csv", facilities);
    source.add("market_profiles.csv", "level,category,grades,tag\n");
    if let Some(text) = specialties {
        source.add("specialties.csv", text);
    }
    source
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

#[test]
fn facility_recipe_follows_era() {
    let facilities = format!("{ERA_HEADER}mill,Secondary,mill1,,mill3,\n");
    for (era, expected) in [(1, "mill1"), (2, "mill1"), (3, "mill3"), (4, "mill3")] {
        let db = load(&facilities, None, era).unwrap();
        assert_eq!(db.era(), era);
        assert_eq!(db.facilities.len(), 1, "era {era}");
        let def = &db.facilities[0];
        assert_eq!(db.recipes[def.recipe].key, expected, "era {era}");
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
