//! Trails on hand-built and random tile maps (hex trails, spec 5.2 to 5.4).
use super::*;
use crate::world::build_nodes;
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{Climate, DetRandom, Fx, Hemisphere, RouteTerrain};
use fes_data::database::GameDatabase;
use fes_data::map::{MapNodeDef, MOST_ROUTE_CHARGE, MOST_ROUTE_TURNS};
use fes_data::money::LEAST_TRAIL_CHARGE;
use fes_data::{FileDataSource, MapDef, TileTerrain};
use std::collections::BTreeMap;

type Reaches = Vec<Option<(i64, i64)>>;

/// A tile map with its nodes: the villages `1`-`9` of one continent, `A`-`D` of another, and the
/// region node `R` of the first.
struct World {
    tiles: TileMap,
    nodes: NodeTable,
    config: SimulationConfig,
    direct: Vec<(i32, i32)>,
    road: Option<(i32, i32)>,
}

fn node(key: &str, level: WorldLevel, parent: &str) -> MapNodeDef {
    let is_continent = level == WorldLevel::Continent;
    MapNodeDef {
        key: key.into(),
        name: String::new(),
        level,
        parent_key: parent.into(),
        core_key: String::new(),
        tags: Vec::new(),
        tariff_permille: -1,
        specialty_surcharge_permille: -1,
        international_bank: false,
        danger_permille: -1,
        port: false,
        population: -1,
        climate: is_continent.then_some(Climate::Temperate),
        hemisphere: is_continent.then_some(Hemisphere::North),
    }
}

fn terrain_of(c: char) -> TileTerrain {
    match c {
        'a' => TileTerrain::Pasture,
        'f' => TileTerrain::Forest,
        'h' => TileTerrain::Hills,
        'm' => TileTerrain::Mountain,
        'c' => TileTerrain::Coast,
        '~' => TileTerrain::Water,
        _ => TileTerrain::Plains,
    }
}

/// One letter a tile, `p` plains; a place stands on plains. Row `r` is shifted east by half a tile
/// when `r` is odd. No wrap.
fn grid(rows: &[&str]) -> World {
    let letters: Vec<char> = rows.iter().flat_map(|row| row.chars()).collect();
    let is_node = |c: &char| c.is_ascii_digit() || c.is_ascii_uppercase();
    let mut map = MapDef::default();
    for (continent, nation, region) in [("w", "wn", "R"), ("x", "xn", "xr")] {
        map.nodes.push(node(continent, WorldLevel::Continent, ""));
        map.nodes.push(node(nation, WorldLevel::Nation, continent));
        map.nodes.push(node(region, WorldLevel::Region, nation));
    }
    for c in letters.iter().filter(|&c| is_node(c) && *c != 'R') {
        let region = if c.is_ascii_digit() { "R" } else { "xr" };
        map.nodes
            .push(node(&c.to_string(), WorldLevel::Village, region));
    }
    let config = SimulationConfig::load(None).unwrap();
    World {
        tiles: TileMap {
            cols: rows[0].len() as i32,
            rows: rows.len() as i32,
            wrap: false,
            terrain: letters.iter().map(|&c| terrain_of(c)).collect(),
            river: vec![false; letters.len()],
            node_key: letters
                .iter()
                .map(|c| is_node(c).then(|| c.to_string()))
                .collect(),
            land: None,
        },
        nodes: build_nodes(&map, &config).unwrap(),
        config,
        direct: Vec::new(),
        road: Some((100, 1)),
    }
}

impl World {
    fn id(&self, key: char) -> i32 {
        self.nodes.try_find(&key.to_string()).unwrap().0
    }

    fn trails(&self) -> Vec<Trail> {
        let direct = |a, b| self.direct.contains(&(a, b)) || self.direct.contains(&(b, a));
        compute_trails(&self.tiles, &self.nodes, &self.config, &direct, self.road).unwrap()
    }

    fn trail(&self, a: char, b: char) -> Option<Trail> {
        let ends = (self.id(a), self.id(b));
        self.trails().into_iter().find(|t| (t.a, t.b) == ends)
    }
}

#[test]
fn two_villages_on_plains_three_tiles_apart() {
    let world = grid(&["1pp2"]);
    let trail = world.trail('1', '2').expect("a trail");
    assert_eq!((trail.travel_turns, trail.cost_per_unit), (1, 300));
    assert_eq!(trail.tiles, [0, 1, 2, 3]);
    assert_eq!(world.trails().len(), 1);
}

