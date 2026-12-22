//! A prehistory boom of farms stands only where their seed is in reach, and pays for it.
use super::*;
use crate::agents::production::seed::tests::{clear_shelves, seed_good, stage, Stage};
use crate::agents::start::demand::regions;

fn region_of(ctx: &SimContext, node: i32) -> Region {
    let nodes = ctx.services.get::<NodeTable>();
    regions(nodes)
        .into_iter()
        .find(|r| r.nodes.contains(&node))
        .expect("the village's region")
}

#[test]
fn a_farm_boom_takes_only_places_with_seed_and_prices_it() {
    let Stage {
        mut sim,
        def,
        node,
        need,
        cell,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let region = region_of(ctx, node);
    let seeds = boom_seeds(ctx, &region, 2);
    let price = i64::from(ctx.world.get::<crate::economy::MarketStore>().price[cell]);
    assert_eq!(
        seeds[&(node, def)],
        vec![Some(need * price), Some(2 * need * price)]
    );
    let def_row = &ctx.services.database.facilities[def as usize];
    let (cost, places) = boom_sites(ctx, &region, def_row, 1, Some(&seeds)).expect("one place");
    assert_eq!(places, vec![node], "the only village with seed in reach");
    let (unseeded, plain) = boom_sites(ctx, &region, def_row, 1, None).unwrap();
    if plain == places {
        assert_eq!(
            cost,
            unseeded + need * price,
            "the seed is part of the boom's cost"
        );
    }
}

#[test]
fn without_seed_a_boom_founds_no_farm() {
    let Stage {
        mut sim,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    clear_shelves(ctx, good);
    let region = region_of(ctx, node);
    let seeds = boom_seeds(ctx, &region, 3);
    let db = std::sync::Arc::clone(&ctx.services.database);
    for count in 1..=3 {
        if let Some((_, def, _)) = boom(ctx, &region, count, Some(&seeds)) {
            assert!(
                !needs_seed(&db, def) || seed_good(&db, def) != good,
                "a type whose seed is off every shelf is never chosen"
            );
        }
    }
}
