//! A subsidised producer that needs seed opens only where its seed is in reach, and buys it.
use super::*;
use crate::agents::investment::right_tests::MineSite;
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
    let def = Opener::producer_of((&ctx.world, &db), nation, good)
        .expect("a producer of the seed's good");
    let (site, seed) = opener(ctx, |o| o.site(nation, def, 0));
    assert!(site >= 0, "the village with seed on sale is a site");
    assert!(seed.seed > 0, "the site's seed is priced");
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let f = ctx.world.get::<FacilityTable>().count();
    let policy = SubsidyPolicy {
        nation,
        good,
        end_year: 99,
    };
    opener(ctx, |o| o.open_producer(&policy));
    assert!(ctx.world.get::<FacilityTable>().count() > f);
    assert_eq!(held_seed(ctx, f, good), need);
    assert_eq!(coins(ctx), coins_before);
    assert_eq!(goods(ctx, good), goods_before);
    clear_shelves(ctx, good);
    let (site, _) = opener(ctx, |o| o.site(nation, def, 0));
    assert_eq!(site, -1, "no seed in reach: no site");
}

/// The money test counts the seed: a site stands when the state's excess is exactly the cost,
/// the plot and the seed, and not one coin short of it.
#[test]
fn a_subsidised_site_needs_the_money_for_its_seed_to_the_coin() {
    let Stage {
        mut sim,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let nation = banks.nation_of(nodes, node);
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000_000;
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = Opener::producer_of((&ctx.world, &db), nation, good)
        .expect("a producer of the seed's good");
    let excess = state_excess(&ctx.world, nodes, banks, &db.config, nation);
    let (site, seed) = opener(ctx, |o| o.site(nation, def, 0));
    let coins = seed.total();
    assert!(site >= 0 && coins > 0);
    let nodes = ctx.services.get::<NodeTable>();
    let plot = land_price(&ctx.world, nodes, &db.config, site as usize);
    let cost = excess - plot - coins;
    assert_eq!(opener(ctx, |o| o.site(nation, def, cost)), (site, seed));
    let (short, _) = opener(ctx, |o| o.site(nation, def, cost + 1));
    assert_ne!(short, site, "one coin short of the seed: not this site");
    let (unseeded, _) = opener(ctx, |o| o.site(nation, def, cost + coins));
    assert_ne!(unseeded, site, "the cost and the plot alone are not enough");
}

/// A subsidised mine of a coin metal opens with its first right, and the nation that sells the
/// right needs no coins for it.
#[test]
fn a_subsidised_mine_opens_with_its_right() {
    let mut site = MineSite::new();
    let def = site.db.facilities[site.def as usize].clone();
    let good = site.db.recipes[def.method(site.db.era()).recipe].outputs[0]
        .good
        .0;
    let nation = site.nation as i32;
    let ctx = site.sim.context_mut();
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000_000;
    let (nodes, banks) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    let excess = state_excess(&ctx.world, nodes, banks, &site.db.config, nation);
    let (found, _) = opener(ctx, |o| o.site(nation, &def, 0));
    assert_eq!(found, site.node);
    let nodes = ctx.services.get::<NodeTable>();
    let plot = land_price(&ctx.world, nodes, &site.db.config, found as usize);
    let most = excess - plot;
    assert_eq!(opener(ctx, |o| o.site(nation, &def, most)).0, found);
    assert_ne!(opener(ctx, |o| o.site(nation, &def, most + 1)).0, found);
    let policy = SubsidyPolicy {
        nation,
        good,
        end_year: 99,
    };
    let groups = ctx.world.get::<GroupTable>().count();
    let mut probe = MineSite::new();
    let ctx = probe.sim.context_mut();
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000_000;
    opener(ctx, |o| o.open_producer(&policy));
    let founded = &ctx.world.get::<GroupTable>().kind[groups..];
    let config = &site.db.config;
    let stakes = founded.iter().map(|&k| config.group_start_cash[k as usize]);
    let cost = config.facility_start_cash[def.tier as usize] + plot + stakes.sum::<i64>();
    site.assert_founded_by_the_state(cost, |site| {
        opener(site.sim.context_mut(), |o| o.open_producer(&policy));
    });
}
