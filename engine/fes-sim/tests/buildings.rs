//! What temples and walls do for their place, and how they are kept (building race design BK1 to BK3,
//! BM5 and BM6; plan K-n and K-o).
use crate::common::assert_saved_and_loaded;
use crate::common::fiscal::systems_of;
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::on_tiles;
use crate::lord_works::{Manor, EXTRACTOR};
use fes_core::testing::free_data_dir;
use fes_core::WorldLevel;
use fes_data::config::{BuildingRules, RegionalRules};
use fes_sim::agents::buildings::temple::calmed;
use fes_sim::agents::buildings::wall::kept_permille;
use fes_sim::agents::buildings::{
    may_stand, strength, upkeep_week, BuildingFinished, BuildingLost, BuildingState,
};
use fes_sim::agents::discontent::{causes, collected, collected_at, target, Causes, Discontent};
use fes_sim::agents::roads::RoadSystem;
use fes_sim::agents::{BankState, NobleState};
use fes_sim::economy::{HouseholdCash, HouseholdState};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{
    NodeTable, SettlementLand, TileGround, TileRoads, TileWorks, Work, WorkHolder, WorkKind,
};
use fes_sim::Simulation;
use WorkKind::{Castle, Checkpoint, Farmland, Temple, Villa, Wall};

/// A fiftieth of 500,000 a year.
const TEMPLE_WEEK: i64 = 192;

/// One finished level at a place, on the tile of the place.
pub(crate) fn level(sim: &Simulation, kind: WorkKind, holder: WorkHolder, place: i32) -> Work {
    let services = &sim.context().services;
    let tile = services.get::<SettlementLand>().tile_of(place).unwrap() as u32;
    level_on(sim, kind, holder, (place, tile))
}

pub(crate) fn level_on(
    sim: &Simulation,
    kind: WorkKind,
    holder: WorkHolder,
    (place, tile): (i32, u32),
) -> Work {
    let ground = TileGround::of(&sim.context().services).unwrap();
    ground.work(kind, vec![tile], holder, (place, place), 0)
}

pub(crate) fn finish(sim: &mut Simulation, work: Work) {
    let world = &mut sim.context_mut().world;
    let (works, roads) = world.get2_mut::<TileWorks, TileRoads>();
    works.begin(work);
    works.finish(works.count() - 1, roads);
}

impl Manor {
    /// Finished levels of its house at its place.
    fn with(mut self, kind: WorkKind, levels: usize) -> Self {
        for _ in 0..levels {
            let work = level(&self.sim, kind, WorkHolder::House(self.house), self.place);
            finish(&mut self.sim, work);
        }
        self
    }

    fn conditions(&self, kind: WorkKind) -> Vec<i32> {
        let works = self.sim.world().get::<TileWorks>().iter();
        let own = works.filter(|w| w.kind == kind);
        own.map(|w| w.condition).collect()
    }

    fn strength(&self, kind: WorkKind) -> i64 {
        strength(self.sim.world().get(), self.place, kind)
    }

    /// Weeks of the road keeper; the house has `coins` above its keep in each of them.
    fn keep_weeks(&mut self, weeks: i32, purse: i64) {
        for _ in 0..weeks {
            let turn = self.sim.turn() + 1;
            set_turn(&mut self.sim, turn);
            let house = self.house as usize;
            self.world_mut::<NobleState>().cash[house] = purse;
            run_alone(&mut RoadSystem, self.sim.context_mut()).unwrap();
        }
    }
}

/// The two towns of the spec: want, burden and work of the angry one, and work alone.
#[test]
fn the_table_of_the_spec() {
    let (discontent, rules) = (RegionalRules::default(), BuildingRules::default());
    let town = |want, burden, work| {
        [(0, 0), (1, 0), (3, 0), (0, 2), (3, 2)].map(|(temples, walls)| {
            let burden = burden + walls * rules.wall_burden;
            let causes = Causes { want, burden, work };
            let figure = target(causes, 0, &discontent);
            let figure = calmed(figure, temples * 1_000, rules.temple_calm_permille);
            let kept = kept_permille(walls * 1_000, &rules);
            let cut = discontent.discontent_cut_permille;
            (figure, collected(1_000, figure, cut, kept))
        })
    };
    let angry = [(410, 795), (369, 815), (287, 856), (460, 885), (322, 919)];
    assert_eq!(town(500, 500, 200), angry);
    let quiet = town(0, 0, 200);
    assert_eq!(
        (quiet[0].0, quiet.map(|row| row.1)),
        (60, [970, 973, 979, 972, 980])
    );
}

