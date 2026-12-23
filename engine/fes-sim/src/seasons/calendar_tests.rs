use super::calendar::{place_offset, released, Calendar, Harvest, Season};
use crate::clock::WEEKS_PER_YEAR;
use crate::world::{build_nodes, NodeTable};
use fes_core::det::det_hash;
use fes_core::testing::fullscale_data_dir;
use fes_core::{Climate, DetRandom, Hemisphere, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::map::MapNodeDef;
use fes_data::{FileDataSource, MapDef};

const SEED: u64 = 7;
const LEAD: i32 = 10;
const GRAIN: i32 = 0;
const PRODUCE: i32 = 1;

struct World {
    db: GameDatabase,
    map: MapDef,
    nodes: NodeTable,
    calendar: Calendar,
}

impl World {
    fn of(edit: impl Fn(&mut MapDef)) -> Self {
        let source = FileDataSource::new(fullscale_data_dir());
        let db = GameDatabase::load(&source).unwrap();
        let mut map = MapDef::load(&source).unwrap();
        edit(&mut map);
        let nodes = build_nodes(&map, &db.config).unwrap();
        let calendar = Calendar::new(SEED, &nodes, &db, &db.config);
        Self {
            db,
            map,
            nodes,
            calendar,
        }
    }

    fn shipped() -> Self {
        Self::of(|_| {})
    }

    fn at(&self, level: WorldLevel) -> std::ops::Range<i32> {
        let start = self.nodes.level_start(level);
        start..start + self.nodes.level_count(level)
    }

    fn good(&self, key: &str) -> i32 {
        let low = fes_core::QualityGrade::Low;
        self.db.try_get_good(key, low).unwrap().base_index()
    }

    fn goods(&self) -> [i32; 2] {
        ["grain", "produce"].map(|key| self.good(key))
    }

    /// Every harvest of the regions over `indexes`, with its region and good.
    fn harvests(&self, indexes: std::ops::Range<i32>) -> Vec<(i32, i32, Harvest)> {
        let mut all = Vec::new();
        for (place, good) in self
            .at(WorldLevel::Region)
            .flat_map(|p| self.goods().map(|g| (p, g)))
        {
            let of = |i| self.calendar.harvest_at(place, good, i).unwrap();
            all.extend(indexes.clone().map(|i| (place, good, of(i))));
        }
        all
    }
}

fn season(start_week: i32, base: i32, length: i32) -> Season {
    Season {
        start_week,
        base,
        length,
    }
}

/// One place at zero offsets and shifts: temperate north grain, southern warm produce.
fn plain() -> Calendar {
    Calendar::for_test(
        None,
        LEAD,
        &[GRAIN, PRODUCE],
        &[season(36, 36, 6), season(14, 40, 30)],
    )
}

fn hand_map(rows: &[(&str, &str, WorldLevel, Option<Climate>)]) -> NodeTable {
    let source = FileDataSource::new(fullscale_data_dir());
    let db = GameDatabase::load(&source).unwrap();
    let blank = MapDef::load(&source).unwrap().nodes.remove(0);
    let nodes = rows
        .iter()
        .map(|&(key, parent, level, climate)| MapNodeDef {
            key: key.into(),
            name: String::new(),
            level,
            parent_key: parent.into(),
            core_key: String::new(),
            climate,
            hemisphere: (level == WorldLevel::Continent).then_some(Hemisphere::South),
            ..blank.clone()
        })
        .collect();
    let map = MapDef {
        nodes,
        ..MapDef::default()
    };
    build_nodes(&map, &db.config).unwrap()
}

#[test]
fn released_follows_the_triangle() {
    let all = |target, length: i32| -> Vec<i64> {
        (0..=length).map(|k| released(target, length, k)).collect()
    };
    assert_eq!(all(100, 4), [0, 16, 50, 83, 100]);
    assert_eq!(all(121, 6), [0, 10, 30, 60, 90, 110, 121]);
    assert_eq!(all(10, 5), [0, 1, 3, 6, 8, 10]);
    assert_eq!(released(72, 16, 8), 36);
    assert_eq!(released(7, 6, 6), 7);
    assert_eq!(released(9, 1, 1), 9);
    assert_eq!(released(9, 4, 7), 9);
}

#[test]
fn place_offsets_stay_in_range() {
    let w = World::shipped();
    assert_eq!(w.at(WorldLevel::Region).len(), 50);
    for region in w.at(WorldLevel::Region) {
        assert!((-3..=3).contains(&place_offset(SEED, &w.nodes, region, 16)));
        assert!((-1..=1).contains(&place_offset(SEED, &w.nodes, region, 4)));
    }
    for nation in w.at(WorldLevel::Nation) {
        assert!((-1..=1).contains(&place_offset(SEED, &w.nodes, nation, 16)));
    }
}

#[test]
fn regions_of_a_nation_share_its_draw() {
    let w = World::shipped();
    let draw = |node| det_hash::hash(SEED, 0, det_hash::of("seasons.place"), node, 0);
    for region in w.at(WorldLevel::Region) {
        let nation = w.nodes.ancestor_at(region, WorldLevel::Nation);
        let expected = (draw(nation) % 3) as i32 - 1 + (draw(region) % 5) as i32 - 2;
        assert_eq!(place_offset(SEED, &w.nodes, region, 16), expected);
        assert_eq!(place_offset(SEED, &w.nodes, region, 6), expected / 2);
    }
}

#[test]
fn climate_is_inherited() {
    use WorldLevel::{City, Continent, Nation, Region};
    let nodes = hand_map(&[
        ("c", "", Continent, Some(Climate::Warm)),
        ("n", "c", Nation, Some(Climate::Cold)),
        ("own", "n", Region, Some(Climate::Temperate)),
        ("plain", "n", Region, None),
        ("m", "c", Nation, None),
        ("in_own", "own", City, None),
        ("in_plain", "plain", City, None),
    ]);
    let id = |key| nodes.try_find(key).unwrap().0;
    let check = |key, climate, place| {
        let n = id(key) as usize;
        assert_eq!(nodes.climate[n], climate, "{key}");
        assert_eq!(nodes.hemisphere[n], Hemisphere::South, "{key}");
        assert_eq!(nodes.calendar_place[n], id(place), "{key}");
    };
    check("c", Climate::Warm, "c");
    check("n", Climate::Cold, "n");
    check("own", Climate::Temperate, "own");
    check("plain", Climate::Cold, "plain");
    check("m", Climate::Warm, "m");
    check("in_own", Climate::Temperate, "own");
    check("in_plain", Climate::Cold, "plain");
}

#[test]
fn a_continent_without_a_climate_is_named() {
    let w = World::shipped();
    for blank in [
        |n: &mut MapNodeDef| n.climate = None,
        |n: &mut MapNodeDef| n.hemisphere = None,
    ] {
        let mut map = w.map.clone();
        let continent = map
            .nodes
            .iter_mut()
            .find(|n| n.level == WorldLevel::Continent)
            .unwrap();
        blank(continent);
        let key = continent.key.clone();
        let error = build_nodes(&map, &w.db.config).unwrap_err().to_string();
        assert!(error.contains(&key), "{error}");
    }
}

#[test]
fn every_node_of_a_region_shares_its_calendar() {
    let w = World::shipped();
    for village in w.at(WorldLevel::Village).step_by(97) {
        let region = w.nodes.ancestor_at(village, WorldLevel::Region);
        let parent = w.nodes.parent[village as usize];
        for (good, turn) in w
            .goods()
            .into_iter()
            .flat_map(|g| (0..2 * WEEKS_PER_YEAR).map(move |t| (g, t)))
        {
            let of = |node| w.calendar.harvest(node, good, turn);
            assert_eq!(of(village), of(region));
            assert_eq!(of(parent), of(region));
        }
    }
}

#[test]
fn shift_and_yield_stay_in_range() {
    let all = World::shipped().harvests(0..100);
    assert!(all.iter().all(|(_, _, h)| (-2..=2).contains(&h.shift)));
    assert!(all
        .iter()
        .all(|(_, _, h)| (810..=1210).contains(&h.yield_permille)));
    let sum: i64 = all
        .iter()
        .map(|(_, _, h)| i64::from(h.yield_permille))
        .sum();
    let mean = sum / all.len() as i64;
    assert!((995..=1005).contains(&mean), "{mean}");
}

#[test]
fn the_yield_is_built_from_four_draws() {
    let w = World::shipped();
    let rng = |index, stream: &str, node, good: i32| {
        DetRandom::for_key(SEED, index, det_hash::of(stream), node, good as u32)
    };
    let factor = |mut r: DetRandom| 900 + (r.next_int(201) + r.next_int(201)) / 2;
    let [grain, produce] = w.goods();
    let region = w.nodes.level_start(WorldLevel::Region);
    let check = |index, place: i32, good| {
        let continent = w.nodes.ancestor_at(place, WorldLevel::Continent);
        let h = w.calendar.harvest_at(place, good, index).unwrap();
        let whole = factor(rng(index, "seasons.yield", continent, good));
        let local = factor(rng(index, "seasons.yield.place", place, good));
        assert_eq!(h.yield_permille, whole * local / 1000);
        let shift = rng(index, "seasons.shift", continent, good).next_int(3) - 1
            + rng(index, "seasons.shift.place", place, good).next_int(3)
            - 1;
        assert_eq!(h.shift, shift);
        whole * whole / 1000 != h.yield_permille
    };
    check(0, region, grain);
    check(3, region + 11, produce);
    check(-1, region + 49, grain);
    // A continent as its own place still draws twice.
    assert!(check(2, 0, grain));
}

#[test]
fn sibling_regions_share_the_continents_shift() {
    let w = World::shipped();
    for (place, good, h) in w.harvests(0..4) {
        let continent = w.nodes.ancestor_at(place, WorldLevel::Continent);
        let stream = det_hash::of("seasons.shift");
        let shared =
            DetRandom::for_key(SEED, h.index, stream, continent, good as u32).next_int(3) - 1;
        assert!((-1..=1).contains(&(h.shift - shared)));
    }
}

#[test]
fn a_harvest_is_the_same_all_year() {
    let c = plain();
    let first = c.harvest(0, GRAIN, 26).unwrap();
    assert_eq!((first.index, first.start_turn, first.length), (0, 36, 6));
    assert!((26..78).all(|t| c.harvest(0, GRAIN, t) == Some(first)));
    assert_eq!(c.harvest(0, GRAIN, 78).unwrap().index, 1);
    assert_eq!(c.harvest(0, GRAIN, 25).unwrap().index, -1);
}

#[test]
fn a_harvest_before_turn_zero_has_a_negative_index() {
    let w = World::shipped();
    let mut differ = false;
    for (place, good, now) in w.harvests(0..1) {
        let before = w.calendar.harvest_at(place, good, -1).unwrap();
        let gap = (now.start_turn - now.shift) - (before.start_turn - before.shift);
        assert_eq!((before.index, gap), (-1, WEEKS_PER_YEAR));
        differ |= before.yield_permille != now.yield_permille;
    }
    assert!(differ);
}

#[test]
fn the_year_begins_before_the_forecast() {
    let w = World::shipped();
    for (place, good, h) in w.harvests(-1..20) {
        let first = h.start_turn - 8;
        assert_eq!(w.calendar.harvest(place, good, first), Some(h));
    }
}

#[test]
fn a_season_that_crosses_the_new_year_keeps_its_index() {
    let c = plain();
    let weeks: Vec<_> = (40..70)
        .map(|t| c.week_in_season(0, PRODUCE, t).unwrap())
        .collect();
    assert_eq!(weeks, (0..30).collect::<Vec<_>>());
    assert!((40..70).all(|t| c.harvest(0, PRODUCE, t).unwrap().index == 0));
    assert_eq!(c.week_in_season(0, PRODUCE, 39), None);
    assert_eq!(c.week_in_season(0, PRODUCE, 70), None);
}

#[test]
fn a_harvest_year_that_begins_at_the_new_year() {
    let c = Calendar::for_test(None, LEAD, &[GRAIN], &[season(36, 62, 6)]);
    assert_eq!(c.harvest(0, GRAIN, 51).unwrap().index, -1);
    let h = c.harvest(0, GRAIN, 52).unwrap();
    assert_eq!((h.index, h.start_turn), (0, 62));
    assert_eq!(c.week_in_season(0, GRAIN, 10), Some(0));
}

#[test]
fn the_longest_season_fits_its_year() {
    let c = Calendar::for_test(None, LEAD, &[GRAIN], &[season(20, 20, 40)]);
    let next_year = c.year_start(0, GRAIN, 1).unwrap();
    assert_eq!(20 + 2 + 40, next_year);
}

#[test]
fn south_is_half_a_year_later() {
    let north = World::of(|map| flip(map, Hemisphere::North));
    let south = World::of(|map| flip(map, Hemisphere::South));
    for (a, b) in north.harvests(0..2).iter().zip(south.harvests(0..2)) {
        assert_eq!(b.2.start_turn - a.2.start_turn, 26);
        assert_eq!((b.2.length, b.2.shift), (a.2.length, a.2.shift));
    }
}

fn flip(map: &mut MapDef, to: Hemisphere) {
    for n in &mut map.nodes {
        n.hemisphere = n.hemisphere.map(|_| to);
    }
}

#[test]
fn gaps_between_starts_are_48_to_56() {
    let w = World::shipped();
    for (place, good, h) in w.harvests(0..20) {
        let next = |turn| w.calendar.weeks_to_next_start(place, good, turn).unwrap();
        let gap = next(h.start_turn);
        assert!((48..=56).contains(&gap), "{gap}");
        assert_eq!(next(h.start_turn + 1), gap - 1);
        assert_eq!(next(h.start_turn - 1), 1);
        let last = |turn| w.calendar.last_start(place, good, turn).unwrap();
        assert_eq!(last(h.start_turn), h.start_turn);
        assert_eq!(last(h.start_turn + gap - 1), h.start_turn);
        assert_eq!(last(h.start_turn + gap), h.start_turn + gap);
    }
}

#[test]
fn produce_leads_the_forecast() {
    let w = World::shipped();
    let produce = w.good("produce");
    let mut climates = std::collections::BTreeSet::new();
    for region in w.at(WorldLevel::Region) {
        climates.insert(w.nodes.climate[region as usize] as u8);
        assert_eq!(w.calendar.earliest_good(region), Some(produce));
    }
    assert_eq!(climates.len(), Climate::COUNT);
}

#[test]
fn a_good_without_a_row_has_no_season() {
    let w = World::shipped();
    let bread = w.good("bread");
    let c = &w.calendar;
    assert_eq!(c.harvest(0, bread, 5), None);
    assert_eq!(c.harvest_at(0, bread, 0), None);
    assert_eq!(c.week_in_season(0, bread, 5), None);
    assert_eq!(c.weeks_to_next_start(0, bread, 5), None);
    assert_eq!(c.last_start(0, bread, 5), None);
}
