//! The new road of the prehistory on tiles (tile territory, call W19).
use super::*;
use crate::agents::production::seed::tests::coins;
use crate::agents::road_works::{samples::*, validate};
use crate::agents::start::demand::regions;
use crate::agents::start::history::{restore_roads, HistoryLog};
use crate::pipeline::System;
use crate::world::{Component, Work, WorkKind};
use crate::Simulation;
use fes_core::io::{DotNetReader, DotNetWriter};

/// The first region where a new road can be built has one; the change and its work.
fn new_road(sim: &mut Simulation) -> (AppliedHistoryEvent, Work) {
    let ctx = sim.context_mut();
    let places = regions(ctx.services.get::<NodeTable>());
    let can = |region: &&Region| can_apply(ctx, HistoryKind::NewRoad, region);
    let at = places.iter().position(|r| can(&r)).unwrap();
    let event = HistoryEvent {
        kind: HistoryKind::NewRoad,
        region: at,
        node: places[at].city,
        turn: ctx.turn(),
    };
    let applied = apply(ctx, event, &places[at]).unwrap();
    let work = ctx.world.get::<TileWorks>().iter().last().unwrap().clone();
    (applied, work)
}

#[test]
fn a_new_road_is_laid_or_paved_between_its_places_at_once() {
    let mut kinds = Vec::new();
    for seed in 0..6 {
        let mut sim = tile_sim(seed);
        if seed % 2 == 0 {
            open_the_roads(&mut sim);
        }
        let before = coins(sim.context());
        let start = sim.world().get::<TileRoads>().clone();
        let (applied, work) = new_road(&mut sim);
        let [road] = &applied.roads[..] else {
            panic!("one road");
        };
        assert_eq!(
            (road.from, road.to, &road.gain),
            (work.from, work.to, &RoadGain::Tiles(work.tiles.clone()))
        );
        let services = &sim.context().services;
        let nation = services
            .get::<NodeBanks>()
            .nation_of(services.get(), road.from);
        assert!(work.finished);
        assert_eq!(work.holder, WorkHolder::Nation(nation));
        let now = sim.world().get::<TileRoads>();
        for &tile in &work.tiles {
            assert!(now.grade(tile as usize) > start.grade(tile as usize));
        }
        assert_eq!(coins(sim.context()), before);
        validate(sim.context()).unwrap();
        kinds.push(work.kind);
    }
    assert!(kinds.contains(&WorkKind::Road) && kinds.contains(&WorkKind::Paving));
}

#[test]
fn a_new_road_on_tiles_is_saved_by_its_tiles_and_builds_the_tables() {
    let mut sim = tile_sim(2);
    open_the_roads(&mut sim);
    let mut tables = crate::agents::tile_works::TileWorksSystem;
    tables.execute(sim.context_mut()).unwrap();
    let route = |sim: &Simulation, ends: (i32, i32)| {
        let routes = sim.context().services.get::<RouteTable>();
        let r = routes.between(ends.0, ends.1, Way::Land).unwrap();
        (routes.travel_turns[r], routes.cost_per_unit[r])
    };
    let open = sim.context().services.get::<RouteTable>().clone();
    let (applied, work) = new_road(&mut sim);
    let old = open.between(work.from, work.to, Way::Land).unwrap();
    tables.execute(sim.context_mut()).unwrap();
    let (weeks, charge) = route(&sim, (work.from, work.to));
    assert!(weeks <= open.travel_turns[old] && charge < open.cost_per_unit[old]);

    let mut log = HistoryLog::new(vec![applied.event]);
    log.applied.push(applied);
    let mut w = DotNetWriter::new(Vec::new());
    log.write(&mut w);
    let mut bytes = w.into_inner();
    let mut read = HistoryLog::default();
    read.read(&mut DotNetReader::new(&bytes), 2).unwrap();
    bytes.push(0);
    let more = HistoryLog::default().read(&mut DotNetReader::new(&bytes), 2);
    assert!(more.is_err());
    assert_eq!(read, log);
    assert!(!read.reads_version(1));
    sim.context_mut().world.add(log).unwrap();
    restore_roads(sim.context_mut()).unwrap();
    let log = sim.context_mut().world.get_mut::<HistoryLog>();
    log.applied[0].roads[0].gain = RoadGain::Tiles(vec![u32::MAX]);
    assert!(restore_roads(sim.context_mut()).is_err());
}

#[test]
fn a_way_with_a_road_work_under_way_gets_no_new_road() {
    let mut sim = tile_sim(2);
    open_the_roads(&mut sim);
    let ctx = sim.context_mut();
    let places = regions(ctx.services.get::<NodeTable>());
    let open = |ctx: &SimContext| -> Vec<usize> {
        places
            .iter()
            .flat_map(|region| roads(ctx, region))
            .collect()
    };
    let way = open(ctx)[0];
    let plan = road_plan(ctx, way).unwrap();
    let ground = TileGround::of(&ctx.services).unwrap();
    let routes = ctx.services.get::<RouteTable>();
    let ends = (routes.from[way], routes.to[way]);
    let work = ground.work(plan.kind, plan.tiles, WorkHolder::Player, ends, 9);
    ctx.world.get_mut::<TileWorks>().begin(work);
    assert!(!open(ctx).contains(&way));
}