#[test]
fn half_a_wall_keeps_half() {
    let rules = BuildingRules::default();
    assert_eq!(
        [500, 1_000, 2_000].map(|s| kept_permille(s, &rules)),
        [125, 250, 500]
    );
    assert_eq!(kept_permille(9_000, &rules), 1_000, "never more than all");
    assert_eq!(calmed(400, 500, 100), 380);
    assert_eq!(calmed(400, 20_000, 100), 0, "never below 0");

    let mut manor = Manor::new(EXTRACTOR).with(Wall, 1);
    let place = manor.place as usize;
    manor.world_mut::<Discontent>().figure[place] = 1_000;
    let taken = |manor: &Manor| {
        let ctx = manor.sim.context();
        let burden = causes(&ctx.world, &ctx.services, manor.place).burden;
        (
            collected_at(&ctx.world, &ctx.services, manor.place, 1_000),
            burden,
        )
    };
    assert_eq!(taken(&manor), (625, 125));
    manor.keep_weeks(100, 0);
    assert_eq!(manor.strength(Wall), 500);
    assert_eq!(taken(&manor), (562, 62));
}

/// A temple that is under way does nothing yet.
#[test]
fn it_works_when_it_stands_and_in_its_own_place() {
    let mut manor = Manor::new(EXTRACTOR);
    let begun = level(
        &manor.sim,
        Wall,
        WorkHolder::House(manor.house),
        manor.place,
    );
    manor.world_mut::<TileWorks>().begin(begun);
    assert_eq!(manor.strength(Wall), 0);
    let manor = manor.with(Wall, 2);
    let there = |place| strength(manor.sim.world().get(), place, Wall);
    assert_eq!(
        [MIDDLE, WEST].map(|p| there(node(&manor.sim, p))),
        [2_000, 0]
    );
}

/// The figure of the next quarter: a quarter of the way to the calmer one.
#[test]
fn a_temple_calms_its_place_and_a_checkpoint_presses_its_cities() {
    let mut land = crate::discontent::Land::new();
    let [west, village, middle] = [WEST, VILLAGE, MIDDLE].map(|place| land.at(place));
    for place in [WEST, VILLAGE] {
        land.hired(place, 0);
    }
    let holder = WorkHolder::House(west);
    let temples = (0..3).map(|_| level(&land.sim, Temple, holder, west));
    let post = level_on(&land.sim, Checkpoint, holder, (west, 4));
    for work in temples.chain([post]).collect::<Vec<_>>() {
        finish(&mut land.sim, work);
    }
    let burden = |place: i32| {
        let ctx = land.sim.context();
        causes(&ctx.world, &ctx.services, place).burden
    };
    assert_eq!([west, village, middle].map(burden), [125, 0, 0]);
    land.close(12);
    // 1,000 without work and 125 of burden: 325; three temples leave 227.
    assert_eq!((land.figure(WEST), land.figure(MIDDLE)), (227 / 4, 0));
}

#[test]
fn a_temple_is_no_road() {
    for kind in [Temple, Wall, Checkpoint, Villa, Castle] {
        assert!(!kind.is_on_road() && !kind.is_paved() && !kind.is_on_land());
        assert!(kind.is_building());
    }
    assert!([Farmland, Checkpoint, Villa]
        .iter()
        .all(|k| k.takes_a_tile()));
    assert!([Temple, Wall, Castle].iter().all(|k| !k.takes_a_tile()));
    let manor = Manor::new(EXTRACTOR);
    let before = manor.sim.world().get::<TileRoads>().clone();
    let mut manor = manor.with(Temple, 3).with(Wall, 2);
    assert_eq!(manor.sim.world().get::<TileRoads>(), &before);
    let works = manor.sim.world().get::<TileWorks>();
    assert_eq!(works.level(manor.place, WorkKind::is_on_land), 0);
    assert!(works
        .iter()
        .all(|w| w.kind == WorkKind::Paving || !w.is_stretch()));
    manor.keep_weeks(1, 1_000_000);
    assert_saved_and_loaded(&manor.sim);
}

#[test]
fn upkeep_goes_to_the_place() {
    assert_eq!(upkeep_week(500_000, 20), TEMPLE_WEEK);
    assert_eq!(upkeep_week(800_000, 20), 308, "307.7");
    assert_eq!(upkeep_week(0, 20), 0);
    let mut manor = Manor::new(EXTRACTOR).with(Temple, 1);
    let place = manor.place as usize;
    let had = manor.sim.world().get::<HouseholdCash>().cash[place];
    let wages = manor.sim.world().get::<BuildingState>().wages_week[place];
    // The house pays out of its keep, as for a road.
    manor.keep_weeks(1, 1_000);
    assert_eq!(manor.cash(), 1_000 - TEMPLE_WEEK);
    let world = manor.sim.world();
    assert_eq!(world.get::<HouseholdCash>().cash[place], had + TEMPLE_WEEK);
    assert_eq!(
        world.get::<BuildingState>().wages_week[place],
        wages + TEMPLE_WEEK
    );
    let last = world.journal.records().last().unwrap();
    assert_eq!(
        (last.payer, last.kind),
        (Account::Noble(manor.house), TransferKind::Wage)
    );
}

