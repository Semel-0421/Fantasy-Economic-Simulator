//! A state farm's type is weighed with its seed in reach; the farm buys it from the reserve's coins
//! when it opens (user rule 2026-12-22).
use super::*;
use crate::agents::investment::right_tests::MineSite;
use crate::agents::production::seed::needs_seed;
use crate::agents::production::seed::tests::{
    clear_shelves, coins, goods, held_seed, offer, seed_good, stage, stage_in, Stage,
};
use crate::context::SimContext;
use crate::economy::coinage::SOLITH;
use crate::economy::mining_rights::MiningRights;
use crate::economy::MarketStore;

fn planner<T>(ctx: &mut SimContext, act: impl FnOnce(&mut Planner) -> T) -> T {
    planner_at(ctx, 0, act)
}

fn planner_at<T>(ctx: &mut SimContext, turn: i32, act: impl FnOnce(&mut Planner) -> T) -> T {
    let mut count = Vec::new();
    let mut p = Planner::new(ctx, &mut count);
    p.turn = turn;
    p.count_facilities();
    act(&mut p)
}

fn written_roads() -> crate::Simulation {
    let source = fes_data::FileDataSource::new(fes_core::testing::written_roads_data_dir());
    let builder = crate::SimulationBuilder::from_data(&source, 42).unwrap();
    builder.build().unwrap()
}

/// With grain dear everywhere, a nation whose neediest land fits the grain farm takes it while its
/// seed is on sale in reach, and another type once the seed is off every shelf.
#[test]
fn farmland_without_seed_in_reach_takes_no_farm_needing_it() {
    let Stage {
        mut sim, def, good, ..
    } = stage_in(written_roads(), 1000);
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let markets = ctx.world.get_mut::<MarketStore>();
    for c in 0..markets.cell_good.len() {
        if fes_core::GoodId(markets.cell_good[c]).base_index()
            == fes_core::GoodId(good).base_index()
        {
            markets.price[c] = markets.good_base_price[markets.cell_good[c] as usize] * 20;
        }
    }
    let nations = ctx
        .services
        .get::<NodeBanks>()
        .nation_count(ctx.services.get::<NodeTable>());
    let fits = (0..nations).find_map(|n| {
        let project = planner(ctx, |p| p.site(kind::FARMLAND, n));
        (project.def_index == def).then_some((n, project.node))
    });
    let (nation, node) = fits.expect("a nation takes the grain farm with seed in reach");
    clear_shelves(ctx, good);
    let project = planner(ctx, |p| p.site(kind::FARMLAND, nation));
    assert_eq!(project.node, node, "the same neediest land");
    let other = project.def_index;
    assert!(
        other != def && (other < 0 || !needs_seed(&db, other) || seed_good(&db, other) != good)
    );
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
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: def,
        done_turn: 0,
    };
    planner(ctx, |p| {
        let first = p
            .opening_costs(&project)
            .expect("seed in reach, reserve rich");
        p.open_facility(&project, first)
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
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: def,
        done_turn: 0,
    }];
    let f = ctx.world.get::<FacilityTable>().count();
    let before = sim.save();
    planner(sim.context_mut(), |p| p.finish());
    assert_eq!(sim.save(), before, "waiting changes nothing");
    // Seed on sale but a reserve that cannot pay: it still waits.
    let ctx = sim.context_mut();
    offer(ctx, node, cell, 1000);
    let reserve = ctx.world.get::<BankState>().reserve[nation as usize];
    ctx.world.get_mut::<BankState>().reserve[nation as usize] = 0;
    planner(ctx, |p| p.finish());
    assert_eq!(
        ctx.world.get::<FacilityTable>().count(),
        f,
        "no money: it waits"
    );
    ctx.world.get_mut::<BankState>().reserve[nation as usize] = reserve;
    planner(ctx, |p| p.finish());
    assert_eq!(ctx.world.get::<FacilityTable>().count(), f + 1, "it opens");
    assert_eq!(held_seed(ctx, f, good), need);
    assert!(ctx.world.get::<DevelopmentState>().projects.is_empty());
}