#[test]
fn a_step_costs_the_mean_of_its_two_tiles() {
    // Doubled: 250+400, 400+1000, 1000+250 = 3300, so 1650 permille and 2 turns; charge
    // (100+200 + 200+400 + 400+100) / 2 = 700.
    let trail = grid(&["1fm2"]).trail('1', '2').unwrap();
    assert_eq!((trail.travel_turns, trail.cost_per_unit), (2, 700));
}

#[test]
fn a_river_adds_its_time_once_to_its_tile() {
    let mut world = grid(&["1pppp2"]);
    // Five steps of 250 are 1250; the river tile is entered and left: 250 more.
    assert_eq!(world.trail('1', '2').unwrap().travel_turns, 2);
    world.config.trail_river_time_permille = 751;
    assert_eq!(world.trail('1', '2').unwrap().travel_turns, 2);
    world.tiles.river[2] = true;
    assert_eq!(world.trail('1', '2').unwrap().travel_turns, 3);
}

#[test]
fn water_is_never_crossed() {
    let trail = grid(&["1~2", "ppp"]).trail('1', '2').unwrap();
    assert_eq!(trail.tiles, [0, 3, 4, 2]);
    assert_eq!(grid(&["1~2", "~~~"]).trails(), []);
}

#[test]
fn mountain_costs_more_than_going_round() {
    let trail = grid(&["1m2", "ppp"]).trail('1', '2').unwrap();
    assert_eq!(trail.tiles, [0, 3, 4, 2]);
}

#[test]
fn the_wrap_joins_east_and_west() {
    let mut world = grid(&["1pppp2"]);
    assert_eq!(world.trail('1', '2').unwrap().tiles.len(), 6);
    world.tiles.wrap = true;
    assert_eq!(world.trail('1', '2').unwrap().tiles, [0, 5]);
}

#[test]
fn no_trail_where_a_direct_route_exists() {
    let mut world = grid(&["1p2"]);
    assert_eq!(world.trails().len(), 1);
    world.direct = vec![(world.id('2'), world.id('1'))];
    assert_eq!(world.trails(), []);
}

#[test]
fn no_trail_across_continents() {
    assert_eq!(grid(&["1pA"]).trails(), []);
    assert_eq!(grid(&["ApB"]).trails().len(), 1);
}

#[test]
fn no_trail_longer_than_max_turns() {
    let line = |plains: usize| grid(&[&format!("1{}2", "p".repeat(plains))]);
    // Twelve steps of 250 are exactly three turns.
    assert_eq!(line(11).trail('1', '2').unwrap().travel_turns, 3);
    assert_eq!(line(12).trails(), []);
    let mut world = line(12);
    world.config.trail_max_turns = 4;
    assert_eq!(world.trail('1', '2').unwrap().travel_turns, 4);
}

#[test]
fn the_terrain_values_of_trails_count_before_the_limits() {
    let trail = RouteTerrain::Trail as usize;
    let brief = |world: &World| {
        let t = world.trail('1', '2')?;
        Some((t.travel_turns, t.cost_per_unit))
    };
    let mut world = grid(&["1pp2"]);
    world.config.terrain_extra_turns[trail] = 2;
    // Three turns: the floor of 150 a turn is above the charge of 300.
    assert_eq!(brief(&world), Some((3, 450)));
    world.config.terrain_extra_turns[trail] = 3;
    assert_eq!(brief(&world), None, "longer than trail.max_turns");
    let mut world = grid(&["1pp2"]);
    world.config.terrain_cost_multiplier[trail] = Fx::from_ratio(1, 2);
    assert_eq!(brief(&world), Some((1, 150)), "half of 300");
    world.config.terrain_cost_multiplier[trail] = Fx::from_permille(1);
    assert_eq!(brief(&world), Some((1, 150)), "the floor");
    world.config.terrain_cost_multiplier[trail] = Fx::from_int(4);
    assert_eq!(brief(&world), Some((1, 1_200)));
    world.config.terrain_cost_multiplier[trail] = Fx::ZERO;
    assert_eq!(brief(&world), Some((1, 150)), "the floor again");
    world.road = None;
    assert_eq!(brief(&world), Some((1, 100)), "never free");
}

