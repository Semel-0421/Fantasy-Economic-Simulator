use super::*;
use crate::world::land_samples::Sample;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

const SEEDS: std::ops::Range<u64> = 0..20;

struct Built {
    sample: Sample,
    banks: NodeBanks,
}

impl Built {
    fn new(seed: u64) -> Self {
        let sample = Sample::random(seed);
        let banks = NodeBanks::new(&sample.map, &sample.nodes).unwrap();
        Self { sample, banks }
    }

    fn ground(&self) -> TileGround<'_> {
        TileGround {
            tiles: self.sample.tiles(),
            nodes: &self.sample.nodes,
            banks: &self.banks,
            holders: &self.sample.holders,
        }
    }

    fn works(&self) -> TileWorks {
        self.ground().first_stretches(&self.sample.roads)
    }

    fn land(&self) -> Vec<u32> {
        let held = |&t: &u32| self.sample.land.of(t as usize) >= 0;
        let size = self.sample.tiles().terrain.len() as u32;
        (0..size).filter(held).collect()
    }

    fn work(&self, kind: WorkKind, tiles: &[u32]) -> Work {
        let place = self.sample.land.of(tiles[0] as usize);
        Work {
            kind,
            tiles: tiles.to_vec(),
            granted_by: self.ground().grantors(tiles),
            holder: WorkHolder::Player,
            from: place,
            to: place,
            finished_by: 3,
            finished: false,
            condition: MAX_CONDITION,
            site: None,
            facility: -1,
        }
    }
}

fn bytes(works: &TileWorks) -> Vec<u8> {
    let mut w = DotNetWriter::new(Vec::new());
    works.write(&mut w);
    w.into_inner()
}

fn read(size: usize, bytes: &[u8]) -> Result<TileWorks, IoError> {
    read_as(3, size, bytes)
}

fn read_as(version: i32, size: usize, bytes: &[u8]) -> Result<TileWorks, IoError> {
    let mut works = TileWorks::new(size);
    let mut r = DotNetReader::new(bytes);
    works.read(&mut r, version).map(|()| works)
}

fn site(id: i32) -> Site {
    Site {
        id,
        price: 800,
        weeks: 16,
        steps: 3,
        got: vec![4, 0],
        idle: 2,
    }
}

#[test]
fn the_paving_of_the_file_is_in_one_stretch_each() {
    let mut seen = 0;
    for seed in SEEDS {
        let built = Built::new(seed);
        let works = built.works();
        assert!(works.fits(built.ground(), &built.sample.roads), "{seed}");
        for work in works.iter() {
            let nation = |&t: &u32| built.sample.holders.nation(t as usize);
            let home = nation(&work.tiles[0]);
            assert!(work.tiles.iter().all(|t| nation(t) == home));
            let keeper = built.banks.nation_index(&built.sample.nodes, home);
            let kept = WorkHolder::Nation(keeper);
            assert!([kept, WorkHolder::Nobody].contains(&work.holder));
            assert_eq!((work.duty(), work.term()), (WorkDuty::Upkeep, None));
            seen += 1;
        }
    }
    assert!(seen > 20);
}

