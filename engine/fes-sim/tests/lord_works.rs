//! What a house builds from its own purse (dispositions design G4, G5 and G7, plan P-g and P-h; its
//! coins: building race plan K-h).
use crate::common::fiscal::{set_short, systems_of};
use crate::common::land::{node, LandMap, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, build_written_roads, coin_gap, set_market_offer};
use fes_core::{QualityGrade, RouteTerrain};
use fes_data::RoadGrade;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::development::StateProject;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::investing;
use fes_sim::agents::local_rule::works::{choose, LocalWork, Payback};
use fes_sim::agents::local_rule::{keep, LocalRule, LocalRuleSystem};
use fes_sim::agents::places::project_kind;
use fes_sim::agents::roads::{RoadBuilt, RoadLost, RoadSystem};
use fes_sim::agents::sites::{promised, SiteSystem};
use fes_sim::agents::{DevelopmentState, NobleState};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::{dispatch_alone, run_alone};
use fes_sim::views::{map_tiles, MapWorkHolder};
use fes_sim::world::{
    Component, NodeTable, RouteTable, TileGround, TileRoads, TileWorks, Work, WorkHolder, WorkKind,
};
use fes_sim::Simulation;
use TransferKind::{Construction, Wage};

pub const IMPROVER: u8 = 0;
pub const EXTRACTOR: u8 = 1;
pub const MATCHER: u8 = 2;
const EAST_VILLAGE: &str = "x_n2_r1_c1_v1";
/// A house keeps three quarters of it.
const INCOME: i64 = 52_000;
pub const KEEP: i64 = 39_000;
/// Two tiles of the way from Middle City to West City are its own and unpaved; the one between
/// them is paved.
pub const WAY: [u32; 2] = [22, 20];
const BETWEEN: usize = 21;
const PRICE: i64 = 10_000;

/// A world in which nothing moves by itself, and one house of it. No house has more than it keeps.
pub struct Manor {
    pub sim: Simulation,
    pub house: i32,
    pub place: i32,
}

impl Manor {
    pub fn new(kind: u8) -> Self {
        Self::of(&LandMap::new(&[]), MIDDLE, kind)
    }

    pub fn of(map: &LandMap, place: &str, kind: u8) -> Self {
        Self::living(systems_of(map, &[]), place, kind)
    }

    pub fn living(mut sim: Simulation, place: &str, kind: u8) -> Self {
        let place = node(&sim, place);
        let world = &mut sim.context_mut().world;
        world.get_mut::<Dispositions>().ruling.fill(kind);
        world.get_mut::<LocalRule>().income_last.fill(INCOME);
        world.get_mut::<LocalRule>().supply_last.fill(1_000);
        let nobles = world.get_mut::<NobleState>();
        nobles.cash.fill(KEEP);
        let holder = nobles.city_holder[place as usize];
        let house = if holder < 0 { place } else { holder };
        let config = &sim.context().services.database.config;
        assert_eq!(keep(sim.world(), config, house), KEEP);
        Self { sim, house, place }
    }

    pub fn world_mut<C: Component>(&mut self) -> &mut C {
        self.sim.context_mut().world.get_mut::<C>()
    }

    pub fn cash(&self) -> i64 {
        self.sim.world().get::<NobleState>().cash[self.house as usize]
    }

    /// Leaves the house so many coins above its keep.
    pub fn spare(&mut self, coins: i64) {
        let house = self.house as usize;
        self.world_mut::<NobleState>().cash[house] = KEEP + coins;
    }

    pub fn aside(&self) -> i64 {
        self.sim.world().get::<LocalRule>().set_aside[self.house as usize]
    }

    pub fn set_aside(&mut self, coins: i64) {
        let house = self.house as usize;
        self.world_mut::<LocalRule>().set_aside[house] = coins;
    }

    /// The week of the quarter in which the house places its coins.
    pub fn invest(&mut self) {
        let week = self.house % 13;
        set_turn(&mut self.sim, week);
        investing::step(self.sim.context_mut());
    }