#[test]
fn a_charge_past_the_bound_is_refused_not_cut() {
    let charge = |charge: i32, road: (i32, i32), share: i32| {
        let mut world = grid(&["12"]);
        world.road = Some(road);
        world.config.trail_tile_charge = [charge; 7];
        world.config.trail_min_cost_per_unit_permille = share;
        let trails = compute_trails(
            &world.tiles,
            &world.nodes,
            &world.config,
            &|_, _| false,
            world.road,
        );
        trails.map(|t| t[0].cost_per_unit)
    };
    assert_eq!(charge(MOST_ROUTE_CHARGE, (1, 1), 0), Ok(MOST_ROUTE_CHARGE));
    assert_eq!(charge(1, (1_000, 1), 1_000_000), Ok(MOST_ROUTE_CHARGE));
    for (own, road, share) in [
        (MOST_ROUTE_CHARGE + 1, (1, 1), 0),
        (i32::MAX, (1, 1), 0),
        (1, (1_001, 1), 1_000_000),
        (1, (MOST_ROUTE_CHARGE, 1), i32::MAX),
    ] {
        let refused = charge(own, road, share).unwrap_err().to_string();
        assert!(refused.contains("Trail 1->2"), "{refused}");
    }
}

/// The config reader allows no such limit; a config made by hand may.
#[test]
fn turns_past_the_bound_are_refused_not_cut() {
    let turns = |extra: i32| {
        let mut world = grid(&["12"]);
        world.config.trail_max_turns = i32::MAX;
        world.config.terrain_extra_turns[RouteTerrain::Trail as usize] = extra;
        let direct = |_, _| false;
        let trails = compute_trails(&world.tiles, &world.nodes, &world.config, &direct, None);
        trails.map(|t| t[0].travel_turns)
    };
    assert_eq!(turns(MOST_ROUTE_TURNS - 1), Ok(MOST_ROUTE_TURNS));
    let refused = turns(MOST_ROUTE_TURNS).unwrap_err().to_string();
    assert!(refused.contains("Trail 1->2: travel_turns"), "{refused}");
}

#[test]
fn each_place_keeps_its_cheapest_and_both_ends_must_agree() {
    // Place 1 in the middle of six; every place of the ring also touches two others of it.
    let world = grid(&["p23", "415", "p67"]);
    let hub = world.id('1');
    let ends = |world: &World| -> Vec<i32> {
        let far = |t: &Trail| (t.a == hub).then_some(t.b);
        world.trails().iter().filter_map(far).collect()
    };
    let ids: Vec<i32> = "2345".chars().map(|c| world.id(c)).collect();
    assert_eq!(ends(&world), ids, "ties go to the lower node index");
    for key in ['6', '7'] {
        let ways = world.trails().len();
        assert!(ways > 4 && world.trail('1', key).is_none());
    }
    let mut world = world;
    world.config.trail_max_per_place = 6;
    assert_eq!(ends(&world).len(), 6);
    world.config.trail_max_per_place = 0;
    assert_eq!(world.trails(), []);
}

#[test]
fn region_nodes_are_not_trail_ends() {
    assert_eq!(grid(&["1R"]).trails(), []);
    let trail = grid(&["1R2"]).trail('1', '2').expect("over its tile");
    assert_eq!(trail.tiles, [0, 1, 2]);
}

#[test]
fn the_floor_makes_a_trail_dearer_than_the_cheapest_road() {
    let mut world = grid(&["12"]);
    let cost = |world: &World| world.trail('1', '2').unwrap().cost_per_unit;
    assert_eq!(cost(&world), 150, "one turn");
    world.road = None;
    assert_eq!(cost(&world), 100, "no road, no higher floor");
    // A road of 501 over 3 turns: 1.5 * 501 / 3 = 250.5, rounded up once.
    world.road = Some((501, 3));
    assert_eq!(cost(&world), 251);
    let mut long = grid(&["1mp2"]);
    long.config.trail_tile_charge = [100; 7];
    long.config.trail_max_turns = 8;
    assert_eq!(cost(&long), 300, "the path's own charge, two turns");
    long.config.trail_min_cost_per_unit_permille = 2500;
    assert_eq!(cost(&long), 500, "250 a turn for two turns");
}