/// A finished farm waiting for its seed holds back none of the nation's other projects.
#[test]
fn a_waiting_farm_lets_the_nations_next_project_start() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    ctx.world.get_mut::<BankState>().reserve[nation as usize] += 1_000_000_000;
    clear_shelves(ctx, good);
    let farm = |done_turn| StateProject {
        kind: kind::FARMLAND,
        nation,
        node,
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: def,
        done_turn,
    };
    ctx.world.get_mut::<DevelopmentState>().projects = vec![farm(0), farm(-1)];
    planner(ctx, |p| {
        p.finish();
        assert_eq!(
            p.next_to_start(nation),
            Some(1),
            "the waiting farm holds nothing back"
        );
        p.start_next(nation + 1);
    });
    let projects = &ctx.world.get::<DevelopmentState>().projects;
    assert_eq!(projects.len(), 2);
    assert!(projects[1].done_turn > 0, "the next project started");
}

/// At the next new year's planning a farm that waited gives up: its land and room are free.
#[test]
fn a_waiting_farm_gives_up_at_the_new_year() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    clear_shelves(ctx, good);
    let waiting = StateProject {
        kind: kind::FARMLAND,
        nation,
        node,
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: def,
        done_turn: 10,
    };
    ctx.world.get_mut::<DevelopmentState>().projects = vec![waiting];
    assert_eq!(
        ctx.world.get::<DevelopmentState>().land_projects_at(node),
        1
    );
    let plots = ctx.world.get::<crate::agents::LandState>().plots[node as usize];
    planner_at(ctx, 52, |p| p.plan(nation));
    let development = ctx.world.get::<DevelopmentState>();
    assert!(
        !development.projects.iter().any(|p| p.done_turn >= 0),
        "the waiting farm is dropped"
    );
    let planned = development
        .projects
        .iter()
        .filter(|p| p.node == node && matches!(p.kind, kind::FARMLAND | kind::MINE))
        .count() as i32;
    assert_eq!(
        development.land_projects_at(node),
        planned,
        "its room is free"
    );
    assert_eq!(
        ctx.world.get::<crate::agents::LandState>().plots[node as usize],
        plots
    );
}

/// Package C1b, A6: a nation behind on its bonds keeps a finished farm across the new year and
/// opens it once the hold ends; another nation's waiting farm gives up as before.
#[test]
fn a_finished_project_is_kept_across_a_new_year_while_held() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        cell,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let nation_of = |ctx: &SimContext, node| {
        let nodes = ctx.services.get::<NodeTable>();
        ctx.services.get::<NodeBanks>().nation_of(nodes, node)
    };
    let nation = nation_of(ctx, node);
    let nodes = ctx.services.get::<NodeTable>().count() as i32;
    let other = (0..nodes)
        .find(|&n| nation_of(ctx, n) >= 0 && nation_of(ctx, n) != nation)
        .expect("a node of another nation");
    clear_shelves(ctx, good);
    let farm = |ctx: &SimContext, node, done_turn| StateProject {
        kind: kind::FARMLAND,
        nation: nation_of(ctx, node),
        node,
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: def,
        done_turn,
    };
    let kept = farm(ctx, node, 50);
    let projects = vec![
        kept.clone(),
        farm(ctx, node, -1),
        farm(ctx, other, 50),
        farm(ctx, other, -1),
    ];
    ctx.world.get_mut::<DevelopmentState>().projects = projects;
    let bank = ctx.world.get_mut::<BankState>();
    bank.debt_hold[nation as usize] = true;
    bank.reserve[nation as usize] += 1_000_000;
    let plots = ctx.world.get::<LandState>().plots.clone();
    while ctx.turn() < 52 {
        ctx.clock_mut().advance();
    }
    StateProjectSystem::default().execute(ctx).expect("a pass");
    let old = |p: &&StateProject| p.done_turn >= 0 && p.done_turn < 52;
    let left: Vec<StateProject> = {
        let development = ctx.world.get::<DevelopmentState>();
        development.projects.iter().filter(old).cloned().collect()
    };
    assert_eq!(
        left,
        std::slice::from_ref(&kept),
        "the held nation keeps its farm, the other loses it"
    );
    let development = ctx.world.get::<DevelopmentState>();
    assert!(
        !development
            .projects
            .iter()
            .any(|p| p.nation == nation && p.done_turn < 0),
        "a project not begun is dropped, and a held nation plans none"
    );
    assert_eq!(development.land_projects_at(node), 1, "its room is kept");
    assert_eq!(ctx.world.get::<LandState>().plots, plots);

    offer(ctx, node, cell, 1000);
    ctx.world.get_mut::<BankState>().debt_hold[nation as usize] = false;
    let f = ctx.world.get::<FacilityTable>().count();
    ctx.clock_mut().advance();
    StateProjectSystem::default().execute(ctx).expect("a pass");
    assert_eq!(ctx.world.get::<FacilityTable>().count(), f + 1, "it opens");
    assert!(!ctx.world.get::<DevelopmentState>().projects.contains(&kept));
}

