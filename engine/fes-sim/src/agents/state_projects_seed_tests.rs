//! A state farm's type is weighed with its seed in reach; the farm buys it from the reserve's coins
//! when it opens (user rule 2026-12-22).
use super::*;
use crate::agents::production::seed::needs_seed;
use crate::agents::production::seed::tests::{
    clear_shelves, coins, goods, held_seed, offer, seed_good, stage, Stage,
};
use crate::context::SimContext;

fn planner<T>(ctx: &mut SimContext, act: impl FnOnce(&mut Planner) -> T) -> T {
    let s = &ctx.services;
    let mut count = Vec::new();
    let mut p = Planner {
        world: &mut ctx.world,
        events: &mut ctx.events,
        db: &s.database,
        services: s,
        nodes: s.get::<NodeTable>(),
        banks: s.get::<NodeBanks>(),
        routes: s.get::<RouteTable>(),
        ports: s.get::<NodePorts>(),
        specialties: s.get::<NodeSpecialties>(),
        count: &mut count,
        turn: 0,
    };
    p.count_facilities();
    act(&mut p)
}

#[test]
fn farmland_without_seed_in_reach_takes_no_farm_needing_it() {
    let Stage {
        mut sim,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    clear_shelves(ctx, good);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    let project = planner(ctx, |p| p.site(kind::FARMLAND, nation));
    let def = project.def_index;
    assert!(def < 0 || !needs_seed(&db, def) || seed_good(&db, def) != good);
}

#[test]
fn a_state_farm_buys_its_seed_as_it_opens() {
    let Stage {
        mut sim,
        def,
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
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000;
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let f = ctx.world.get::<FacilityTable>().count();
    let project = StateProject {
        kind: kind::FARMLAND,
        nation,
        node,
        route: -1,
        def_index: def,
        done_turn: 0,
    };
    planner(ctx, |p| {
        let seed = p
            .opening_seed(&project)
            .expect("seed in reach, reserve rich");
        p.open_facility(&project, seed)
    });
    assert_eq!(held_seed(ctx, f, good), need);
    assert_eq!(coins(ctx), coins_before);
    assert_eq!(goods(ctx, good), goods_before);
}

/// Lead's rule (rework 1): a finished farm project whose seed is off sale does not open seedless;
/// it waits, changing nothing, and opens with its seed the week the seed is on sale again.
#[test]
fn a_state_farm_waits_for_its_seed() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        cell,
        need,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000;
    clear_shelves(ctx, good);
    // Only this project, finished this week.
    ctx.world.get_mut::<DevelopmentState>().projects = vec![StateProject {
        kind: kind::FARMLAND,
        nation,
        node,
        route: -1,
        def_index: def,
        done_turn: 0,
    }];
    let f = ctx.world.get::<FacilityTable>().count();
    let before = sim.save();
    planner(sim.context_mut(), |p| p.finish());
    assert_eq!(sim.save(), before, "waiting changes nothing");
    let ctx = sim.context_mut();
    offer(ctx, node, cell, 1000);
    planner(ctx, |p| p.finish());
    assert_eq!(ctx.world.get::<FacilityTable>().count(), f + 1, "it opens");
    assert_eq!(held_seed(ctx, f, good), need);
    assert!(ctx.world.get::<DevelopmentState>().projects.is_empty());
}