#[test]
fn the_path_may_cross_a_third_places_tile() {
    // The land of 1 and 2 touches in the north row; straight over 3 is shorter.
    let world = grid(&["pppp", "132p"]);
    assert_eq!(world.trail('1', '2').unwrap().tiles, [4, 5, 6]);
}

/// A random map of at most 8 x 6 tiles with two to seven places.
fn random_world(rng: &mut DetRandom) -> World {
    let (cols, rows) = (rng.next_int_range(2, 9), rng.next_int_range(1, 7));
    let size = (cols * rows) as usize;
    let mut letters: Vec<char> = (0..size)
        .map(|_| ['p', 'a', 'f', 'h', 'm', 'c', '~', '~'][rng.next_int(8) as usize])
        .collect();
    for key in "123456A".chars().take(rng.next_int_range(2, 8) as usize) {
        let at = rng.next_int(size as i32) as usize;
        if !letters[at].is_ascii_digit() {
            letters[at] = key;
        }
    }
    let text: Vec<String> = letters
        .chunks(cols as usize)
        .map(|row| row.iter().collect())
        .collect();
    let mut world = grid(&text.iter().map(String::as_str).collect::<Vec<_>>());
    world.tiles.wrap = rng.next_int(2) == 0;
    for river in &mut world.tiles.river {
        *river = rng.next_int(5) == 0;
    }
    world.config.trail_max_turns = rng.next_int_range(1, 9);
    world.config.trail_max_per_place = rng.next_int_range(1, 6);
    let villages = world.nodes.level_start(WorldLevel::Village);
    let count = world.nodes.level_count(WorldLevel::Village);
    if count > 1 && rng.next_int(3) == 0 {
        world.direct = vec![if rng.next_int(2) == 0 {
            (villages, villages + 1)
        } else {
            (villages + 1, villages)
        }];
    }
    world.config.trail_min_cost_per_unit_permille = rng.next_int(4000);
    world.road = (rng.next_int(8) > 0).then(|| (100 * rng.next_int(9), rng.next_int_range(1, 5)));
    let trail = RouteTerrain::Trail as usize;
    world.config.terrain_extra_turns[trail] = rng.next_int(3);
    // Halves, so the test's own sums are exact.
    world.config.terrain_cost_multiplier[trail] =
        Fx::from_ratio(i64::from(rng.next_int_range(1, 6)), 2);
    world
}

/// `(time, charge)` of the cheapest way from `start` to every tile, in doubled units, by relaxing
/// every edge until nothing changes.
fn brute_force(world: &World, start: usize) -> Reaches {
    let (tiles, c) = (&world.tiles, &world.config);
    let value = |t: usize| {
        let ground = tiles.terrain[t] as usize;
        let river = i64::from(tiles.river[t]) * i64::from(c.trail_river_time_permille);
        (ground != 6).then(|| {
            (
                i64::from(c.trail_tile_time_permille[ground]) + river,
                i64::from(c.trail_tile_charge[ground]),
            )
        })
    };
    let mut best: Reaches = vec![None; tiles.terrain.len()];
    best[start] = Some((0, 0));
    let edges: Vec<(usize, usize)> = (0..best.len())
        .flat_map(|from| tiles.neighbours(from).map(move |to| (from, to)))
        .collect();
    let mut changed = true;
    while std::mem::take(&mut changed) {
        for &(from, to) in &edges {
            let (Some(at), Some(a), Some(b)) = (best[from], value(from), value(to)) else {
                continue;
            };
            let next = (at.0 + a.0 + b.0, at.1 + a.1 + b.1);
            if best[to].is_none_or(|old| next < old) {
                best[to] = Some(next);
                changed = true;
            }
        }
    }
    best
}

/// Place, its tile and its brute-force table.
fn reaches(world: &World) -> BTreeMap<i32, (usize, Reaches)> {
    let first = world.nodes.level_start(WorldLevel::Village);
    let keys = world.tiles.node_key.iter().enumerate();
    keys.filter_map(|(tile, key)| {
        let id = world.nodes.try_find(key.as_ref()?).unwrap().0;
        (id >= first).then(|| (id, (tile, brute_force(world, tile))))
    })
    .collect()
}

/// The least charge of a trail: the share of the config of the road's charge per turn, rounded up.
fn least_charge(world: &World, turns: i64) -> i64 {
    let Some((cost, road_turns)) = world.road else {
        return LEAST_TRAIL_CHARGE;
    };
    let share = i64::from(world.config.trail_min_cost_per_unit_permille);
    let (whole, by) = (
        share * i64::from(cost) * turns,
        1000 * i64::from(road_turns),
    );
    (LEAST_TRAIL_CHARGE..)
        .find(|least| least * by >= whole)
        .unwrap()
}

