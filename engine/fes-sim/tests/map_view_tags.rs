//! The map view carries each node's tags (web tag tiles, Task 1).
use crate::common;
use common::build_sample;
use fes_core::testing::free_data_dir;
use fes_data::{FileDataSource, MapDef};
use fes_sim::views;
use fes_sim::world::NodeTable;
use std::collections::BTreeSet;

#[test]
fn map_view_lists_node_tags() {
    let sim = build_sample(&[]);
    let ctx = sim.context();
    let map = views::map(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let village = map.nodes.iter().max_by_key(|n| n.tags.len());
    let village = village.expect("a village with tags");
    assert!(village.tags.len() > 1);
    let source = MapDef::load(&FileDataSource::new(free_data_dir())).unwrap();
    let written = source.nodes.iter().find(|n| n.key == village.key).unwrap();
    let tags: BTreeSet<&str> = village.tags.iter().map(String::as_str).collect();
    assert_eq!(tags, written.tags.iter().map(String::as_str).collect());
    // Order follows the vocabulary.
    let order: Vec<&String> = ctx
        .services
        .database
        .tags()
        .iter()
        .filter(|t| village.tags.contains(t))
        .collect();
    assert_eq!(
        order.iter().map(|t| t.as_str()).collect::<Vec<_>>(),
        village.tags
    );
    let city = map.nodes.iter().find(|n| n.level == 3).expect("a city");
    let nation = map.nodes.iter().find(|n| n.level == 1).expect("a nation");
    assert!(city.tags.is_empty());
    assert!(nation.tags.is_empty());
    for n in &map.nodes {
        assert_eq!(
            n.tags.len(),
            nodes.tag_mask[n.id as usize].count_ones() as usize,
            "{}",
            n.key
        );
    }
}
