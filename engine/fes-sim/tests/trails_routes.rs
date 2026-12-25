//! Trails in the route table (hex trails, spec 5.3 and 7): ids, both ways, and who skips them.
use crate::common;
use common::trails::{node, route, routes, NoTiles, TrailMap, EAST, WEST};
use common::{build, build_written_roads, written_roads_config};
use fes_core::RouteTerrain;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::start::history::{apply_due, plan, HistoryEvent, HistoryKind, HistoryLog};
use fes_sim::commands::places::BuildRoad;
use fes_sim::views::trip_quote;
use fes_sim::world::{
    build_routes, compute_trails, NodeTable, RoadDistances, RoadState, TrailPaths,
};
use fes_sim::{Command, CommandResult, RejectCode, Simulation};
use std::sync::Arc;

fn paths(sim: &Simulation) -> &TrailPaths {
    sim.context().services.get::<TrailPaths>()
}

fn data_routes(sim: &Simulation) -> usize {
    sim.context().services.map.routes.len()
}

#[test]
fn data_routes_keep_their_ids_and_trails_follow() {
    let with = build_written_roads(&[]);
    let without = build(&NoTiles(written_roads_config(&[])), 42);
    let (table, old) = (routes(&with), routes(&without));
    let count = data_routes(&with);
    assert_eq!(old.count(), count);
    assert_eq!(table.from[..count], old.from);
    assert_eq!(table.to[..count], old.to);
    assert_eq!(table.travel_turns[..count], old.travel_turns);
    assert_eq!(table.cost_per_unit[..count], old.cost_per_unit);
    assert_eq!(table.base_fee[..count], old.base_fee);
    assert_eq!(table.terrain[..count], old.terrain);
    assert_eq!(paths(&with).first_route, count);
    assert_eq!(table.count(), count + 2 * paths(&with).tiles.len());
    assert!(table.count() > count);
    for r in 0..table.count() {
        assert_eq!(table.is_trail(r), r >= count);
    }
}

#[test]
fn both_directions_exist_with_equal_turns_and_charge() {
    let sim = build_written_roads(&[]);
    let table = routes(&sim);
    let first = paths(&sim).first_route;
    for k in 0..paths(&sim).tiles.len() {
        let (out, back) = (first + 2 * k, first + 2 * k + 1);
        assert!(table.from[out] < table.to[out]);
        assert_eq!(
            (table.from[out], table.to[out]),
            (table.to[back], table.from[back])
        );
        assert_eq!(table.travel_turns[out], table.travel_turns[back]);
        assert_eq!(table.cost_per_unit[out], table.cost_per_unit[back]);
        for r in [out, back] {
            assert_eq!(table.base_fee[r], 0);
            assert_eq!(table.terrain[r], RouteTerrain::Trail as u8);
            let from = table.from[r] as usize;
            let start = table.out_start[from] as usize;
            let outgoing = &table.route_index[start..start + table.out_count[from] as usize];
            assert!(outgoing.contains(&(r as i32)));
        }
    }
}

#[test]
fn the_small_map_has_the_one_trail() {
    let sim = TrailMap::new(&[]).build();
    let table = routes(&sim);
    assert_eq!(table.count(), data_routes(&sim) + 2);
    let r = route(&sim, WEST, EAST);
    assert_eq!((table.travel_turns[r], table.cost_per_unit[r]), (1, 300));
    assert_eq!(paths(&sim).tiles[0].len(), 4);
}

