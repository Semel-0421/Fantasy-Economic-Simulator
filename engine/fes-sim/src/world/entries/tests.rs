//! Entries on small random maps against brute force (tile territory, spec 9 "Tables" and "Gate").
use super::*;
use crate::world::land_samples::Sample;
use fes_data::RoadGrade;
use std::collections::BTreeMap;

const SEEDS: std::ops::Range<u64> = 0..40;

/// The best cost from `start` to every tile, by going over all steps until nothing changes.
fn brute(
    sample: &Sample,
    start: usize,
    step: impl Fn(usize, usize) -> Option<WayCost>,
) -> Vec<Option<WayCost>> {
    let size = sample.tiles().terrain.len();
    let steps: Vec<(usize, usize, WayCost)> = (0..size)
        .flat_map(|a| sample.tiles().neighbours(a).map(move |b| (a, b)))
        .filter_map(|(a, b)| Some((a, b, step(a, b)?)))
        .collect();
    let mut best: Vec<Option<WayCost>> = vec![None; size];
    best[start] = Some(WayCost::default());
    loop {
        let before = best.clone();
        for &(a, b, cost) in &steps {
            let ways = [best[b], best[a].map(|so_far| so_far + cost)];
            best[b] = ways.into_iter().flatten().min();
        }
        if best == before {
            return best;
        }
    }
}

fn is_city(sample: &Sample, node: i32) -> bool {
    sample.nodes.level_of(node) == WorldLevel::City
}

/// The pairs with a road entry and the best road way of each, by brute force.
fn road_pairs(sample: &Sample) -> BTreeMap<(i32, i32), WayCost> {
    let costs = sample.costs();
    let place = |tile: usize| sample.land.places.iter().find(|p| p.1 == tile).map(|p| p.0);
    let mut pairs = BTreeMap::new();
    for &(from, start) in &sample.land.places {
        if !is_city(sample, from) {
            continue;
        }
        let best = brute(sample, start, |a, b| {
            let stopped = a != start && place(a).is_some_and(|node| is_city(sample, node));
            let road = |t: usize| sample.roads.grade(t) != RoadGrade::None;
            (!stopped && road(a) && road(b)).then(|| costs.step(a, b))?
        });
        for &(to, tile) in sample.land.places.iter().filter(|p| p.0 != from) {
            if let Some(cost) = best[tile] {
                pairs.insert((from.min(to), from.max(to)), cost);
            }
        }
    }
    pairs
}

/// The road pairs that a chain over one city replaces: the slowest first, over what still stands.
fn replaced(sample: &Sample, roads: &BTreeMap<(i32, i32), WayCost>) -> BTreeSet<(i32, i32)> {
    let longest = 1000 + i64::from(sample.config.road_entry_detour_permille);
    let nodes = 0..sample.nodes.count() as i32;
    let cities: Vec<i32> = nodes.filter(|&node| is_city(sample, node)).collect();
    let mut standing = roads.clone();
    let mut order: Vec<_> = roads.iter().map(|(p, c)| (c.half_permille(), *p)).collect();
    order.sort_unstable();
    for (time, (a, b)) in order.into_iter().rev() {
        let leg = |a: i32, b: i32| Some(standing.get(&(a.min(b), a.max(b)))?.half_permille());
        let over = |&city: &i32| Some(leg(a, city)? + leg(city, b)?);
        let chain = cities.iter().filter_map(over).min();
        if chain.is_some_and(|chain| chain * 1000 <= time * longest) {
            standing.remove(&(a, b));
        }
    }
    let gone = roads.keys().filter(|pair| !standing.contains_key(pair));
    gone.copied().collect()
}

const FAR: i64 = i64::MAX / 4;

/// The shortest exact time between every two places over `ways`.
fn exact_times(sample: &Sample, ways: &[(i32, i32, i64)]) -> Vec<Vec<i64>> {
    let count = sample.nodes.count();
    let mut time = vec![vec![FAR; count]; count];
    (0..count).for_each(|node| time[node][node] = 0);
    for &(a, b, took) in ways {
        let (a, b) = (a as usize, b as usize);
        time[a][b] = time[a][b].min(took);
        time[b][a] = time[a][b];
    }
    for (over, a) in (0..count).flat_map(|over| (0..count).map(move |a| (over, a))) {
        for b in 0..count {
            time[a][b] = time[a][b].min(time[a][over] + time[over][b]);
        }
    }
    time
}