    /// The first week of the next year, with so many coins above the keep; what is set aside then.
    pub fn review(&mut self, spare: i64) -> i64 {
        self.spare(spare);
        let year = self.sim.turn() / 52 + 1;
        set_turn(&mut self.sim, 52 * year);
        fes_sim::testing::companies::year_of_works(self.sim.context_mut());
        run_alone(&mut LocalRuleSystem, self.sim.context_mut()).unwrap();
        self.aside()
    }

    /// Plenty of stone on every market at its base price.
    pub fn stock(&mut self) {
        self.stock_of("cut_stone");
    }

    pub fn stock_of(&mut self, good: &str) {
        let services = &self.sim.context().services;
        let good = services.database.try_get_good(good, QualityGrade::Mid);
        let good = good.unwrap();
        let price = services.database.good(good).base_price;
        let nodes = services.get::<NodeTable>().count();
        let markets = self.sim.world().get::<MarketStore>();
        let cells = (0..nodes).filter_map(|node| markets.try_find_cell(node, good.0));
        for cell in cells.collect::<Vec<_>>() {
            self.world_mut::<MarketStore>().price[cell] = price;
            set_market_offer(&mut self.sim, cell, 10_000);
        }
    }

    /// A week of the sites and of the road keeper; what the house paid.
    pub fn week(&mut self) -> Vec<Record> {
        let turn = self.sim.turn() + 1;
        set_turn(&mut self.sim, turn);
        let ctx = self.sim.context_mut();
        run_alone(&mut SiteSystem, ctx).unwrap();
        run_alone(&mut RoadSystem, ctx).unwrap();
        let house = Account::Noble(self.house);
        let records = self.sim.world().journal.records().iter();
        let own = records.filter(|r| r.turn == turn && r.payer == house);
        own.copied().collect()
    }

    pub fn work(&self) -> Option<&Work> {
        let mut works = self.sim.world().get::<TileWorks>().iter();
        works.find(|work| work.holder == WorkHolder::House(self.house))
    }

    pub fn steps(&self) -> (i32, i32) {
        let site = self.work().and_then(|work| work.site.as_ref());
        site.map(|site| (site.steps, site.idle)).expect("a site")
    }

    pub fn promised(&self) -> i64 {
        promised(self.sim.world(), WorkHolder::House(self.house))
    }

    pub fn choice(&self) -> Option<(LocalWork, i64)> {
        let ctx = self.sim.context();
        let choice = choose(&ctx.world, &ctx.services, self.house)?;
        Some((choice.work, choice.price))
    }

    pub fn kind(&self) -> Option<WorkKind> {
        self.choice().map(|(work, _)| work.kind())
    }

    /// The tiles the house would pave next, and what that costs; `None` when it would show instead.
    pub fn next(&self) -> Option<(Vec<u32>, i64)> {
        match self.choice()? {
            (LocalWork::Road { tiles, .. }, price) => Some((tiles, price)),
            (work, _) if work.kind().is_for_show() => None,
            (work, _) => panic!("{work:?}"),
        }
    }

    pub fn pave(&mut self, tiles: &[u32]) {
        let roads = self.world_mut::<TileRoads>();
        for &tile in tiles {
            roads.set_grade(tile as usize, RoadGrade::Paved);
        }
    }

    /// A road work of `holder` from one place to another, due in week `finished_by`.
    pub fn paving(&self, holder: WorkHolder, from: i32, tiles: &[u32], finished_by: i32) -> Work {
        let ground = TileGround::of(&self.sim.context().services).unwrap();
        let ends = (from, node(&self.sim, WEST));
        ground.work(WorkKind::Paving, tiles.to_vec(), holder, ends, finished_by)
    }

    /// A work that ended in week `turn`.
    pub fn finished(&mut self, work: Work) {
        let world = &mut self.sim.context_mut().world;
        let (works, roads) = world.get2_mut::<TileWorks, TileRoads>();
        works.begin(work);
        works.finish(works.count() - 1, roads);
    }