/// The terrain of trails counts once, in `compute_trails`, and both ways get its answer as it is.
#[test]
fn the_terrain_of_a_trail_counts_once_in_the_table() {
    for (permille, charge) in [(2000, 1_600), (333, 267)] {
        let cost = format!("terrain.trail.cost_permille,{permille}");
        let rows = [
            "terrain.trail.extra_turns,1",
            "trail.min_cost_per_unit,0",
            &cost,
        ];
        let sim = TrailMap::new(&rows).steps(8).build();
        let (table, services) = (routes(&sim), &sim.context().services);
        let config = &services.database.config;
        let nodes = services.get::<NodeTable>();
        let first = paths(&sim).first_route;
        let joined =
            |a, b| (0..first).any(|r| [(a, b), (b, a)].contains(&(table.from[r], table.to[r])));
        let tiles = services.map.tiles.as_ref().unwrap();
        let once = compute_trails(tiles, nodes, config, &joined, Some((1, 2))).unwrap();
        let [trail] = &once[..] else {
            panic!("{} trails", once.len());
        };
        assert_eq!((trail.travel_turns, trail.cost_per_unit), (3, charge));
        for (r, ends) in [(first, (trail.a, trail.b)), (first + 1, (trail.b, trail.a))] {
            assert_eq!((table.from[r], table.to[r]), ends);
            assert_eq!(table.travel_turns[r], trail.travel_turns, "{permille}");
            assert_eq!(table.cost_per_unit[r], trail.cost_per_unit, "{permille}");
        }
    }
}

/// Roads almost free by their terrain, or free in the data, still leave trails a floor.
#[test]
fn free_roads_leave_trails_a_floor() {
    let floor = "trail.min_cost_per_unit,10000";
    let own = "terrain.trail.cost_permille,1";
    let sim = TrailMap::new(&["terrain.road.cost_permille,1", floor, own]).build();
    let table = routes(&sim);
    let trail = route(&sim, WEST, EAST);
    assert!(table
        .cost_per_unit
        .iter()
        .chain(&table.base_fee[..trail])
        .all(|&c| c > 0));
    assert_eq!(
        table.cost_per_unit[trail], 500,
        "ten times 100 over 2 turns"
    );
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    let charge = |free: &[usize]| {
        let mut map = (*services.map).clone();
        for &r in free {
            map.routes[r].cost_per_unit = 0;
        }
        let (table, _) = build_routes(&map, nodes, &services.database.config).unwrap();
        table.cost_per_unit[trail]
    };
    // Routes 2 and 3 are the highway; without its charge the village roads are the cheapest.
    assert_eq!(charge(&[2, 3]), 1_000);
    assert_eq!(charge(&[0, 1, 2, 3, 4, 5]), 100, "no road with a charge");
}

#[test]
fn a_data_set_without_tiles_has_no_trail_and_the_old_route_count() {
    let sim = TrailMap::new(&[]).without_tiles().build();
    assert_eq!(routes(&sim).count(), data_routes(&sim));
    assert!(paths(&sim).tiles.is_empty());
    let off = TrailMap::new(&["trail.max_per_place,0"]).build();
    assert_eq!(routes(&off).count(), data_routes(&off));
}

#[test]
fn road_distances_reach_over_a_trail() {
    let sim = TrailMap::new(&[]).build();
    let r = route(&sim, WEST, EAST);
    let reach = sim.context().services.get::<RoadDistances>();
    let (from, to) = (node(&sim, WEST), node(&sim, EAST));
    assert_eq!(reach.turns(from, to), Some(routes(&sim).travel_turns[r]));
}

/// A world still in its prehistory with one `NewRoad` event due now in the first region.
fn new_road_due(mut sim: Simulation) -> Simulation {
    let city =
        fes_sim::agents::start::demand::regions(sim.context().services.get::<NodeTable>())[0].city;
    let turn = sim.turn();
    let ctx = sim.context_mut();
    Arc::make_mut(&mut ctx.services.database)
        .config
        .world_prehistory_weeks = 104;
    let event = HistoryEvent {
        kind: HistoryKind::NewRoad,
        region: 0,
        node: city,
        turn,
    };
    ctx.world.add(HistoryLog::new(vec![event])).unwrap();
    sim
}