#[test]
fn a_detour_over_a_city_replaces_the_entry() {
    let mut dropped = [0; 3];
    for seed in SEEDS {
        let mut sample = Sample::random(seed);
        let costs = sample.costs();
        let written = road_pairs(&sample);
        let all: Vec<_> = written
            .iter()
            .map(|(&(a, b), cost)| (a, b, cost.half_permille()))
            .collect();
        let without = exact_times(&sample, &all);
        let mut before = usize::MAX;
        for (k, permille) in [0, 100, 1000].into_iter().enumerate() {
            sample.config.road_entry_detour_permille = permille;
            let entries = sample.entries();
            let kept: Vec<_> = entries
                .iter()
                .map(|e| (e.from, e.to, costs.way(&e.tiles).unwrap().half_permille()))
                .collect();
            let now = exact_times(&sample, &kept);
            let roads = entries.iter().filter(|e| e.road).count();
            assert!(roads <= before, "seed {seed}: more entries at {permille}");
            before = roads;
            dropped[k] += replaced(&sample, &written).len();
            let nodes = 0..without.len();
            for (a, b) in nodes
                .clone()
                .flat_map(|a| nodes.clone().map(move |b| (a, b)))
            {
                let cut_off = now[a][b] >= FAR && without[a][b] < FAR;
                assert!(!cut_off, "seed {seed}: {a} to {b} at {permille}");
                let slower = now[a][b] > without[a][b];
                assert!(permille > 0 || !slower, "seed {seed}: {a} to {b}");
            }
        }
    }
    assert!(0 < dropped[0] && dropped[0] < dropped[2], "{dropped:?}");
}

#[test]
fn an_entry_is_the_fastest_then_cheapest_path() {
    let mut open = 0;
    for seed in SEEDS {
        let sample = Sample::random(seed);
        let costs = sample.costs();
        let roads = road_pairs(&sample);
        let dropped = replaced(&sample, &roads);
        let entries = sample.entries();
        for e in &entries {
            let cost = costs.way(&e.tiles).unwrap();
            let start = sample.land.tile_of(e.from).unwrap();
            let end = sample.land.tile_of(e.to).unwrap();
            assert_eq!(e.tiles.first().copied(), Some(start as u32));
            assert_eq!(e.tiles.last().copied(), Some(end as u32));
            assert_eq!(
                (e.weeks, i64::from(e.charge), e.danger),
                (cost.weeks(), cost.charge(), cost.danger())
            );
            let pair = (e.from.min(e.to), e.from.max(e.to));
            if let Some(&road) = roads.get(&pair).filter(|_| !dropped.contains(&pair)) {
                assert_eq!(cost, road, "seed {seed}: {pair:?}");
                assert!(e.road);
                continue;
            }
            open += 1;
            let best = brute(&sample, start, |a, b| costs.step(a, b));
            assert_eq!(Some(cost), best[end], "seed {seed}: {pair:?}");
            assert!(sample.land.borders.contains(&pair));
            assert!(e.weeks <= sample.config.trail_max_turns);
            assert!(!e.road || !dropped.contains(&pair), "seed {seed}: {pair:?}");
        }
        let of = |pair: &(i32, i32)| entries.iter().any(|e| (e.from, e.to) == *pair);
        let kept = |pair: &&(i32, i32)| !dropped.contains(*pair);
        assert!(
            roads.keys().filter(kept).all(of),
            "seed {seed}: a road pair is missing"
        );
    }
    assert!(open > 100, "{open} open entries: too few to say anything");
}