/// Paving of the file is kept where it joins two settlements, over borders and grades; a piece that
/// joins none is a stretch nobody keeps.
#[test]
fn a_piece_of_paving_between_no_two_settlements_is_kept_by_nobody() {
    let mut pieces = 0;
    for seed in SEEDS {
        let mut built = Built::new(seed);
        let size = built.sample.tiles().terrain.len();
        // The roads of a small map join all its settlements.
        let set_all = |built: &mut Built, grade| {
            let roads = &mut built.sample.roads;
            let laid = |&tile: &usize| roads.grade(tile) != RoadGrade::None;
            let laid: Vec<usize> = (0..size).filter(laid).collect();
            laid.into_iter().for_each(|t| roads.set_grade(t, grade));
        };
        set_all(&mut built, RoadGrade::Paved);
        let between = built.works();
        assert!(between.count() > 0);
        assert!(between.iter().all(|w| w.holder != WorkHolder::Nobody));
        set_all(&mut built, RoadGrade::Road);
        let Some(tile) = (0..size).find(|&t| {
            built.sample.roads.grade(t) == RoadGrade::Road
                && built.sample.tiles().node_key[t].is_none()
        }) else {
            continue;
        };
        built.sample.roads.set_grade(tile, RoadGrade::Paved);
        let works = built.works();
        let [piece] = &works.works[..] else {
            panic!("one stretch, not {works:?}");
        };
        assert_eq!(
            (piece.holder, piece.condition),
            (WorkHolder::Nobody, MAX_CONDITION)
        );
        assert_eq!(piece.tiles, [tile as u32]);
        assert!(works.fits(built.ground(), &built.sample.roads));
        assert_eq!(read(size, &bytes(&works)).unwrap(), works);
        pieces += 1;
    }
    assert!(pieces > 0);
}

#[test]
fn a_finished_road_and_paving_change_their_tiles_only() {
    for seed in SEEDS {
        let mut built = Built::new(seed);
        let mut works = built.works();
        let land = built.land();
        let start = built.sample.roads.clone();
        let some: Vec<u32> = land.iter().copied().step_by(3).collect();
        let open = |&t: &u32| start.grade(t as usize) == RoadGrade::None;
        let open: Vec<u32> = some.iter().copied().filter(open).collect();
        for (kind, tiles) in [(WorkKind::Road, &open), (WorkKind::Paving, &some)] {
            works.begin(built.work(kind, tiles));
            assert!(works.is_road_begun(&tiles[..1]));
            let at = works.find_begun(|work| work.kind == kind).unwrap();
            works.finish(at, &mut built.sample.roads);
            assert!(!works.is_road_begun(tiles));
            assert!(works.fits(built.ground(), &built.sample.roads), "{seed}");
        }
        for tile in land {
            let (old, new) = (
                start.road(tile as usize),
                built.sample.roads.road(tile as usize),
            );
            if some.contains(&tile) {
                assert_eq!(new.grade, old.grade.max(RoadGrade::Paved));
                assert_eq!(new.paving, FULL_PAVING);
            } else {
                assert_eq!(new, old);
            }
        }
    }
}

#[test]
fn a_stretch_nobody_keeps_falls_by_quarters_and_leaves_the_road() {
    let mut built = Built::new(1);
    let tiles = built.land()[..4].to_vec();
    let mut works = built.works();
    for kind in [WorkKind::Highway, WorkKind::Paving] {
        let own = if kind == WorkKind::Highway {
            &tiles[..2]
        } else {
            &tiles[2..]
        };
        works.begin(built.work(kind, own));
        works.finish(works.count() - 1, &mut built.sample.roads);
    }
    let left = |kind| match kind {
        WorkKind::Highway => RoadGrade::Highway,
        _ => RoadGrade::Road,
    };
    for work in [works.count() - 1, works.count() - 2] {
        let kind = works.iter().nth(work).unwrap().kind;
        let tile = works.iter().nth(work).unwrap().tiles[0] as usize;
        let mut steps = Vec::new();
        let lost = loop {
            built.sample.roads.settle();
            let lost = works.decay(work, 100, &mut built.sample.roads);
            let paving = built.sample.roads.road(tile).paving;
            // No step, no new table.
            assert_eq!(
                built.sample.roads.is_changed(),
                steps.last().unwrap_or(&4) != &paving
            );
            steps.push(paving);
            if let Some(lost) = lost {
                break lost;
            }
        };
        assert_eq!(steps, [4, 4, 3, 3, 2, 2, 2, 1, 1, 0]);
        assert_eq!(lost.kind, kind);
        assert_eq!(built.sample.roads.grade(tile), left(kind));
        assert!(works.fits(built.ground(), &built.sample.roads));
    }
}