#[test]
fn new_road_never_picks_a_trail() {
    // The trail is the first region's only route longer than a week, once the highway is short.
    let mut sim = new_road_due(TrailMap::new(&[]).steps(6).build());
    let trail = route(&sim, WEST, EAST);
    let table = sim
        .context_mut()
        .services
        .get_mut::<fes_sim::world::RouteTable>();
    assert_eq!(table.travel_turns[trail], 2);
    for r in 0..trail {
        table.travel_turns[r] = 1;
    }
    let before = routes(&sim).clone();
    apply_due(sim.context_mut()).unwrap();
    assert!(sim.world().get::<HistoryLog>().applied().is_empty());
    assert_eq!(*routes(&sim), before);
}

#[test]
fn build_road_on_a_trail_is_refused() {
    let mut sim = TrailMap::new(&[]).build();
    let (from, to) = (node(&sim, WEST), node(&sim, EAST));
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = from;
    player.coins.fill(1_000_000);
    let road = BuildRoad { destination: to };
    let CommandResult::Rejected(reason) = road.validate(sim.context()) else {
        panic!("a trail was paved");
    };
    assert_eq!(reason.code, RejectCode::Other);
    assert_eq!(reason.text, "A trail cannot be paved.");
}

#[test]
fn history_region_adjacency_ignores_trails() {
    let events = |source: &dyn fes_data::DataSource| {
        let mut sim = build(source, 1);
        Arc::make_mut(&mut sim.context_mut().services.database)
            .config
            .world_prehistory_weeks = 52;
        plan(sim.context()).unwrap()
    };
    let with = events(&written_roads_config(&[]));
    assert!(!with.events().is_empty());
    assert_eq!(with, events(&NoTiles(written_roads_config(&[]))));
}

#[test]
fn trip_quote_view_works_on_a_trail() {
    let mut sim = TrailMap::new(&[]).steps(6).build();
    let (from, to) = (node(&sim, WEST), node(&sim, EAST));
    sim.context_mut().world.get_mut::<PlayerState>().node = from;
    let quote = trip_quote(&sim, to, None, false, false).unwrap();
    assert_eq!((quote.base_weeks, quote.weeks), (2, 2));
}

#[test]
fn restore_roads_rebuilds_the_same_trails() {
    let mut sim = new_road_due(build_written_roads(&[]));
    apply_due(sim.context_mut()).unwrap();
    assert!(!sim.world().get::<HistoryLog>().applied().is_empty());
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert!(!paths(&sim).tiles.is_empty());
    assert_eq!(routes(&sim), routes(&loaded));
    assert_eq!(paths(&sim), paths(&loaded));
}

#[test]
fn a_save_of_other_tiles_is_refused() {
    let maps = || {
        [
            TrailMap::new(&[]),
            TrailMap::new(&[]).steps(5),
            TrailMap::new(&[]).without_tiles(),
        ]
        .map(TrailMap::build)
    };
    let saved = maps().map(|sim| sim.save());
    for (i, sim) in maps().iter().enumerate() {
        let services = &sim.context().services;
        for (k, save) in saved.iter().enumerate() {
            let (db, map) = (&services.database, &services.map);
            match Simulation::load((**db).clone(), (**map).clone(), save) {
                Ok(_) => assert_eq!(i, k),
                Err(error) => {
                    assert_ne!(i, k, "{error}");
                    assert!(error.to_string().contains("data hash"), "{error}");
                }
            }
        }
    }
}

#[test]
fn road_state_covers_trail_routes_with_defaults() {
    let sim = TrailMap::new(&[]).build();
    let roads = sim.world().get::<RoadState>();
    let trail = route(&sim, WEST, EAST);
    assert_eq!(roads.condition.len(), routes(&sim).count());
    assert!(!roads.is_paved(trail));
    let unowned = RoadState::with_routes(1);
    assert_eq!(roads.owner[trail], unowned.owner[0]);
    assert_eq!(roads.build_done_turn[trail], unowned.build_done_turn[0]);
    common::assert_saved_and_loaded(&sim);
}
