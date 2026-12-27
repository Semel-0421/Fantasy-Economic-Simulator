//! The table of the cheapest ways within 8 weeks against brute force (tile territory, spec 9
//! "Tables").
use super::*;
use crate::world::land_samples::Sample;

const SEEDS: std::ops::Range<u64> = 0..30;

/// Maps whose ways take weeks: the charge of a tile stays, its time grows.
fn slow(seed: u64) -> Sample {
    let mut sample = Sample::random(seed);
    let c = &mut sample.config;
    c.road_tile_time_permille = c.road_tile_time_permille.map(|time| 4 * time);
    c.trail_tile_time_permille = [1000; 7];
    c.trail_max_turns = 8;
    sample
}

/// Per week the best `(cost, danger)` from `source` to every node within that many weeks, by
/// trying every route in every week.
fn brute(routes: &RouteTable, nodes: usize, source: usize) -> Vec<Vec<Option<(i32, i64)>>> {
    let mut best = vec![vec![None; nodes]];
    best[0][source] = Some((0, 0));
    for week in 1..=DEFAULT_MAX_TURNS {
        let mut now = best[week as usize - 1].clone();
        for r in 0..routes.count() {
            let Some(before) = week.checked_sub(routes.travel_turns[r]).filter(|&w| w >= 0) else {
                continue;
            };
            let so_far: Option<(i32, i64)> = best[before as usize][routes.from[r] as usize];
            let way = so_far.map(|(c, d)| (c + routes.cost_per_unit[r], d + routes.danger(r)));
            let to = routes.to[r] as usize;
            now[to] = [now[to], way].into_iter().flatten().min();
        }
        best.push(now);
    }
    best
}

#[test]
fn the_table_keeps_the_cheapest_way_within_eight_weeks() {
    let mut detours = 0;
    for seed in SEEDS {
        let sample = slow(seed);
        let tables = sample.tables();
        let (routes, reach) = (&tables.routes, tables.distances(&sample.nodes));
        let count = sample.nodes.count();
        for source in (0..count).filter(|&n| sample.nodes.core[n] == n as i32) {
            let best = brute(routes, count, source);
            let last = &best[DEFAULT_MAX_TURNS as usize];
            for to in (0..count).filter(|&n| sample.nodes.core[n] == n as i32) {
                let first = |value| best.iter().position(|week| week[to] == value);
                let expected = last[to].map(|way| (first(Some(way)).unwrap() as i32, way.0));
                let (a, b) = (source as i32, to as i32);
                let got = reach.turns(a, b).zip(reach.cost(a, b));
                assert_eq!(got, expected, "seed {seed}: {a} to {b}");
                let soonest = best.iter().position(|week| week[to].is_some());
                detours += usize::from(got.map(|g| g.0 as usize) != soonest);
            }
        }
    }
    assert!(detours > 50, "{detours} ways are not the fastest");
}

/// Whoever goes hop by hop needs the weeks and pays the charge of the table.
#[test]
fn the_hops_add_up_to_the_table() {
    let mut budget_matters = 0;
    for seed in SEEDS {
        let sample = slow(seed);
        let tables = sample.tables();
        let (routes, reach) = (&tables.routes, tables.distances(&sample.nodes));
        let nodes = 0..sample.nodes.count() as i32;
        for (a, b) in nodes
            .clone()
            .flat_map(|a| nodes.clone().map(move |b| (a, b)))
        {
            let Some(path) = reach.path(routes, a, b) else {
                assert_eq!(reach.turns(a, b), None);
                continue;
            };
            let sum = |column: &[i32]| path.iter().map(|&r| column[r as usize]).sum::<i32>();
            assert_eq!(Some(sum(&routes.travel_turns)), reach.turns(a, b));
            assert_eq!(Some(sum(&routes.cost_per_unit)), reach.cost(a, b));
            assert_eq!(path.first().copied(), reach.next_hop(routes, a, b));
            let forgetful = path.iter().any(|&r| {
                let at = routes.from[r as usize];
                reach.next_hop(routes, at, b) != Some(r)
            });
            budget_matters += usize::from(forgetful);
        }
    }
    assert!(budget_matters > 0);
}

#[test]
fn an_office_has_the_distances_of_its_core_town() {
    let sample = Sample::random(1);
    let tables = sample.tables();
    let (routes, reach) = (&tables.routes, tables.distances(&sample.nodes));
    let count = sample.nodes.count() as i32;
    for office in (0..count).filter(|&n| sample.nodes.core[n as usize] != n) {
        let core = sample.nodes.core[office as usize];
        assert_eq!(reach.turns(office, core), Some(0));
        assert_eq!(reach.next_hop(routes, core, office), None);
        assert_eq!(reach.within(office, 8), reach.within(core, 8));
        for to in 0..count {
            assert_eq!(reach.turns(office, to), reach.turns(core, to));
            assert_eq!(reach.cost(to, office), reach.cost(to, core));
            assert_eq!(
                reach.next_hop(routes, office, to),
                reach.next_hop(routes, core, to)
            );
        }
        let back = RoadDistances::return_reach(routes, &sample.nodes, office);
        assert_eq!(back[..2], [office, core]);
    }
}

/// A load that is out when the tables change goes on beyond the bound of the table.
#[test]
fn a_way_under_way_has_no_bound() {
    let mut beyond = 0;
    for seed in SEEDS {
        let sample = slow(seed);
        let routes = sample.tables().routes;
        let bounded = RoadDistances::build(&sample.nodes, &routes, 2);
        let all = RoadDistances::build(&sample.nodes, &routes, 200);
        let count = sample.nodes.count() as i32;
        for (from, to) in (0..count).flat_map(|from| (0..count).map(move |to| (from, to))) {
            let way = bounded.path_under_way(&routes, from, to, 2);
            assert_eq!(way.is_some(), all.turns(from, to).is_some());
            let Some(way) = way else { continue };
            let hop = bounded.hop_under_way(&routes, from, to, 2);
            assert_eq!(hop, way.first().copied());
            let weeks: i32 = way.iter().map(|&r| routes.travel_turns[r as usize]).sum();
            if weeks <= 2 {
                continue;
            }
            beyond += 1;
            let fastest = all.path_within(&routes, from, to, 0).unwrap();
            let least: i32 = fastest
                .iter()
                .map(|&r| routes.travel_turns[r as usize])
                .sum();
            assert_eq!(weeks, least, "seed {seed}: {from} to {to}");
            let joined = |w: &[i32]| routes.to[w[0] as usize] == routes.from[w[1] as usize];
            assert!(way.windows(2).all(joined));
        }
    }
    assert!(beyond > 100);
}

#[test]
fn both_directions_and_a_second_build_agree() {
    for seed in SEEDS {
        let sample = slow(seed);
        let tables = sample.tables();
        let (one, two) = (
            tables.distances(&sample.nodes),
            tables.distances(&sample.nodes),
        );
        assert_ne!(one.generation(), two.generation());
        assert_eq!((&one.entries, &one.costs), (&two.entries, &two.costs));
        for from in 0..sample.nodes.count() as i32 {
            for &(to, turns) in one.within(from, 8) {
                assert_eq!(one.turns(to, from), Some(turns));
                assert_eq!(one.cost(to, from), one.cost(from, to));
            }
        }
    }
}