#[test]
fn the_newest_level_goes_first() {
    let mut manor = Manor::new(EXTRACTOR).with(Temple, 3);
    manor.keep_weeks(199, 2 * TEMPLE_WEEK + 100);
    assert_eq!(manor.conditions(Temple), [1_000, 1_000, 5]);
    assert!(manor.events::<BuildingLost>().is_empty());
    manor.keep_weeks(1, 2 * TEMPLE_WEEK + 100);
    assert_eq!(manor.conditions(Temple), [1_000; 2]);
    let (place, turn) = (manor.place, manor.sim.turn());
    let lost = BuildingLost {
        kind: Temple as u8,
        place,
        turn,
    };
    assert_eq!(manor.events::<BuildingLost>(), [lost]);
}

/// Not where they stand in the list decides, but the week they were finished.
#[test]
fn the_oldest_is_paid_first() {
    let mut manor = Manor::new(EXTRACTOR);
    let holder = WorkHolder::House(manor.house);
    for (kind, week) in [(Wall, 3), (Temple, 1)] {
        let mut work = level(&manor.sim, kind, holder, manor.place);
        work.finished_by = week;
        finish(&mut manor.sim, work);
    }
    set_turn(&mut manor.sim, 9);
    manor.keep_weeks(10, 308);
    assert_eq!(
        [Temple, Wall].map(|kind| manor.strength(kind)),
        [1_000, 950]
    );
}

#[test]
fn paid_again_it_mends() {
    let mut manor = Manor::new(EXTRACTOR).with(Temple, 1);
    manor.keep_weeks(40, TEMPLE_WEEK - 1);
    assert_eq!(manor.conditions(Temple), [800]);
    assert_saved_and_loaded(&manor.sim);
    manor.keep_weeks(40, TEMPLE_WEEK);
    assert_eq!(manor.conditions(Temple), [1_000]);
    manor.keep_weeks(1, TEMPLE_WEEK);
    assert_eq!(manor.conditions(Temple), [1_000], "no more than whole");
}

/// The treasury keeps what the state built, the house what it built itself.
#[test]
fn house_and_state_levels_count_together() {
    let mut manor = Manor::new(EXTRACTOR).with(Temple, 1);
    let of_state = level(&manor.sim, Temple, WorkHolder::Nation(0), manor.place);
    finish(&mut manor.sim, of_state);
    assert_eq!(manor.strength(Temple), 2_000);
    manor.world_mut::<BankState>().reserve[0] = 10_000;
    manor.keep_weeks(1, 0);
    assert_eq!(
        manor.sim.world().get::<BankState>().reserve[0],
        10_000 - TEMPLE_WEEK
    );
    assert_eq!(manor.conditions(Temple), [995, 1_000]);
    let last = manor.sim.world().journal.records().len() - 1;
    let source = manor
        .sim
        .world()
        .stats_series()
        .public_wages
        .source_of(last);
    let roads = fes_sim::stats::macro_accounts::record::PublicWageSource::Roads;
    assert_eq!(source, Some(roads));
}

#[test]
fn a_wall_needs_a_city_and_no_kind_passes_its_levels() {
    let mut sim = on_tiles::build(free_data_dir());
    let nodes = sim.context().services.get::<NodeTable>();
    let settled = |level| (0..nodes.count() as i32).filter(move |&n| nodes.level_of(n) == level);
    let can = |sim: &Simulation, place, kind| {
        let ctx = sim.context();
        may_stand(&ctx.world, &ctx.services, place, kind)
    };
    let city = settled(WorldLevel::City).find(|&c| can(&sim, c, Wall).is_some());
    let city = city.expect("a city that can be walled");
    let village = settled(WorldLevel::Village).find(|&v| can(&sim, v, Temple).is_some());
    let village = village.expect("a village that can have a temple");
    let own = |place| {
        sim.context()
            .services
            .get::<SettlementLand>()
            .tile_of(place)
    };
    let (of_city, of_village) = (own(city).unwrap() as u32, own(village).unwrap() as u32);
    assert_eq!(can(&sim, city, Wall), Some(of_city));
    assert_eq!(can(&sim, village, Temple), Some(of_village));
    assert_eq!(can(&sim, village, Wall), None);
    let region = nodes.ancestor_at(city, WorldLevel::Region);
    assert_eq!(can(&sim, region, Temple), None, "no settlement");

    for (kind, place, levels) in [(Temple, village, 3), (Wall, city, 2)] {
        for at in 0..levels {
            assert!(can(&sim, place, kind).is_some(), "level {at}");
            let holder = [WorkHolder::House(place), WorkHolder::Nation(0)][at % 2];
            let work = level(&sim, kind, holder, place);
            if at + 1 < levels {
                finish(&mut sim, work);
            } else {
                // The one under way has its place already.
                sim.context_mut().world.get_mut::<TileWorks>().begin(work);
            }
        }
        assert_eq!(can(&sim, place, kind), None);
    }
}