#[test]
fn both_ways_are_alike_and_stand_together() {
    for seed in SEEDS {
        let entries = Sample::random(seed).entries();
        for pair in entries.chunks(2) {
            let (there, back) = (&pair[0], &pair[1]);
            assert!(there.from < there.to);
            assert_eq!((there.from, there.to), (back.to, back.from));
            assert_eq!(
                (there.weeks, there.charge, there.danger, there.road),
                (back.weeks, back.charge, back.danger, back.road)
            );
            assert!(there.tiles.iter().eq(back.tiles.iter().rev()));
        }
        let key = |e: &LandEntry| (e.from.min(e.to), e.from.max(e.to));
        let keys: Vec<_> = entries.chunks(2).map(|pair| key(&pair[0])).collect();
        assert!(
            keys.windows(2).all(|w| w[0] < w[1]),
            "one land entry a pair"
        );
        assert_eq!(entries, Sample::random(seed).entries());
    }
}

#[test]
fn a_road_on_the_way_never_slows_it_and_moves_no_land() {
    for seed in SEEDS {
        let mut sample = Sample::random(seed);
        let entries = sample.entries();
        let Some(open) = entries.iter().find(|e| !e.road) else {
            continue;
        };
        for &tile in &open.tiles {
            if sample.roads.grade(tile as usize) == RoadGrade::None {
                sample.roads.set_grade(tile as usize, RoadGrade::Road);
            }
        }
        sample.roads.settle();
        let land = SettlementLand::new(sample.tiles(), &sample.nodes, &sample.config);
        assert_eq!(land, sample.land);
        let after = sample.entries();
        let same = |e: &&LandEntry| (e.from, e.to) == (open.from, open.to);
        // The pair may now be joined through a city only, which ends the walk.
        if let Some(now) = after.iter().find(same) {
            assert!(now.weeks <= open.weeks, "seed {seed}");
            assert!(now.charge <= open.charge, "seed {seed}");
        }
    }
}

#[test]
fn paving_changes_no_pair() {
    let mut crowded = 0;
    for seed in SEEDS {
        let mut sample = Sample::random(seed);
        sample.config.trail_max_per_place = 2;
        let pairs = |sample: &Sample| -> Vec<_> {
            let entries = sample.entries();
            entries.iter().map(|e| (e.from, e.to)).collect()
        };
        let bare = pairs(&sample);
        for every in 1..6 {
            let tiles = 0..sample.tiles().terrain.len();
            let road = |&tile: &usize| sample.roads.grade(tile) != RoadGrade::None;
            for tile in tiles.filter(road).collect::<Vec<_>>() {
                let paved = [RoadGrade::Road, RoadGrade::Paved][usize::from(tile % every == 0)];
                sample.roads.set_grade(tile, paved);
            }
            sample.roads.settle();
            assert_eq!(pairs(&sample), bare, "seed {seed}: every {every}");
        }
        sample.config.trail_max_per_place = 20;
        crowded += usize::from(pairs(&sample).len() > bare.len());
    }
    assert!(crowded > 20, "the limit drops ways on {crowded} maps only");
}

/// The gates of a way, worked out from the regions of its tiles.
fn expected_gates(sample: &Sample, e: &LandEntry) -> Vec<Gate> {
    let nation = |region: i32| sample.nodes.ancestor_at(region, WorldLevel::Nation);
    let road = |t: u32| sample.roads.grade(t as usize) != RoadGrade::None;
    // Each tile in a territory with whether the step to it is by road.
    let steps = e.tiles.windows(2).map(|w| (w[1], road(w[0]) && road(w[1])));
    let mut stays: Vec<(i32, bool)> =
        vec![(sample.nodes.ancestor_at(e.from, WorldLevel::Region), false)];
    stays.extend(steps.map(|(tile, by_road)| (sample.holders.region(tile as usize), by_road)));
    stays.retain(|&(region, _)| region >= 0);
    let entered = stays.windows(2).filter(|w| w[0].0 != w[1].0 && w[1].1);
    entered
        .map(|w| {
            let (left, region) = (w[0].0, w[1].0);
            let abroad = nation(left) != nation(region);
            let leaves = if abroad { nation(left) } else { -1 };
            Gate { region, leaves }
        })
        .collect()
}

#[test]
fn a_gate_stands_where_a_road_enters_another_region() {
    let mut gates = 0;
    for seed in SEEDS {
        let sample = Sample::random(seed);
        for e in sample.entries() {
            assert_eq!(e.gates, expected_gates(&sample, &e), "seed {seed}");
            gates += e.gates.len();
        }
    }
    assert!(gates > 100);
}