    /// The way of the house is paved and in its care.
    pub fn with_road(mut self) -> Self {
        let holder = WorkHolder::House(self.house);
        self.finished(self.paving(holder, self.place, &WAY, 0));
        self
    }

    pub fn events<E: Copy + 'static>(&mut self) -> Vec<E> {
        dispatch_alone(self.sim.context_mut()).unwrap();
        let log = self.sim.context().events.turn_log().iter();
        log.filter_map(|event| event.as_any().downcast_ref::<E>().copied())
            .collect()
    }
}

pub fn paid(records: &[Record], kind: TransferKind) -> i64 {
    let of_kind = records.iter().filter(|r| r.kind == kind);
    of_kind.map(|r| r.amount).sum()
}

#[test]
fn a_house_saves_until_it_can_pay_and_then_builds() {
    let mut manor = Manor::new(IMPROVER);
    assert_eq!(manor.next(), Some((WAY.to_vec(), PRICE)));
    assert_eq!(manor.review(4_000), 3_200, "800 permille");
    assert_eq!(manor.review(7_000), 7_000, "no more than it has");
    assert!(manor.work().is_none());
    assert_eq!(manor.review(9_999), 9_999);
    assert_eq!(manor.review(11_000), PRICE, "no more than the price");
    let turn = manor.sim.turn();
    let work = manor.work().expect("a work").clone();
    assert_eq!((work.kind, work.tiles), (WorkKind::Paving, WAY.to_vec()));
    let ends = (manor.place, node(&manor.sim, WEST));
    assert_eq!(((work.from, work.to), work.finished_by), (ends, turn + 16));
    assert_eq!((manor.cash(), manor.promised()), (KEEP + 11_000, PRICE));
}

#[test]
fn a_house_builds_week_by_week_from_what_it_set_aside() {
    let mut manor = Manor::new(IMPROVER);
    manor.review(12_500);
    let (from, to, turn) = (manor.place, node(&manor.sim, WEST), manor.sim.turn() + 16);
    manor.stock();
    let (gap, had, mut spent) = (coin_gap(&manor.sim), manor.cash(), 0);
    for week in 1..=16 {
        assert!(!manor.work().unwrap().finished, "week {week}");
        let records = manor.week();
        assert!(paid(&records, Construction) > 0);
        spent += records.iter().map(|r| r.amount).sum::<i64>();
        let left = (had - spent, (PRICE - spent).max(0));
        assert_eq!((manor.cash(), manor.aside()), left, "week {week}");
    }
    assert!(manor.work().unwrap().finished);
    let roads = manor.sim.world().get::<TileRoads>();
    let grades = WAY.map(|tile| roads.grade(tile as usize));
    assert_eq!(grades, [RoadGrade::Paved; 2]);
    assert_eq!(coin_gap(&manor.sim), gap);
    assert_eq!(manor.events::<RoadBuilt>(), [RoadBuilt { from, to, turn }]);
}

#[test]
fn each_type_sets_its_part_aside() {
    let aside = |kind| {
        let mut manor = Manor::new(kind);
        let neighbour = WorkHolder::House(node(&manor.sim, VILLAGE));
        let from = node(&manor.sim, VILLAGE);
        manor.finished(manor.paving(neighbour, from, &[17], 52));
        manor.review(4_000)
    };
    // The extractor has no toll here and saves for a villa.
    assert_eq!(
        [IMPROVER, MATCHER, EXTRACTOR].map(aside),
        [3_200, 2_000, 1_600]
    );
}

#[test]
fn a_request_that_took_the_coins_puts_the_work_off() {
    let mut manor = Manor::new(IMPROVER);
    assert_eq!(manor.review(11_000), 8_800);
    assert_eq!(manor.review(1_000), 1_000, "a town spent the rest");
    assert_eq!(manor.review(-500), 0, "and then some of the keep");
    assert!(manor.work().is_none());
    assert_eq!(manor.review(12_500), PRICE);
    assert!(manor.work().is_some());
}