#[test]
fn works_are_read_as_written_and_a_wrong_section_is_refused() {
    let mut built = Built::new(2);
    let mut works = built.works();
    let land = built.land();
    works.begin(built.work(WorkKind::Farmland, &land[..1]));
    works.begin(built.work(WorkKind::Road, &land[1..4]));
    let size = land.len().max(built.sample.tiles().terrain.len());
    let good = bytes(&works);
    assert_eq!(read(size, &good), Ok(works.clone()));
    assert!(read(size + 1, &good).is_err());
    assert!(read(size, &good[..good.len() - 1]).is_err());
    assert!(read(size, &[&good[..], &[0]].concat()).is_err());
    assert!(!works.reads_version(0) && !works.reads_version(4));
    let faults: [fn(&mut Work); 7] = [
        |w| w.tiles.clear(),
        |w| w.tiles = vec![1, 1],
        |w| w.tiles = vec![u32::MAX],
        |w| w.holder = WorkHolder::Nation(-1),
        |w| w.condition = 0,
        |w| w.condition = 900,
        |w| w.finished_by = BEFORE_START - 1,
    ];
    for (k, fault) in faults.into_iter().enumerate() {
        let mut wrong = works.clone();
        fault(wrong.works.last_mut().unwrap());
        assert!(read(size, &bytes(&wrong)).is_err(), "fault {k}");
    }
    let last = works.count() - 1;
    works.finish(last, &mut built.sample.roads);
    let unfit: [fn(&mut Work); 5] = [
        |w| w.from = i32::MAX,
        |w| w.holder = WorkHolder::Nation(99),
        |w| w.granted_by.clear(),
        |w| w.kind = WorkKind::Paving,
        |w| w.kind = WorkKind::Farmland,
    ];
    assert!(works.fits(built.ground(), &built.sample.roads));
    for (k, fault) in unfit.into_iter().enumerate() {
        let mut wrong = works.clone();
        // The farm stands on the first tile of the road, so a second farm there is one too many.
        wrong.works[last].tiles[0] = land[0];
        wrong.works[last].granted_by = built.ground().grantors(&wrong.works[last].tiles);
        fault(&mut wrong.works[last]);
        assert!(
            !wrong.fits(built.ground(), &built.sample.roads),
            "fault {k}"
        );
    }
}

#[test]
fn sites_are_read_as_written_and_a_wrong_one_is_refused() {
    let mut built = Built::new(2);
    let mut works = built.works();
    let land = built.land();
    let size = built.sample.tiles().terrain.len();
    works.begin(built.work(WorkKind::Farmland, &land[..1]));
    let paid_whole = bytes(&works);
    works.works.last_mut().unwrap().site = Some(site(0));
    works.begin(built.work(WorkKind::Road, &land[1..4]));
    works.works.last_mut().unwrap().site = Some(site(2));
    assert_eq!(read(size, &bytes(&works)), Ok(works.clone()));
    let faults: [fn(&mut Site); 8] = [
        |s| s.id = -1,
        |s| s.id = 0,
        |s| s.price = -1,
        |s| s.price = i64::MAX,
        |s| s.weeks = 0,
        |s| s.steps = 17,
        |s| s.got[1] = -1,
        |s| s.idle = -1,
    ];
    for (k, fault) in faults.into_iter().enumerate() {
        let mut wrong = works.clone();
        fault(wrong.works.last_mut().unwrap().site.as_mut().unwrap());
        assert!(read(size, &bytes(&wrong)).is_err(), "fault {k}");
    }
    let mut wrong = works.clone();
    wrong.works.last_mut().unwrap().finished = true;
    assert!(read(size, &bytes(&wrong)).is_err(), "a finished work");
    // Version 1 ends each work where version 2 says whether it has a site.
    let last = paid_whole.len() - 5;
    assert_eq!(paid_whole[last], 0);
    let farm = built.work(WorkKind::Farmland, &land[..1]);
    let mut old = TileWorks::new(size);
    old.begin(farm);
    let old_bytes = bytes(&old);
    let old_bytes = &old_bytes[..old_bytes.len() - 4];
    assert_eq!(read_as(2, size, old_bytes), Ok(old.clone()));
    let old_bytes = &old_bytes[..old_bytes.len() - 1];
    assert_eq!(read_as(1, size, old_bytes), Ok(old.clone()));
    assert!(read(size, old_bytes).is_err());
    works.finish(works.count() - 1, &mut built.sample.roads);
    assert_eq!(works.iter().last().unwrap().site, None);
}