/// The whole rule of spec 5.3 and 5.4 written the slow way: `(a, b, turns, cost)`.
fn expected(world: &World) -> Vec<(i32, i32, i32, i32)> {
    let c = &world.config;
    let reach = reaches(world);
    let owner = |tile: usize| {
        let near = |(&id, (_, best)): (&i32, &(usize, Reaches))| best[tile].map(|r| (r, id));
        reach.iter().filter_map(near).min().map(|(_, id)| id)
    };
    let mut found = BTreeMap::new();
    for tile in 0..world.tiles.terrain.len() {
        for next in world.tiles.neighbours(tile) {
            let (Some(a), Some(b)) = (owner(tile), owner(next)) else {
                continue;
            };
            let nodes = &world.nodes;
            if a >= b
                || nodes.continent[a as usize] != nodes.continent[b as usize]
                || world.direct.contains(&(a, b))
                || world.direct.contains(&(b, a))
            {
                continue;
            }
            let (time, charge) = reach[&a].1[reach[&b].0].unwrap();
            let trail = RouteTerrain::Trail as usize;
            let turns = ((time + 1999) / 2000).max(1) + i64::from(c.terrain_extra_turns[trail]);
            if turns <= i64::from(c.trail_max_turns) {
                let halves = c.terrain_cost_multiplier[trail].raw() * 2 / Fx::ONE_RAW;
                let own = (charge * halves + 3) / 4;
                let cost = own.max(least_charge(world, turns));
                found.insert((a, b), (turns as i32, cost as i32));
            }
        }
    }
    let lists = |id: i32, other: i32| {
        let mut own: Vec<_> = found
            .iter()
            .filter(|((a, b), _)| *a == id || *b == id)
            .map(|(&(a, b), &(turns, cost))| (turns, cost, a + b - id))
            .collect();
        own.sort_unstable();
        own.truncate(c.trail_max_per_place as usize);
        own.iter().any(|&(_, _, far)| far == other)
    };
    found
        .iter()
        .filter(|((a, b), _)| lists(*a, *b) && lists(*b, *a))
        .map(|(&(a, b), &(turns, cost))| (a, b, turns, cost))
        .collect()
}

fn on_random_worlds(check: impl Fn(u64, &World, &[Trail])) {
    let mut total = 0;
    for case in 0..200 {
        let world = random_world(&mut DetRandom::new(case));
        let trails = world.trails();
        total += trails.len();
        check(case, &world, &trails);
    }
    assert!(total > 100, "only {total} trails in 200 maps");
}

#[test]
fn a_trail_equals_the_brute_force_cheapest_path() {
    on_random_worlds(|case, world, trails| {
        let brief: Vec<_> = trails
            .iter()
            .map(|t| (t.a, t.b, t.travel_turns, t.cost_per_unit))
            .collect();
        assert_eq!(brief, expected(world), "map {case}");
        let (reach, ground) = (reaches(world), Ground::new(&world.tiles, &world.config));
        for t in trails {
            let mut cost = WayCost::default();
            for step in t.tiles.windows(2) {
                cost += ground.step(step[0] as usize, step[1] as usize).unwrap();
            }
            let cost = (cost.half_permille(), cost.doubled_charge());
            assert_eq!(Some(cost), reach[&t.a].1[reach[&t.b].0], "map {case}");
        }
    });
}

#[test]
fn trails_are_the_same_on_a_second_run() {
    on_random_worlds(|case, world, trails| assert_eq!(world.trails(), trails, "map {case}"));
}

#[test]
fn no_place_exceeds_the_cap() {
    on_random_worlds(|case, world, trails| {
        for id in 0..world.nodes.count() as i32 {
            let ways = trails.iter().filter(|t| t.a == id || t.b == id).count();
            assert!(
                ways <= world.config.trail_max_per_place as usize,
                "map {case}"
            );
        }
    });
}