/// The sum stays promised to the site, which waits for coins above the keep.
#[test]
fn a_site_waits_when_the_coins_are_gone() {
    let mut manor = Manor::new(IMPROVER);
    manor.stock();
    manor.review(12_500);
    manor.week();
    let (aside, promised) = (manor.aside(), manor.promised());
    assert!(aside > 0 && aside < PRICE);
    assert_eq!((manor.steps(), promised), ((1, 0), PRICE * 15 / 16));
    // A town took all there was.
    manor.spare(-KEEP);
    assert!(manor.week().is_empty());
    manor.spare(0);
    assert!(manor.week().is_empty(), "the keep is not for building");
    assert_eq!((manor.steps(), manor.aside()), ((1, 2), aside));

    assert_eq!(manor.review(0), 0, "nothing is left to set aside");
    assert_eq!(manor.review(1_000), 800);
    assert_eq!(manor.review(50_000), promised, "no more than it needs");
    let begun = manor.sim.world().get::<TileWorks>().sites().count();
    assert_eq!(begun, 1, "one work at a time");
    manor.set_aside(0);
    assert!(
        !manor.week().is_empty(),
        "it lives off what is above the keep"
    );
    assert_eq!((manor.steps(), manor.aside()), ((2, 0), 0));
}

#[test]
fn a_site_given_up_leaves_the_sum_to_the_review() {
    let mut manor = Manor::new(IMPROVER);
    manor.review(12_500);
    manor.spare(-KEEP);
    for _ in 0..52 {
        manor.week();
    }
    assert!(manor.work().is_none());
    assert_eq!(manor.aside(), PRICE);
    assert_eq!(manor.review(500), 500, "it saves anew");
}

#[test]
fn three_tiles_at_most_all_in_its_own_land() {
    let tiles = |place, rows: &[&str]| {
        let mut manor = Manor::of(&LandMap::new(rows), place, IMPROVER);
        let roads = manor.world_mut::<TileRoads>();
        roads.set_grade(BETWEEN, RoadGrade::Road);
        manor.next().map(|(tiles, _)| tiles)
    };
    assert_eq!(tiles(MIDDLE, &[]), Some(vec![22, 21, 20]));
    let two = ["lord.road_tiles,2"];
    assert_eq!(tiles(MIDDLE, &two), Some(vec![22, 21]));
    assert_eq!(tiles(WEST, &[]), Some(vec![15, 16]), "a king's is his city");
    // The way to West City comes first: one tile of it is the village's.
    assert_eq!(tiles(VILLAGE, &[]), Some(vec![17]));
    let mut manor = Manor::of(&LandMap::new(&[]), VILLAGE, IMPROVER);
    manor.pave(&[17]);
    assert_eq!(manor.next(), Some((vec![18, 19], PRICE)), "then the next");
    let mut manor = Manor::of(&LandMap::new(&[]), EAST_VILLAGE, IMPROVER);
    manor.pave(&[24]);
    assert_eq!(manor.next(), None, "all of its land is paved");
}

#[test]
fn the_house_pays_the_upkeep_to_the_place() {
    let mut manor = Manor::new(MATCHER).with_road();
    let upkeep = manor.sim.context().services.database.config.road_upkeep;
    manor.spare(upkeep - KEEP);
    let records = manor.week();
    let payment = |r: &Record| (r.payee, r.amount, r.kind);
    let rows: Vec<_> = records.iter().map(payment).collect();
    assert_eq!(rows, [(Account::Households(manor.place), upkeep, Wage)]);
    assert_eq!((manor.cash(), manor.work().unwrap().condition), (0, 1_000));
}

