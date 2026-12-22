//! A subsidised producer that needs seed opens only where its seed is in reach, and buys it.
use super::*;
use crate::agents::production::seed::tests::{
    clear_shelves, coins, goods, held_seed, stage, Stage,
};
use crate::agents::BankState;
use crate::context::SimContext;

fn opener<T>(ctx: &mut SimContext, act: impl FnOnce(&mut Opener) -> T) -> T {
    let s = &ctx.services;
    let mut count = Vec::new();
    let mut o = Opener {
        world: &mut ctx.world,
        db: &s.database,
        services: s,
        nodes: s.get::<NodeTable>(),
        banks: s.get::<NodeBanks>(),
        count: &mut count,
    };
    o.count_facilities();
    act(&mut o)
}

#[test]
fn a_subsidised_farm_stands_only_with_seed_and_buys_it() {
    let Stage {
        mut sim,
        good,
        node,
        need,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000_000;
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = Opener::producer_of(&db, good).expect("a producer of the seed's good");
    let (site, seed) = opener(ctx, |o| o.site(nation, def, 0));
    if site >= 0 {
        assert!(seed > 0, "the site's seed is priced");
    }
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let f = ctx.world.get::<FacilityTable>().count();
    let policy = SubsidyPolicy {
        nation,
        good,
        end_year: 99,
    };
    opener(ctx, |o| o.open_producer(&policy));
    if site >= 0 {
        assert!(ctx.world.get::<FacilityTable>().count() > f);
        assert_eq!(held_seed(ctx, f, good), need);
        assert_eq!(coins(ctx), coins_before);
        assert_eq!(goods(ctx, good), goods_before);
    }
    clear_shelves(ctx, good);
    let (site, _) = opener(ctx, |o| o.site(nation, def, 0));
    assert_eq!(site, -1, "no seed in reach: no site");
}