/// Every route of the map data is paved and a highway, so only a trail is left to pick.
#[test]
fn state_road_sites_skip_trails() {
    let mut sim = written_roads();
    let ctx = sim.context_mut();
    let data = ctx.services.map.routes.len();
    assert!(ctx.services.get::<RouteTable>().count() > data);
    ctx.world.get_mut::<RoadState>().condition[..data].fill(1);
    ctx.world.get_mut::<DevelopmentState>().route_grade[..data].fill(1);
    let nations = ctx
        .services
        .get::<NodeBanks>()
        .nation_count(ctx.services.get::<NodeTable>());
    for nation in 0..nations {
        let sites = planner(ctx, |p| (p.road_site(nation), p.highway_site(nation)));
        assert_eq!(sites, (-1, -1), "nation {nation}");
    }
}

/// In the data a solith mine is no state type, so a land project may open one. The nation sells
/// its right, so none of its coins moves for it, and the project needs none to open.
#[test]
fn a_mine_on_state_land_opens_with_its_right() {
    let mut site = MineSite::new();
    let (nation, turn) = (site.nation, site.sim.turn());
    let project = StateProject {
        kind: kind::FARMLAND,
        nation: nation as i32,
        node: site.node,
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: site.def,
        done_turn: turn,
    };
    let config = &site.db.config;
    let start = config.facility_start_cash[IndustryTier::Primary as usize];
    let world = &mut site.sim.context_mut().world;
    world.get_mut::<DevelopmentState>().projects = vec![project];
    let stake = if family_at_node(world, site.node) < 0 {
        config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
    } else {
        0
    };
    world.get_mut::<BankState>().reserve[nation] = start + stake;
    site.assert_founded_by_the_state(start + stake, |site| {
        planner_at(site.sim.context_mut(), turn, |p| p.finish());
    });
}

/// With no quota to share no right is given: the finished project waits.
#[test]
fn a_mine_on_state_land_waits_while_no_right_is_left() {
    let mut site = MineSite::new();
    let turn = site.sim.turn();
    let project = StateProject {
        kind: kind::FARMLAND,
        nation: site.nation as i32,
        node: site.node,
        to: -1,
        tiles: Vec::new(),
        paves: false,
        def_index: site.def,
        done_turn: turn,
    };
    let world = &mut site.sim.context_mut().world;
    world.get_mut::<DevelopmentState>().projects = vec![project];
    let key = MiningRights::key(site.nation, SOLITH);
    world.get_mut::<MiningRights>().open_quota[key] = 0;
    let before = site.sim.save();
    planner_at(site.sim.context_mut(), turn, |p| p.finish());
    assert_eq!(site.sim.save(), before, "waiting changes nothing");
}
