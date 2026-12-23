use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::world::{build_nodes, build_routes, NodeTable, RoadDistances, RouteTable};
use std::path::PathBuf;
use std::time::Instant;

fn tables(dir: PathBuf) -> (NodeTable, RouteTable) {
    let source = FileDataSource::new(dir);
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    let nodes = build_nodes(&map, &db.config).expect("nodes");
    let routes = build_routes(&map, &nodes, &db.config).expect("routes");
    (nodes, routes)
}

/// Replaces the routes with `(from, to, turns, cost)` rows; the CSR is rebuilt by hand.
fn with_routes(nodes: &NodeTable, base: &RouteTable, rows: &[(i32, i32, i32, i32)]) -> RouteTable {
    let mut t = base.clone();
    t.from = rows.iter().map(|r| r.0).collect();
    t.to = rows.iter().map(|r| r.1).collect();
    t.travel_turns = rows.iter().map(|r| r.2).collect();
    t.cost_per_unit = rows.iter().map(|r| r.3).collect();
    t.base_fee = vec![0; rows.len()];
    t.terrain = vec![0; rows.len()];
    t.out_start.clear();
    t.out_count.clear();
    t.route_index.clear();
    for n in 0..nodes.count() as i32 {
        t.out_start.push(t.route_index.len() as i32);
        let mut c = 0;
        for (i, r) in rows.iter().enumerate() {
            if r.0 == n {
                t.route_index.push(i as i32);
                c += 1;
            }
        }
        t.out_count.push(c);
    }
    t
}

#[test]
fn village_is_one_week_from_its_city() {
    let (nodes, routes) = tables(free_data_dir());
    let d = RoadDistances::build(&nodes, &routes, 8);
    let v = nodes.try_find("aur_n1_r1_c1_v1").expect("village").0;
    let c = nodes.try_find("aur_n1_r1_c1").expect("city").0;
    assert_eq!(d.turns(v, c), Some(1));
    assert_eq!(d.turns(c, v), Some(1));
    assert_eq!(d.turns(v, v), Some(0));
}

#[test]
fn ties_break_by_cost_then_index() {
    let (nodes, base) = tables(free_data_dir());
    // 3 is 4 turns away by either path; the 2-route path is cheaper (cost 2, not 10).
    // 5 and 4 are both 1 turn: 5 is cheaper so it comes first.
    // 6 and 7 tie on turns and cost: the lower index comes first.
    let rows = [
        (0, 1, 2, 5),
        (0, 2, 2, 1),
        (1, 3, 2, 5),
        (2, 3, 2, 1),
        (0, 4, 1, 9),
        (0, 5, 1, 3),
        (0, 7, 3, 2),
        (0, 6, 3, 2),
    ];
    let routes = with_routes(&nodes, &base, &rows);
    let d = RoadDistances::build(&nodes, &routes, 8);
    let order: Vec<(i32, i32)> = d.within(0, 8).to_vec();
    assert_eq!(
        order,
        vec![(5, 1), (4, 1), (2, 2), (1, 2), (6, 3), (7, 3), (3, 4)]
    );
    let costs = d.costs_from(0);
    assert_eq!(
        costs[costs.len() - 1],
        2,
        "node 3 reached via the cheap path"
    );
}

#[test]
fn within_lists_only_reachable_nodes_in_order() {
    let (nodes, routes) = tables(free_data_dir());
    let d = RoadDistances::build(&nodes, &routes, 8);
    let v = nodes.try_find("aur_n1_r1_c1_v1").expect("village").0;
    for cap in [1, 3, 8] {
        let row = d.within(v, cap);
        assert!(row.iter().all(|&(n, t)| n != v && t >= 1 && t <= cap));
        assert!(row.windows(2).all(|w| w[0].1 <= w[1].1));
        for &(n, t) in row {
            assert_eq!(d.turns(v, n), Some(t));
        }
    }
    assert!(d.within(v, 1).len() <= d.within(v, 3).len());
    assert!(d.within(v, 3).len() <= d.within(v, 8).len());
    assert!(d.within(v, 0).is_empty());
}

#[test]
#[ignore = "full-scale road distance build timing"]
fn fullscale_build_timing() {
    let (nodes, routes) = tables(fullscale_data_dir());
    let started = Instant::now();
    let distances = RoadDistances::build(&nodes, &routes, 8);
    println!("full-scale road distance build: {:?}", started.elapsed());
    std::hint::black_box(distances);
}

#[test]
fn turns_matches_the_linear_row_scan() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let (nodes, routes) = tables(dir);
        for cap in [0, 3, 8] {
            let reach = RoadDistances::build(&nodes, &routes, cap);
            assert!(reach.within(0, cap).len() <= nodes.count());
            assert_turns_match(&reach, nodes.count() as i32);
        }
    }
}

fn assert_turns_match(reach: &RoadDistances, nodes: i32) {
    for from in 0..nodes {
        for to in -1..=nodes {
            let old = if from == to {
                Some(0)
            } else {
                reach
                    .within(from, reach.max_turns())
                    .iter()
                    .find(|&&(node, _)| node == to)
                    .map(|&(_, turns)| turns)
            };
            assert_eq!(
                reach.turns(from, to),
                old,
                "from={from}, to={to}, cap={}",
                reach.max_turns()
            );
            let old_cost = if from == to {
                Some(0)
            } else {
                reach
                    .within(from, reach.max_turns())
                    .iter()
                    .position(|&(node, _)| node == to)
                    .map(|at| reach.costs_from(from)[at])
            };
            assert_eq!(
                reach.cost(from, to),
                old_cost,
                "cost from={from}, to={to}, cap={}",
                reach.max_turns()
            );
        }
    }
}

#[test]
fn rebuilding_after_a_road_change_refreshes_point_costs() {
    let (nodes, base) = tables(free_data_dir());
    let mut routes = with_routes(&nodes, &base, &[(0, 1, 1, 3), (1, 2, 1, 4)]);
    let before = RoadDistances::build(&nodes, &routes, 3);
    assert_eq!(before.cost(0, 2), Some(7));
    routes.cost_per_unit[1] = 9;
    let changed = RoadDistances::build(&nodes, &routes, 3);
    assert_eq!(changed.cost(0, 2), Some(12));
    routes.travel_turns[1] = 4;
    let removed = RoadDistances::build(&nodes, &routes, 3);
    assert_eq!(removed.cost(0, 2), None);
    assert_eq!(before.cost(0, 2), Some(7));
    assert_turns_match(&changed, nodes.count() as i32);
    assert_turns_match(&removed, nodes.count() as i32);
}