#[test]
fn every_tile_of_a_path_is_passable_and_adjacent_to_the_next() {
    on_random_worlds(|case, world, trails| {
        let tiles = &world.tiles;
        let key = |tile: u32| tiles.node_key[tile as usize].as_deref();
        for t in trails {
            assert!(t.a < t.b, "map {case}");
            assert_eq!(key(t.tiles[0]), Some(world.nodes.key_of(t.a)));
            assert_eq!(key(*t.tiles.last().unwrap()), Some(world.nodes.key_of(t.b)));
            for &tile in &t.tiles {
                assert_ne!(tiles.terrain[tile as usize], TileTerrain::Water);
            }
            for step in t.tiles.windows(2) {
                let mut near = tiles.neighbours(step[0] as usize);
                assert!(near.any(|n| n == step[1] as usize), "map {case}");
            }
        }
    });
}

/// The tiles with the owner of `tile` that are joined to it over tiles of the same owner.
fn joined(tiles: &TileMap, land: &[i32], tile: usize) -> Vec<bool> {
    let mut found = vec![false; land.len()];
    let mut queue = vec![tile];
    while let Some(at) = queue.pop() {
        if std::mem::replace(&mut found[at], true) {
            continue;
        }
        queue.extend(
            tiles
                .neighbours(at)
                .filter(|&next| land[next] == land[tile]),
        );
    }
    found
}

#[test]
fn the_land_of_a_place_is_connected() {
    on_random_worlds(|case, world, _| {
        let places = places(&world.tiles, &world.nodes);
        let land = Ground::new(&world.tiles, &world.config).land(&places);
        for &(id, tile) in &places {
            assert_eq!(land[tile], id);
            let owned = land.iter().map(|&owner| owner == id);
            let found = joined(&world.tiles, &land, tile);
            assert!(owned.eq(found), "map {case}, place {id}");
        }
    });
}

/// Prints the size of the trails of a shipped map for the build report (`--no-capture`).
fn shipped(name: &str, dir: std::path::PathBuf) {
    let source = FileDataSource::new(dir);
    let map = MapDef::load(&source).unwrap();
    let config = GameDatabase::load(&source).unwrap().config;
    let nodes = build_nodes(&map, &config).unwrap();
    let tiles = map.tiles.as_ref().unwrap();
    let id = |key: &str| nodes.try_find(key).unwrap().0;
    let roads: BTreeSet<(i32, i32)> = map
        .routes
        .iter()
        .flat_map(|r| [(&r.from_key, &r.to_key), (&r.to_key, &r.from_key)])
        .map(|(from, to)| (id(from), id(to)))
        .collect();
    let started = std::time::Instant::now();
    let direct = |a, b| roads.contains(&(a, b));
    let trails = compute_trails(tiles, &nodes, &config, &direct, Some((1, 1)));
    let took = started.elapsed();
    let trails = trails.unwrap();
    assert!(!trails.is_empty());
    let ends = places(tiles, &nodes);
    let ways = |trail: bool| {
        let count = |&(node, _): &(i32, usize)| {
            let roads = roads.iter().filter(|(from, _)| *from == node).count();
            let trails = trails.iter().filter(|t| t.a == node || t.b == node).count();
            assert!(trails <= config.trail_max_per_place as usize);
            roads + if trail { trails } else { 0 }
        };
        let counts: Vec<usize> = ends.iter().map(count).collect();
        (
            counts.iter().sum::<usize>() * 100 / counts.len(),
            counts.into_iter().max().unwrap(),
        )
    };
    for t in &trails {
        assert!((1..=config.trail_max_turns).contains(&t.travel_turns));
        assert!(t.cost_per_unit >= 2 && !direct(t.a, t.b));
        assert_eq!(nodes.continent[t.a as usize], nodes.continent[t.b as usize]);
    }
    let spread = |mut values: Vec<usize>| {
        values.sort_unstable();
        (values[0], values[values.len() / 2], *values.last().unwrap())
    };
    println!(
        "{name}: {} trails in {took:?}; ways out x100 (mean, most) {:?} -> {:?}; tiles {:?}; turns {:?}; charge {:?}",
        trails.len(),
        ways(false),
        ways(true),
        spread(trails.iter().map(|t| t.tiles.len()).collect()),
        spread(trails.iter().map(|t| t.travel_turns as usize).collect()),
        spread(trails.iter().map(|t| t.cost_per_unit as usize).collect()),
    );
}

#[test]
fn shipped_maps_give_trails() {
    shipped("free", free_data_dir());
    shipped("fullscale", fullscale_data_dir());
}