#[test]
fn an_unpaid_road_decays_and_is_lost() {
    let map = LandMap::new(&["road.decay_permille,500"]);
    let mut manor = Manor::of(&map, MIDDLE, MATCHER).with_road();
    let upkeep = manor.sim.context().services.database.config.road_upkeep;
    manor.spare(upkeep - 1 - KEEP);
    assert!(manor.week().is_empty());
    assert_eq!(manor.work().unwrap().condition, 500);
    assert!(manor.week().is_empty());
    assert!(manor.work().is_none());
    let roads = manor.sim.world().get::<TileRoads>();
    assert!(WAY
        .iter()
        .all(|&t| roads.grade(t as usize) == RoadGrade::Road));
    let (from, to, turn) = (manor.place, node(&manor.sim, WEST), manor.sim.turn());
    assert!(manor.events().contains(&RoadLost { from, to, turn }));
}

#[test]
fn the_state_plans_first_and_only_a_road_may_cross_a_farm_tile() {
    let mut manor = Manor::new(IMPROVER);
    let (west, place) = (node(&manor.sim, WEST), manor.place);
    let mut planned = |kind, to, tile| {
        let project = StateProject {
            kind,
            nation: 0,
            node: place,
            to,
            tiles: vec![tile],
            paves: to >= 0,
            def_index: -1,
            done_turn: -1,
        };
        manor.world_mut::<DevelopmentState>().projects = vec![project];
        manor.next().map(|(tiles, _)| tiles)
    };
    assert_eq!(planned(project_kind::ROAD, west, 22), Some(vec![20]));
    assert_eq!(planned(project_kind::HIGHWAY, west, 20), Some(vec![22]));
    assert_eq!(planned(project_kind::FARMLAND, -1, 22), Some(WAY.to_vec()));
    manor.world_mut::<DevelopmentState>().projects.clear();
    let begun = manor.paving(WorkHolder::Player, place, &[22], 99);
    manor.world_mut::<TileWorks>().begin(begun);
    assert_eq!(manor.next().map(|(tiles, _)| tiles), Some(vec![20]));

    let infos = crate::common::build_sample(&[]).system_infos();
    let at = |id| infos.iter().position(|(name, ..)| *name == id).unwrap();
    assert!(at("agents.state_projects") < at("agents.local_rule"));
}

/// P-h: 10,000 and 8 years of an upkeep of 500 a week are 218,000; 8 years of half of a part of
/// 54,500 are as much.
#[test]
fn an_extractor_paves_only_where_it_takes_the_toll() {
    let config = &Manor::new(EXTRACTOR)
        .sim
        .context()
        .services
        .database
        .config
        .clone();
    let repays = |part, saved| {
        let road = Payback::of_road(PRICE, part, (saved, 1_000), config);
        road.is_in_time(config)
    };
    assert!(repays(54_500, 500));
    assert!(!repays(54_499, 500));
    assert!(!repays(54_500, 499));
    assert!(!repays(0, 1_000), "no toll");
    assert!(!repays(54_500, 0), "nothing saved");
}

/// P-h: the paving takes an eleventh off the charge of the way to West City. A paved tile costs six
/// tenths, the ends count half and one of the eight tiles is paved before: 6.6 tiles become 6.
/// 218,000 are 8 years of an eleventh of 299,750, which are three tenths of the tolls.
#[test]
fn an_extractor_paves_a_road_whose_toll_repays_it() {
    const TOLLS: i64 = 999_167;
    let tolled = |year, last| {
        let mut manor = Manor::new(EXTRACTOR);
        let region = node(&manor.sim, "x_n1_r2") as usize;
        let rule = manor.world_mut::<LocalRule>();
        (rule.toll_year[region], rule.toll_last[region]) = (year, last);
        manor
    };
    assert_eq!(tolled(0, TOLLS).next(), Some((WAY.to_vec(), PRICE)));
    assert_eq!(tolled(0, TOLLS - 1).next(), None);

    let begun = |tolls| {
        let mut manor = tolled(tolls, 0);
        let aside = manor.review(50_000);
        (aside, manor.work().map(|work| work.tiles.clone()))
    };
    assert_eq!(begun(TOLLS), (PRICE, Some(WAY.to_vec())));
    assert_eq!(begun(TOLLS - 1), (20_000, None), "a coin too little");
}

