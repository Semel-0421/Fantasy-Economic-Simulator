use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::{GoodDef, GoodStage, GoodTags};
use fes_data::{DataError, InMemoryDataSource};

fn load_at_era(goods: &str, era: u8) -> Result<GameDatabase, DataError> {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", goods);
    source.add("market_profiles.csv", "level,category,grades\n");
    GameDatabase::load_at_era(&source, era)
}

fn load(goods: &str) -> Result<GameDatabase, DataError> {
    load_at_era(goods, 1)
}

fn error_text(goods: &str) -> String {
    load(goods).expect_err("load fails").to_string()
}

fn mid(db: &GameDatabase, key: &str) -> GoodDef {
    let id = db
        .try_get_good(key, QualityGrade::Mid)
        .expect("good exists");
    db.good(id).clone()
}

const NEW_HEADER: &str = "key,category,base_price,base_demand,stage,era,tags\n";

#[test]
fn new_format_reads_stage_era_and_tags() {
    let db = load_at_era(
        &format!(
            "{NEW_HEADER}wheat,grain,10,0,raw,1,crop\nbread,food,20,4,product,2,consumer|preserved\nmachine,tools,90,0,product,4,capital|licensed|made_to_order\n"
        ),
        4,
    )
    .unwrap();
    let wheat = mid(&db, "wheat");
    assert_eq!(wheat.stage, GoodStage::Raw);
    assert_eq!(wheat.era, 1);
    assert!(wheat.tags.has(GoodTags::CROP));
    assert!(!wheat.tags.has(GoodTags::CONSUMER));
    let bread = mid(&db, "bread");
    assert_eq!(bread.era, 2);
    assert!(bread.tags.has(GoodTags::CONSUMER) && bread.tags.has(GoodTags::PRESERVED));
    assert!(bread.traits.is_preserved);
    let machine = mid(&db, "machine");
    assert_eq!(machine.era, 4);
    assert!(machine.traits.requires_license && machine.traits.made_to_order);
    assert!(machine.tags.has(GoodTags::CAPITAL));
}

#[test]
fn unknown_tag_is_an_error() {
    let text = error_text(&format!(
        "{NEW_HEADER}wheat,grain,10,0,raw,1,crop\nbread,food,20,0,product,1,shiny\n"
    ));
    assert!(text.contains("shiny"), "{text}");
    assert!(text.contains("row 2"), "{text}");
}

#[test]
fn unknown_stage_and_era_are_errors() {
    let text = error_text(&format!("{NEW_HEADER}wheat,grain,10,0,seed,1,crop\n"));
    assert!(text.contains("seed") && text.contains("row 1"), "{text}");
    let text = error_text(&format!("{NEW_HEADER}wheat,grain,10,0,raw,5,crop\n"));
    assert!(text.contains("era") && text.contains("row 1"), "{text}");
}

#[test]
fn consumer_tag_must_match_base_demand() {
    let text = error_text(&format!("{NEW_HEADER}bread,food,20,0,product,1,consumer\n"));
    assert!(
        text.contains("consumer") && text.contains("row 1"),
        "{text}"
    );
    let text = error_text(&format!("{NEW_HEADER}bread,food,20,4,product,1,crop\n"));
    assert!(
        text.contains("consumer") && text.contains("row 1"),
        "{text}"
    );
}

#[test]
fn old_format_columns_rejected_with_tags() {
    for column in ["requires_license", "made_to_order"] {
        let text = error_text(&format!(
            "key,category,base_price,base_demand,stage,era,tags,{column}\nwheat,grain,10,0,raw,1,crop,0\n"
        ));
        assert!(text.contains(column), "{text}");
    }
}

#[test]
fn old_format_keeps_todays_traits() {
    let db = load(
        "key,category,base_price,base_demand,requires_license,made_to_order\nwheat,grain,10,0,0,0\nsalt_fish,food,12,3,1,1\n",
    )
    .unwrap();
    let wheat = mid(&db, "wheat");
    assert_eq!(wheat.stage, GoodStage::Product);
    assert_eq!(wheat.era, 1);
    assert_eq!(wheat.tags, GoodTags::default());
    let fish = mid(&db, "salt_fish");
    assert_eq!(fish.stage, GoodStage::Product);
    assert_eq!(fish.era, 1);
    assert!(fish.tags.has(GoodTags::CONSUMER));
    assert!(fish.tags.has(GoodTags::LICENSED) && fish.traits.requires_license);
    assert!(fish.tags.has(GoodTags::MADE_TO_ORDER) && fish.traits.made_to_order);
    // The old format has no category that means 'preserved': the tag exists only in the new format.
    assert!(!fish.tags.has(GoodTags::PRESERVED) && !fish.traits.is_preserved);
}
