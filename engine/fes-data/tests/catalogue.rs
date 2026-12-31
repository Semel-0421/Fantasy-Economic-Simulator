//! The free-mode catalogue (spec 2026-11-14-goods-and-tags-design.md): 98 goods, their chains and
//! their places on the free-mode map. Loads `data/free` at every era.
use fes_core::testing::free_data_dir;
use fes_core::{GoodId, IndustryTier, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, GoodTags, RecipeLine, SpecialtyKind};
use fes_data::map::MapNodeDef;
use fes_data::{FileDataSource, MapDef};
use std::collections::BTreeSet;

const TERRAIN: [&str; 6] = ["plains", "pasture", "forest", "hills", "mountain", "coast"];
const SPECIALTY_RAWS: [&str; 10] = [
    "saffra", "mirel", "luneth", "varn", "elowen", "solith", "argen", "keshite", "dravine",
    "mythar",
];
const AURELIA_RAWS: [&str; 5] = ["saffra", "mirel", "luneth", "varn", "solith"];

fn load(era: u8) -> GameDatabase {
    let source = FileDataSource::new(free_data_dir());
    GameDatabase::load_at_era(&source, era).expect("free data loads")
}

fn eras() -> Vec<GameDatabase> {
    (1..=4).map(load).collect()
}

fn map() -> MapDef {
    MapDef::load(&FileDataSource::new(free_data_dir())).expect("free map")
}

fn mid_price(db: &GameDatabase, base: i32) -> i64 {
    i64::from(db.good(GoodId::from(base, QualityGrade::Mid)).base_price)
}

/// The base goods some loaded facility outputs.
fn made(db: &GameDatabase) -> BTreeSet<i32> {
    db.facilities
        .iter()
        .flat_map(|f| {
            db.recipes[f.method(db.era()).recipe]
                .outputs
                .iter()
                .map(|l| l.good.base_index())
        })
        .collect()
}

#[test]
fn catalogue_has_98_goods_at_era_4() {
    assert_eq!(load(4).base_good_count(), 98);
}

#[test]
fn goods_per_era_are_53_16_13_16() {
    let counts: Vec<usize> = eras().iter().map(|db| db.base_good_count()).collect();
    assert_eq!(counts, vec![53, 69, 82, 98]);
}

#[test]
fn every_input_is_made_earlier() {
    for db in eras() {
        let made = made(&db);
        for f in &db.facilities {
            let recipe = &db.recipes[f.method(db.era()).recipe];
            for line in recipe.inputs.iter().chain(&recipe.aids) {
                assert!(
                    made.contains(&line.good.base_index()),
                    "era {}: '{}' of '{}' is made by no facility",
                    db.era(),
                    db.good(line.good).base_key,
                    recipe.key
                );
            }
        }
    }
}

#[test]
fn inputs_within_budget() {
    for db in eras() {
        for recipe in &db.recipes {
            let distinct: BTreeSet<i32> =
                recipe.inputs.iter().map(|l| l.good.base_index()).collect();
            assert!(
                distinct.len() <= 4,
                "era {}: recipe '{}' has {} inputs",
                db.era(),
                recipe.key,
                distinct.len()
            );
        }
    }
}

#[test]
fn every_facility_profits_at_base_prices() {
    for db in eras() {
        let value = |lines: &[RecipeLine]| -> i64 {
            lines
                .iter()
                .map(|l| mid_price(&db, l.good.base_index()) * i64::from(l.quantity))
                .sum()
        };
        for f in &db.facilities {
            let recipe = &db.recipes[f.method(db.era()).recipe];
            let upkeep = db.config.facility_upkeep[f.tier as usize];
            let (out, inputs) = (
                value(&recipe.outputs),
                value(&recipe.inputs) + value(&recipe.aids),
            );
            assert!(
                out > inputs + upkeep,
                "era {}: '{}' makes {out}, its inputs and aids cost {inputs} and upkeep {upkeep}",
                db.era(),
                f.key
            );
        }
    }
}

#[test]
fn every_good_has_a_use() {
    let mut used: BTreeSet<String> = BTreeSet::new();
    for db in eras() {
        for recipe in &db.recipes {
            for line in recipe.inputs.iter().chain(&recipe.aids) {
                used.insert(db.good(line.good).base_key.clone());
            }
        }
    }
    let db = load(4);
    for good in db.goods.iter().filter(|g| g.grade() == QualityGrade::Mid) {
        let has_use = good.tags.has(GoodTags::CONSUMER)
            || good.tags.has(GoodTags::CAPITAL)
            || used.contains(&good.base_key);
        assert!(has_use, "'{}' has no use", good.base_key);
    }
}

#[test]
fn primary_facilities_have_terrain() {
    let db = load(4);
    let primaries: Vec<&FacilityDef> = db
        .facilities
        .iter()
        .filter(|f| f.tier == IndustryTier::Primary)
        .collect();
    assert_eq!(
        primaries.len(),
        22,
        "12 raw and 10 specialty raw facilities"
    );
    for f in primaries {
        assert_ne!(f.terrain_mask, 0, "'{}' stands anywhere", f.key);
    }
}