#[test]
fn a_matcher_follows_what_a_neighbour_finished_this_year() {
    const TURN: i32 = 104;
    let next = |kind, works: &[(&str, WorkKind, i32)]| {
        let mut manor = Manor::of(&LandMap::new(&[]).fertile(), MIDDLE, MATCHER);
        manor.stock_of("grain");
        set_turn(&mut manor.sim, TURN);
        for (i, &(key, work, turn)) in works.iter().enumerate() {
            let from = node(&manor.sim, key);
            let holder = match kind {
                "state" => WorkHolder::Nation(0),
                _ => WorkHolder::House(from),
            };
            let tile = 29 + i as u32;
            let made = manor.paving(holder, from, &[tile], turn);
            manor.finished(Work { kind: work, ..made });
        }
        manor.kind()
    };
    let (road, farm) = (WorkKind::Paving, WorkKind::Farmland);
    assert_eq!(next("house", &[]), None);
    assert_eq!(next("house", &[(VILLAGE, road, TURN - 51)]), Some(road));
    assert_eq!(next("house", &[(VILLAGE, road, TURN - 52)]), None);
    assert_eq!(next("state", &[(VILLAGE, road, TURN)]), None);
    let (near, far) = ("x_n1_r1_c1_v1", "x_n1_r2_c1_v1");
    let both = |a, b, later| next("house", &[(near, a, TURN - 9), (far, b, TURN - later)]);
    assert_eq!(both(farm, road, 8), Some(road), "the latest");
    assert_eq!(both(road, farm, 8), Some(farm));
    let lower = "the lower node of two in a week";
    assert_eq!(both(road, farm, 9), Some(road), "{lower}");
    assert_eq!(both(farm, road, 9), Some(farm), "{lower}");
}

/// All ways out of the matcher's place are of one kind.
#[test]
fn a_matcher_follows_along_roads_and_over_water_but_not_along_a_trail() {
    let choice = |ways: RouteTerrain| {
        let mut manor = Manor::of(&LandMap::new(&[]).fertile(), MIDDLE, MATCHER);
        manor.stock_of("grain");
        set_turn(&mut manor.sim, 104);
        let from = node(&manor.sim, VILLAGE);
        let made = manor.paving(WorkHolder::House(from), from, &[29], 104);
        manor.finished(made);
        let routes = manor.sim.context_mut().services.get_mut::<RouteTable>();
        for route in routes.out_of(manor.place as usize).to_vec() {
            routes.terrain[route as usize] = ways as u8;
        }
        manor.choice().is_some()
    };
    let ways = [RouteTerrain::Road, RouteTerrain::Sea, RouteTerrain::Trail];
    assert_eq!(ways.map(choice), [true, true, false]);
}

#[test]
fn no_work_frees_the_sum() {
    let mut manor = Manor::new(IMPROVER);
    assert_eq!(manor.review(7_000), 5_600);
    manor.pave(&WAY);
    assert_eq!(manor.next(), None);
    assert_eq!(manor.review(7_000), 0);
    assert!(manor.work().is_none());
}

/// What is above the keep and not set aside is all a house places.
#[test]
fn what_is_set_aside_is_not_placed_as_well() {
    let safe = 2;
    let offered = |aside| {
        let mut manor = Manor::new(MATCHER);
        manor.world_mut::<Dispositions>().house.fill(safe);
        manor.spare(10_000);
        manor.set_aside(aside);
        manor.invest();
        let offers = manor.sim.context().services.get::<BondOffers>();
        offers.nobles[manor.house as usize]
    };
    assert_eq!(
        [0, 4_000, 10_000, 12_000].map(offered),
        [5_000, 3_000, 0, 0]
    );
}

