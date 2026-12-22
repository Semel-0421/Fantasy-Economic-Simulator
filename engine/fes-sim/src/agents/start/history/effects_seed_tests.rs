//! A prehistory boom of farms stands only where their seed is in reach, pays for it, and quotes
//! its places together, so two never count the same lots (user rule 2026-12-22).
use super::*;
use crate::agents::production::seed::tests::{
    clear_shelves, coins, goods, held_seed, offer, seed_good, seed_need, seed_type, shared_reach,
    stage, Stage,
};
use crate::agents::start::demand::regions;
use crate::stats::journal_tests::fixture;

fn region_of(ctx: &SimContext, node: i32) -> Region {
    let nodes = ctx.services.get::<NodeTable>();
    regions(nodes)
        .into_iter()
        .find(|r| r.nodes.contains(&node))
        .expect("the village's region")
}

/// The region of `places[0]` narrowed to `places`.
fn only(ctx: &SimContext, places: &[i32]) -> Region {
    Region {
        city: region_of(ctx, places[0]).city,
        nodes: places.to_vec(),
    }
}

#[test]
fn a_farm_boom_prices_the_seed_of_its_place() {
    let Stage {
        mut sim,
        def,
        node,
        need,
        cell,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let region = only(ctx, &[node]);
    let price = i64::from(ctx.world.get::<crate::economy::MarketStore>().price[cell]);
    let def_row = &ctx.services.database.facilities[def as usize];
    let (cost, places) = boom_sites(ctx, &region, def_row, 1, true).expect("one place");
    let (unseeded, plain) = boom_sites(ctx, &region, def_row, 1, false).unwrap();
    assert_eq!((places.clone(), plain), (vec![node], vec![node]));
    assert_eq!(
        cost,
        unseeded + need * price,
        "the seed is part of the cost"
    );
}

#[test]
fn without_seed_a_boom_takes_no_farm() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    clear_shelves(ctx, good);
    let region = region_of(ctx, node);
    let def_row = &ctx.services.database.facilities[def as usize];
    assert!(
        boom_sites(ctx, &region, def_row, 1, false).is_some(),
        "it fits"
    );
    assert_eq!(boom_sites(ctx, &region, def_row, 1, true), None, "no seed");
    let db = std::sync::Arc::clone(&ctx.services.database);
    for count in 1..=3 {
        if let Some((_, def, _)) = boom(ctx, &region, count, true) {
            assert!(!needs_seed(&db, def) || seed_good(&db, def) != good);
        }
    }
}

/// Two places reach one cell holding one run's seed: the batch takes one farm, never two; with
/// two runs' seed it takes both.
#[test]
fn a_boom_quotes_shared_lots_once() {
    for runs in [1, 2] {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let db = std::sync::Arc::clone(&ctx.services.database);
        let def = seed_type(&db);
        let (a, b, cell) = shared_reach(ctx, def);
        clear_shelves(ctx, seed_good(&db, def));
        offer(ctx, a, cell, (runs * seed_need(&db, def)) as i32);
        let def_row = &db.facilities[def as usize];
        let region = only(ctx, &[a, b]);
        assert!(boom_sites(ctx, &region, def_row, 1, true).is_some());
        let two = boom_sites(ctx, &region, def_row, 2, true);
        assert_eq!(two.is_some(), runs == 2, "{runs} run(s) on sale");
    }
}

/// End to end: a boom founds only farms it can seed and pay, each holding one run's seed, and
/// moves coins and goods without making any.
#[test]
fn an_applied_boom_seeds_every_farm_it_founds() {
    let Stage {
        mut sim,
        good,
        node,
        need,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    ctx.world
        .get_mut::<GroupTable>()
        .add(KIND_PRIVATE_ENTERPRISE, node, -1, 10_000_000, false);
    let region = region_of(ctx, node);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = *db
        .history_events
        .iter()
        .find(|d| d.kind == HistoryKind::Boom)
        .expect("a boom");
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let mut rng = DetRandom::new(7);
    let founded = apply_boom(ctx, &region, &def, &mut rng).expect("the rich group booms");
    assert!(founded.len() >= def.facilities_min as usize);
    let facilities = ctx.world.get::<FacilityTable>();
    for &f in &founded {
        let kind = facilities.def_index[f as usize];
        if needs_seed(&db, kind) && seed_good(&db, kind) == good {
            assert_eq!(held_seed(ctx, f as usize, good), need);
        }
    }
    assert_eq!(coins(ctx), coins_before);
    assert_eq!(goods(ctx, good), goods_before);
}
