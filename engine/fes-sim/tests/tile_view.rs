//! The map view of a tile file with holders and roads (tile territory, spec 7.11).
use crate::common;

use common::land::{node, tiles, LandMap, EAST, WEST};
use fes_data::{RoadGrade, TileTerrain};
use fes_sim::views::{map, map_tiles, MapLandView, MapWorkHolder, MapWorkView};
use fes_sim::world::{
    RouteTable, TileCosts, TileGround, TileHolders, TileRoads, TileWorks, WorkDuty, WorkHolder,
    WorkKind, WorkLoss,
};
use fes_sim::Simulation;

fn land(sim: &Simulation) -> MapLandView {
    map_tiles(sim.context()).expect("tiles").land.expect("land")
}

#[test]
fn the_view_shows_holders_roads_flows_and_shores() {
    let sim = LandMap::new(&[]).build();
    let (view, file) = (land(&sim), tiles(&sim));
    let size = file.terrain.len();
    let holders = sim.context().services.get::<TileHolders>();
    let expected: Vec<i32> = (0..size).map(|tile| holders.of(tile)).collect();
    assert_eq!(view.holder, expected);
    let held = |key: &str| view.holder.contains(&node(&sim, key));
    assert!(held("x_n1_r1") && held("x_n1") && held("x_n2_r1") && view.holder.contains(&-1));
    let land = file.land.as_ref().unwrap();
    let grades: Vec<u8> = land.road.iter().map(|&grade| grade as u8).collect();
    assert_eq!(view.road, grades);
    assert!([0, 1, 2].iter().all(|grade| view.road.contains(grade)));
    for (tile, &way) in view.flow.iter().enumerate() {
        assert_eq!(way >= 0, file.river[tile]);
        assert_eq!(u8::try_from(way).ok(), land.flow[tile]);
    }
    assert_eq!(view.shore, land.shore);
    let node_view = map_tiles(sim.context()).unwrap().node;
    for port in [WEST, EAST] {
        let tile = node_view.iter().position(|&n| n == node(&sim, port));
        assert!(view.shore[tile.unwrap()]);
    }
}

#[test]
fn the_view_shows_the_road_as_it_stands_now() {
    let mut sim = LandMap::new(&[]).build();
    let before = land(&sim);
    let open = |&grade: &u8| grade == RoadGrade::None as u8;
    let tile = before.road.iter().position(open).unwrap();
    let roads = sim.context_mut().world.get_mut::<TileRoads>();
    roads.set_grade(tile, RoadGrade::Highway);
    let after = land(&sim);
    assert_eq!(after.road[tile], RoadGrade::Highway as u8);
    let mut same = after;
    same.road[tile] = before.road[tile];
    same.paving[tile] = before.paving[tile];
    assert_eq!(same, before);
}

#[test]
fn the_view_shows_the_works_and_the_paving() {
    let mut sim = LandMap::new(&[]).build();
    let (kingdom, port) = (node(&sim, "x_n1"), node(&sim, WEST));
    let [west, middle] = ["x_n1_r1", "x_n1_r2"].map(|key| node(&sim, key));
    let view = land(&sim);
    let paved = |tile: usize| view.road[tile] == RoadGrade::Paved as u8;
    let stretch: Vec<usize> = (0..view.road.len()).filter(|&t| paved(t)).collect();
    for (tile, &paving) in view.paving.iter().enumerate() {
        assert_eq!(paving, if paved(tile) { 4 } else { 0 });
    }
    // The paving of the map file joins no two settlements.
    let of_map = MapWorkView {
        kind: WorkKind::Paving as u8,
        tiles: stretch.iter().map(|&tile| tile as i32).collect(),
        granted_by: vec![middle],
        holder: MapWorkHolder::Nobody,
        duty: WorkDuty::Upkeep,
        term: None,
        lost_when: WorkLoss::PavingGone,
        finished: true,
        finished_by: -1,
        level: 0,
        condition: 1_000,
    };
    assert_eq!(view.works, std::slice::from_ref(&of_map));

    let ctx = sim.context_mut();
    let ground = TileGround::of(&ctx.services).unwrap();
    let ends = (port, port);
    let road = ground.work(WorkKind::Road, vec![18, 19], WorkHolder::Player, ends, 9);
    let mut mine = ground.work(WorkKind::Mine, vec![18], WorkHolder::Nation(0), ends, 5);
    mine.finished = true;
    let works = ctx.world.get_mut::<TileWorks>();
    works.begin(road);
    works.begin(mine);
    ctx.world.get_mut::<TileRoads>().set_paving(stretch[0], 3);
    let road = MapWorkView {
        kind: WorkKind::Road as u8,
        tiles: vec![18, 19],
        granted_by: vec![west, kingdom],
        holder: MapWorkHolder::Player,
        duty: WorkDuty::None,
        term: None,
        lost_when: WorkLoss::Never,
        finished: false,
        finished_by: 9,
        level: 0,
        condition: 1_000,
    };
    let mine = MapWorkView {
        kind: WorkKind::Mine as u8,
        tiles: vec![18],
        granted_by: vec![west],
        holder: MapWorkHolder::Nation(kingdom),
        duty: WorkDuty::None,
        term: None,
        lost_when: WorkLoss::Never,
        finished: true,
        finished_by: 5,
        level: 0,
        condition: 1_000,
    };
    let view = land(&sim);
    assert_eq!(view.works, [of_map, road, mine]);
    assert_eq!(view.paving[stretch[0]], 3);
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_string(&view).unwrap();
        assert_eq!(serde_json::from_str::<MapLandView>(&json).unwrap(), view);
    }
}