/// G14: an improver builds before it helps its state; for the others it makes no difference.
#[test]
fn an_improver_lends_only_when_it_has_nothing_to_build() {
    let lent = |kind, paved: &[u32], builds: bool| {
        let mut manor = Manor::new(kind);
        if builds {
            manor.review(12_500);
        }
        manor.pave(paved);
        manor.spare(10_000);
        manor.set_aside(0);
        manor.world_mut::<LocalRule>().short_after_king[0] = 50_000;
        set_short(&mut manor.sim, 0, 50_000);
        manor.invest();
        let loans = &manor.sim.world().get::<LocalRule>().loans;
        let own = loans
            .iter()
            .filter(|l| l.lender == Account::Noble(manor.house));
        own.map(|loan| loan.principal).sum::<i64>()
    };
    assert_eq!(lent(IMPROVER, &[], false), 0, "it has a road to pave");
    assert_eq!(lent(IMPROVER, &WAY, false), 2_500);
    assert_eq!(lent(IMPROVER, &WAY, true), 0, "a work is under way");
    assert_eq!(lent(MATCHER, &[], false), 2_500);
}

#[test]
fn a_work_of_a_house_loads_again() {
    let mut manor = Manor::new(IMPROVER);
    manor.stock();
    manor.review(12_500);
    manor.week();
    assert_saved_and_loaded(&manor.sim);
    let holder = MapWorkHolder::House(manor.house);
    let shown = map_tiles(manor.sim.context()).unwrap().land.unwrap().works;
    assert_eq!(shown.iter().filter(|work| work.holder == holder).count(), 1);

    let works = manor.sim.world().get::<TileWorks>().clone();
    let own = manor.work().unwrap().clone();
    let [west, village] = [WEST, VILLAGE].map(|key| node(&manor.sim, key));
    let mut loads = |change: &dyn Fn(&mut Work), count: usize| {
        let mut other = own.clone();
        change(&mut other);
        let mut changed = TileWorks::new(manor.sim.world().get::<TileRoads>().now().len());
        let states = works.iter().filter(|work| **work != own).cloned();
        states.for_each(|work| changed.begin(work));
        for id in 0..count {
            let mut work = other.clone();
            work.site.as_mut().unwrap().id = id as i32;
            changed.begin(work);
        }
        *manor.world_mut::<TileWorks>() = changed;
        let services = &manor.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &manor.sim.save()).is_ok()
    };
    assert!(loads(&|_| {}, 1));
    assert!(!loads(&|_| {}, 2), "one work at a time");
    assert!(!loads(&|work| work.from = village, 1), "not its place");
    for wrong in [1_000, 0, west, -5] {
        let holder = WorkHolder::House(wrong);
        assert!(!loads(&|work| work.holder = holder, 1), "no house {wrong}");
    }
    assert!(
        !loads(&|work| work.kind = WorkKind::Highway, 1),
        "a royal work"
    );
}

#[test]
fn a_sum_below_nothing_is_refused() {
    let mut manor = Manor::new(IMPROVER);
    let services = &manor.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    manor.set_aside(-1);
    assert!(Simulation::load(db, map, &manor.sim.save()).is_err());
}

#[test]
fn without_tiles_nothing_is_built() {
    let mut sim = build_written_roads(&[]);
    let world = &mut sim.context_mut().world;
    world.get_mut::<Dispositions>().ruling.fill(IMPROVER);
    world.get_mut::<NobleState>().cash.fill(1_000_000_000);
    set_turn(&mut sim, 52);
    fes_sim::testing::companies::year_of_works(sim.context_mut());
    run_alone(&mut LocalRuleSystem, sim.context_mut()).unwrap();
    let aside = &sim.world().get::<LocalRule>().set_aside;
    assert!(aside.iter().all(|&coins| coins == 0));
    assert!(sim.world().try_get::<TileWorks>().is_none());
}
