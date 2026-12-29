//! The rule-made node tags of the full-scale world (catalogue spec 5), written by
//! `data/tools/tag-fullscale.mjs`.
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use fes_data::map::MapNodeDef;
use fes_data::{FileDataSource, MapDef};
use std::collections::{BTreeMap, BTreeSet};

const TERRAIN: [&str; 6] = ["plains", "pasture", "forest", "hills", "mountain", "coast"];

fn map() -> MapDef {
    MapDef::load(&FileDataSource::new(fullscale_data_dir())).expect("full-scale map")
}

fn has(n: &MapNodeDef, tag: &str) -> bool {
    n.tags.iter().any(|t| t == tag)
}

fn is_specialty(tag: &str) -> bool {
    tag.starts_with("sp_")
}

#[test]
fn every_tag_present() {
    let db = GameDatabase::load(&FileDataSource::new(fullscale_data_dir())).expect("database");
    let map = map();
    let present: BTreeSet<&str> = map
        .nodes
        .iter()
        .flat_map(|n| n.tags.iter().map(String::as_str))
        .collect();
    // The full-scale map has no ports: `coast` is assigned by the hash rule like the other terrain.
    for tag in db.tags() {
        assert!(present.contains(tag.as_str()), "no node carries '{tag}'");
    }
    for tag in &present {
        assert!(db.tag_bit(tag).is_some(), "unknown tag '{tag}' on the map");
    }
}

#[test]
fn every_village_has_a_terrain_tag() {
    let map = map();
    let villages: Vec<&MapNodeDef> = map
        .nodes
        .iter()
        .filter(|n| n.level == WorldLevel::Village)
        .collect();
    assert_eq!(villages.len(), 1250);
    for v in villages {
        let terrain = v
            .tags
            .iter()
            .filter(|t| TERRAIN.contains(&t.as_str()))
            .count();
        assert!(
            (1..=2).contains(&terrain),
            "{} has {terrain} terrain tags",
            v.key
        );
    }
}

#[test]
fn tags_sit_on_villages_only() {
    for n in map()
        .nodes
        .iter()
        .filter(|n| n.level != WorldLevel::Village)
    {
        assert!(n.tags.is_empty(), "{} is not a village but has tags", n.key);
    }
}

#[test]
fn each_specialty_is_rare_and_regional() {
    let map = map();
    let parent: BTreeMap<&str, &str> = map
        .nodes
        .iter()
        .map(|n| (n.key.as_str(), n.parent_key.as_str()))
        .collect();
    let mut regions: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &map.nodes {
        for tag in n.tags.iter().filter(|t| is_specialty(t)) {
            *count.entry(tag).or_default() += 1;
            let city = parent[n.key.as_str()];
            regions.entry(tag).or_default().insert(parent[city]);
        }
    }
    assert_eq!(count.len(), 10);
    for (tag, n) in count {
        assert!((8..=32).contains(&n), "{tag} is on {n} villages");
        // Coin metal also has the sites that Plan 4m Task 2 added to the continents without it.
        let most = match tag {
            "sp_solith" | "sp_argen" => 10,
            _ => 2,
        };
        assert!(regions[tag].len() <= most, "{tag} spans {:?}", regions[tag]);
    }
}

#[test]
fn aether_vein_is_about_three_percent() {
    let n = map().nodes.iter().filter(|n| has(n, "aether_vein")).count();
    assert!((25..=55).contains(&n), "{n} villages carry aether_vein");
}

#[test]
fn no_nation_holds_all_specialties() {
    let map = map();
    let parent: BTreeMap<&str, &str> = map
        .nodes
        .iter()
        .map(|n| (n.key.as_str(), n.parent_key.as_str()))
        .collect();
    let mut by_nation: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for n in map.nodes.iter().filter(|n| n.level == WorldLevel::Village) {
        let mut at = n.key.as_str();
        while map.nodes.iter().find(|m| m.key == at).map(|m| m.level) != Some(WorldLevel::Nation) {
            at = parent[at];
        }
        for tag in n.tags.iter().filter(|t| is_specialty(t)) {
            by_nation.entry(at).or_default().insert(tag);
        }
    }
    for (nation, tags) in by_nation {
        assert!(tags.len() < 10, "{nation} holds all ten specialties");
    }
}

/// What its buyer has for years (splendour plan S-d). All other fine goods are used up.
#[test]
fn both_sets_mark_the_same_goods_as_lasting() {
    let lasting = BTreeSet::from([
        "clothes",
        "shoes",
        "pottery",
        "cookware",
        "furniture",
        "fine_clothes",
        "books",
        "glassware",
        "mirrors",
        "aether_stove",
        "aether_lamp",
        "rune_clock",
        "rune_cutlery",
        "resonance_horn",
        "stitching_engine",
        "gear_cycle",
        "luneth_silk",
        "varn_cloth",
        "keshite",
        "dravine",
        "mythar",
    ]);
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = GameDatabase::load_at_era(&FileDataSource::new(dir), 4).expect("database");
        let marked = db.goods.iter().filter(|g| g.tags.has(GoodTags::LASTING));
        let marked: BTreeSet<&str> = marked.map(|g| g.base_key.as_str()).collect();
        assert_eq!(marked, lasting);
    }
}