/// The roads join the road tiles of one row; they follow the count of the roads, as the steps do.
#[test]
fn the_view_shows_which_neighbours_a_road_joins() {
    let mut sim = LandMap::new(&[]).build();
    let (view, file) = (land(&sim), tiles(&sim));
    for (tile, &mask) in view.road_joins.iter().enumerate() {
        for way in 0..6 {
            let beside = file.neighbour(tile, way);
            let both = beside.is_some_and(|b| view.road[tile] > 0 && view.road[b] > 0);
            assert_eq!(mask >> way & 1 == 1, both, "tile {tile}, direction {way}");
            if let Some(beside) = beside.filter(|_| both) {
                assert_ne!(view.road_joins[beside], 0);
            }
        }
        assert_eq!(mask >> 6, 0);
    }
    let ends = view.road_joins.iter().filter(|mask| mask.count_ones() == 1);
    assert_eq!(ends.count(), 2, "a road from west to east");
    // A tile that lost its road joins as the steps count it, until the roads are counted again.
    let cut = view.road_joins.iter().position(|m| m.count_ones() == 2);
    let cut = cut.unwrap();
    let roads = sim.context_mut().world.get_mut::<TileRoads>();
    roads.set_grade(cut, RoadGrade::None);
    assert_eq!(land(&sim).road[cut], 0);
    assert_eq!(land(&sim).road_joins, view.road_joins);
    sim.step().unwrap();
    assert_eq!(land(&sim).road_joins[cut], 0);
}

#[test]
fn water_that_touches_is_one_body() {
    let sim = LandMap::new(&[]).build();
    let (view, file) = (land(&sim), tiles(&sim));
    for (tile, &body) in view.water.iter().enumerate() {
        assert_eq!(body >= 0, file.terrain[tile] == TileTerrain::Water);
        let wet = file.neighbours(tile).filter(|&t| view.water[t] >= 0);
        assert!(body < 0 || { wet }.all(|t| view.water[t] == body));
    }
    // The land parts the water of the west from that of the east.
    let last = file.cols as usize - 1;
    assert_eq!((view.water[0], view.water[last]), (0, 1));
    assert_eq!(view.water.iter().max(), Some(&1));
}

#[test]
fn a_route_over_land_shows_every_tile_and_one_over_water_none() {
    let sim = LandMap::new(&[]).build();
    let (ctx, file) = (sim.context(), tiles(&sim));
    let (routes, costs) = (
        ctx.services.get::<RouteTable>(),
        ctx.services.get::<TileCosts>(),
    );
    let node_on = map_tiles(ctx).unwrap().node;
    let (mut land, mut water) = (0, 0);
    for (r, route) in map(ctx).routes.iter().enumerate() {
        let on = |&[q, row]: &[i32; 2]| file.index(q, row).unwrap() as u32;
        let way: Vec<u32> = route.tiles.iter().map(on).collect();
        if routes.entry(r).is_none() {
            assert!(way.is_empty() && matches!(route.terrain, 2 | 3));
            water += 1;
            continue;
        }
        let ends = [way[0], way[way.len() - 1]].map(|tile| node_on[tile as usize]);
        assert_eq!(ends, [route.from, route.to]);
        for step in way.windows(2) {
            let mut near = file.neighbours(step[0] as usize);
            assert!(near.any(|tile| tile == step[1] as usize));
        }
        assert_eq!(costs.way(&way).unwrap().weeks(), route.turns);
        land += 1;
    }
    assert!(land > 0 && water > 0);
}

#[test]
fn a_set_without_the_columns_has_todays_view() {
    let sim = LandMap::new(&[]).without_columns();
    // A file without the columns leaves the land routes to the routes file.
    let view = map_tiles(sim.build().context()).expect("tiles");
    assert_eq!(view.land, None);
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_value(&view).unwrap();
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["cols", "node", "river", "rows", "terrain", "wrap"]);
        assert_eq!(
            serde_json::from_value::<fes_sim::views::MapTilesView>(json).unwrap(),
            view
        );
    }
}