#[test]
fn a_site_takes_the_lowest_free_id_and_is_done_with_its_last_week() {
    let built = Built::new(2);
    let land = built.land();
    let mut works = TileWorks::new(built.sample.tiles().terrain.len());
    assert_eq!(works.free_site(|_| false), 0);
    for (tile, id) in [(0, 0), (1, 1), (2, 3)] {
        let mut work = built.work(WorkKind::Farmland, &land[tile..=tile]);
        work.site = Some(site(id));
        works.begin(work);
    }
    assert_eq!(works.free_site(|_| false), 2);
    assert_eq!(works.free_site(|id| id == 2), 4);
    works.give_up(0);
    assert_eq!(works.free_site(|_| false), 0);
    let promised: Vec<i64> = works.sites().map(|(_, site)| site.promised()).collect();
    assert_eq!(promised, [800 * 13 / 16; 2]);

    let work = works.get_mut(0);
    (3..15).for_each(|week| work.step(week));
    assert!(!work.is_ready(50), "a week of work is left");
    assert_eq!(work.finished_by, 3);
    work.step(21);
    assert_eq!(work.finished_by, 21);
    assert!(!work.is_ready(20) && work.is_ready(21));
}

/// The dead end beside a kept way does not take the tile of the city from it.
#[test]
fn the_tile_of_a_city_goes_to_the_way_that_is_kept() {
    let mut shared = 0;
    for seed in 0..200 {
        let built = Built::new(seed);
        let works = built.works();
        let sample = &built.sample;
        let of = |t: usize| (sample.roads.grade(t), sample.holders.nation(t));
        let kept = |t: usize| works.at(t).any(|w| w.holder != WorkHolder::Nobody);
        for tile in 0..sample.tiles().terrain.len() {
            let is_city = sample.tiles().node_key[tile].is_some()
                && works.at(tile).any(|w| {
                    let place = sample.land.of(tile);
                    [w.from, w.to].contains(&place)
                        && sample.nodes.level_of(place) == fes_core::WorldLevel::City
                });
            let mut near = sample.tiles().neighbours(tile);
            if is_city && near.any(|next| of(next) == of(tile) && kept(next)) {
                assert!(kept(tile), "seed {seed}, tile {tile}");
                shared += 1;
            }
        }
    }
    assert!(shared > 0);
}

/// Upkeep is paid at `from`: a kept stretch that touches no city pays at home, not over the border.
#[test]
fn a_kept_stretch_pays_in_the_nation_that_keeps_it() {
    let mut kept = 0;
    for seed in 0..200 {
        let built = Built::new(seed);
        let nodes = &built.sample.nodes;
        let home = |node: i32| built.banks.nation_of(nodes, node);
        let is_city = |node: &i32| nodes.level_of(*node) == fes_core::WorldLevel::City;
        let cities: Vec<i32> = (0..nodes.count() as i32).filter(is_city).collect();
        for work in built.works().iter() {
            let WorkHolder::Nation(nation) = work.holder else {
                continue;
            };
            if cities.iter().any(|&city| home(city) == nation) {
                assert_eq!(home(work.from), nation, "seed {seed}, {work:?}");
                kept += 1;
            }
        }
    }
    assert!(kept > 20);
}