#[test]
fn specialty_raws_are_exclusive() {
    let db = load(4);
    for raw in SPECIALTY_RAWS {
        let tag = format!("sp_{raw}");
        let rule = db.specialty(&tag).expect("a specialty rule");
        assert_eq!(rule.kind, SpecialtyKind::Exclusive, "{tag}");
        let bit = db.tag_bit(&tag).expect("tag in vocabulary");
        let good = db
            .try_get_good(raw, QualityGrade::Mid)
            .expect("specialty raw")
            .base_index();
        assert_eq!(rule.exclusive_goods, vec![good], "{tag}");
        let makers: Vec<&FacilityDef> = db
            .facilities
            .iter()
            .filter(|f| {
                db.recipes[f.method(db.era()).recipe]
                    .outputs
                    .iter()
                    .any(|l| l.good.base_index() == good)
            })
            .collect();
        // A works that makes it without a vein is no Primary facility (Plan 4m, spec A1).
        let (mines, works): (Vec<&FacilityDef>, Vec<&FacilityDef>) = makers
            .into_iter()
            .partition(|f| f.tier == IndustryTier::Primary);
        assert_eq!(mines.len(), 1, "{raw} has one Primary maker");
        assert_eq!(mines[0].terrain_mask, bit, "{raw} stands on its own tag");
        let works: Vec<&str> = works.iter().map(|f| f.key.as_str()).collect();
        let expected: &[&str] = if raw == "solith" {
            &["transmutation_works"]
        } else {
            &[]
        };
        assert_eq!(works, expected, "{raw}");
        let def = db.good(GoodId::from(good, QualityGrade::Mid));
        assert!(def.tags.has(GoodTags::CONSUMER));
        assert!((2..=4).contains(&def.base_demand), "{raw} demand");
    }
}

fn villages(map: &MapDef) -> Vec<&MapNodeDef> {
    map.nodes
        .iter()
        .filter(|n| n.level == WorldLevel::Village)
        .collect()
}

fn continent_of(key: &str) -> &str {
    key.split('_').next().expect("a key")
}

fn has(node: &MapNodeDef, tag: &str) -> bool {
    node.tags.iter().any(|t| t == tag)
}

#[test]
fn every_village_has_a_terrain_tag() {
    let map = map();
    let villages = villages(&map);
    assert_eq!(villages.len(), 20);
    for v in villages {
        let terrain = TERRAIN.iter().filter(|t| has(v, t)).count();
        assert!(
            (1..=2).contains(&terrain),
            "{} has {terrain} terrain tags",
            v.key
        );
    }
}

#[test]
fn each_specialty_tag_on_its_villages() {
    let map = map();
    for raw in SPECIALTY_RAWS {
        let tag = format!("sp_{raw}");
        let holders: Vec<&MapNodeDef> = map.nodes.iter().filter(|n| has(n, &tag)).collect();
        assert!(holders.iter().all(|n| n.level == WorldLevel::Village));
        let on: Vec<&str> = holders.iter().map(|n| continent_of(&n.key)).collect();
        // Both continents have coin metal (Plan 4m Task 2, U4m-2).
        let expected: &[&str] = match raw {
            "solith" => &["aur", "bor"],
            "argen" => &["aur", "aur", "bor"],
            _ if AURELIA_RAWS.contains(&raw) => &["aur"],
            _ => &["bor"],
        };
        assert_eq!(on, expected, "{tag}");
    }
}

#[test]
fn each_terrain_tag_on_both_continents() {
    let map = map();
    let villages = villages(&map);
    for tag in TERRAIN {
        for continent in ["aur", "bor"] {
            assert!(
                villages
                    .iter()
                    .any(|v| continent_of(&v.key) == continent && has(v, tag)),
                "{tag} is missing on {continent}"
            );
        }
    }
}

#[test]
fn aether_vein_on_two_villages_per_continent() {
    let map = map();
    for continent in ["aur", "bor"] {
        let veins = villages(&map)
            .iter()
            .filter(|v| continent_of(&v.key) == continent && has(v, "aether_vein"))
            .count();
        assert_eq!(veins, 2, "{continent}");
    }
}

#[test]
fn coast_only_on_villages_of_port_cities() {
    let map = map();
    let ports: BTreeSet<&str> = map
        .nodes
        .iter()
        .filter(|n| n.port)
        .map(|n| n.key.as_str())
        .collect();
    assert!(!ports.is_empty());
    for n in map.nodes.iter().filter(|n| has(n, "coast")) {
        assert!(
            n.port || ports.contains(n.parent_key.as_str()),
            "{} is coastal but neither a port nor a village of a port city",
            n.key
        );
    }
}

#[test]
fn facility_count_never_falls_with_the_era() {
    let counts: Vec<usize> = eras().iter().map(|db| db.facilities.len()).collect();
    assert_eq!(counts.last(), Some(&82));
    assert!(counts.windows(2).all(|w| w[0] <= w[1]), "{counts:?}");
}

#[test]
fn profile_tag_limits_village_goods() {
    let db = load(1);
    let carried = |level: WorldLevel, key: &str| {
        let id = db.try_get_good(key, QualityGrade::Mid).expect("good");
        let good = db.good(id);
        db.market_profiles
            .iter()
            .any(|rule| rule.level == level && rule.matches(good))
    };
    assert!(!carried(WorldLevel::Village, "ore"));
    assert!(!carried(WorldLevel::Village, "timber"));
    assert!(carried(WorldLevel::Village, "bread"));
    assert!(carried(WorldLevel::Village, "hand_tools"));
    assert!(carried(WorldLevel::City, "ore"));
}

#[test]
fn fullscale_matches_free_catalogue() {
    for name in [
        "goods.csv",
        "recipes.csv",
        "facilities.csv",
        "specialties.csv",
        "market_profiles.csv",
        "buildings.csv",
    ] {
        let free = std::fs::read(free_data_dir().join(name)).expect("free file");
        let full = std::fs::read(fes_core::testing::fullscale_data_dir().join(name))
            .expect("full-scale file");
        assert_eq!(
            free, full,
            "{name} differs between data/free and data/fullscale"
        );
    }
}