/// A house is the holder of its place: whoever holds it pays for what a house built there.
#[test]
fn who_holds_the_place_holds_the_temple() {
    let mut manor = Manor::new(EXTRACTOR).with(Temple, 1);
    let heir = node(&manor.sim, EAST);
    let (place, old) = (manor.place as usize, manor.house as usize);
    let nobles = manor.world_mut::<NobleState>();
    nobles.city_holder[place] = heir;
    nobles.cash[heir as usize] = 1_000;
    manor.keep_weeks(1, 5_000);
    let cash = &manor.sim.world().get::<NobleState>().cash;
    assert_eq!(
        (cash[old], cash[heir as usize]),
        (5_000, 1_000 - TEMPLE_WEEK)
    );
}

#[test]
fn an_empty_place_divides_by_nothing() {
    let mut manor = Manor::new(EXTRACTOR).with(Temple, 1).with(Wall, 1);
    let place = manor.place as usize;
    let people = manor.world_mut::<HouseholdState>();
    (people.population[place], people.income_per_head[place]) = (0, 0);
    manor.keep_weeks(3, 0);
    let ctx = manor.sim.context();
    assert_eq!(
        causes(&ctx.world, &ctx.services, manor.place),
        Causes::default()
    );
    assert_eq!(collected_at(&ctx.world, &ctx.services, manor.place, 0), 0);
    set_turn(&mut manor.sim, 12);
    manor.sim.step().unwrap();
    assert_eq!(manor.sim.world().get::<Discontent>().figure[place], 0);
}

/// A house's own building ends like its road: in the week its site is done.
#[test]
fn a_house_opens_its_temple_when_the_site_is_done() {
    let mut manor = Manor::new(EXTRACTOR);
    let holder = WorkHolder::House(manor.house);
    let mut work = level(&manor.sim, Temple, holder, manor.place);
    work.finished_by = 2;
    manor.world_mut::<TileWorks>().begin(work);
    manor.keep_weeks(1, 0);
    assert_eq!(manor.strength(Temple), 0);
    manor.keep_weeks(1, 0);
    assert_eq!(
        manor.strength(Temple),
        1_000,
        "its upkeep begins the week after"
    );
    let finished = BuildingFinished {
        kind: Temple as u8,
        place: manor.place,
        turn: 2,
    };
    assert_eq!(manor.events::<BuildingFinished>(), [finished]);
}

/// A loaded building stands where its kind may stand, and no kind passes its levels.
#[test]
fn a_wrong_building_is_refused() {
    let loads = |kind, holder: fn(i32) -> WorkHolder, place: &str, tile: Option<u32>, levels| {
        let mut sim = systems_of(&LandMap::new(&[]), &[]);
        let place = node(&sim, place);
        for _ in 0..levels {
            let mut work = level(&sim, kind, holder(place), place);
            if let Some(tile) = tile {
                work = level_on(&sim, kind, holder(place), (place, tile));
            }
            finish(&mut sim, work);
        }
        let s = &sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).is_ok()
    };
    let house = WorkHolder::House;
    assert!(loads(Temple, house, MIDDLE, None, 3));
    assert!(!loads(Temple, house, MIDDLE, None, 4));
    assert!(!loads(Temple, |_| WorkHolder::Player, MIDDLE, None, 1));
    assert!(
        !loads(Temple, house, MIDDLE, Some(35), 1),
        "beside its town"
    );
    assert!(loads(Wall, house, MIDDLE, None, 2));
    assert!(!loads(Wall, house, VILLAGE, None, 1), "a village");
    assert!(loads(Checkpoint, house, MIDDLE, Some(21), 1));
    assert!(
        !loads(Checkpoint, house, MIDDLE, Some(21), 2),
        "one tile, one post"
    );
    assert!(
        !loads(Checkpoint, house, MIDDLE, Some(17), 1),
        "in another's land"
    );
}
