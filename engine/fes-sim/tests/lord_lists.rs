//! What houses and kings build by their type (building race design BC1, BC4 and BC5; plan K-t and
//! K-u).
use crate::buildings::{finish, level, level_on};
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, saved_and_loaded};
use crate::lord_works::{Manor, EXTRACTOR, IMPROVER, KEEP, MATCHER};
use fes_core::RouteTerrain;
use fes_data::SimulationConfig;
use fes_sim::agents::buildings::{strength, BuildingFinished, BuildingState};
use fes_sim::agents::development::StateProject;
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::local_rule::lists::{next_is_show, soonest, wall_gain, Candidate};
use fes_sim::agents::local_rule::works::{LocalWork, Payback};
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::nobles::collect_tax;
use fes_sim::agents::places::project_kind;
use fes_sim::agents::sites::SiteSystem;
use fes_sim::agents::state_projects::{StateProjectFinished, StateProjectSystem};
use fes_sim::agents::{BankState, DevelopmentState, NobleState};
use fes_sim::stats::Account;
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeTable, RouteTable, TileWorks, Work, WorkHolder, WorkKind};
use WorkKind::{Castle, Checkpoint, Farmland, Paving, Road, Temple, Villa, Wall};

const MIDDLE_VILLAGE: &str = "x_n1_r2_c1_v1";
/// North and south at the edge of the middle region; from neither the other is seen.
const NORTH: u32 = 7;
const SOUTH: u32 = 2 * 14 + 9;
/// At the edge of the west region, which is the king's.
const ROYAL: u32 = 4;
const TURN: i32 = 104;

fn config(manor: &Manor) -> SimulationConfig {
    manor.sim.context().services.database.config.clone()
}

impl Manor {
    pub(crate) fn figure(&mut self, figure: i32) {
        self.world_mut::<Discontent>().figure.fill(figure);
    }

    /// What its house got from its place last year.
    pub(crate) fn taxed(&mut self, coins: i64) {
        let place = self.place as usize;
        self.world_mut::<BuildingState>().house_tax_last[place] = coins;
    }

    fn slipped(&mut self, tolls: &[(u32, i64)]) {
        let books = &mut self.world_mut::<BuildingState>().untolled_last;
        *books = tolls.iter().copied().collect();
    }

    /// A level its house or the state finished at its place.
    fn has(&mut self, kind: WorkKind, holder: WorkHolder) {
        let work = level(&self.sim, kind, holder, self.place);
        finish(&mut self.sim, work);
    }

    pub(crate) fn own(&self) -> WorkHolder {
        WorkHolder::House(self.house)
    }

    /// The one that holds a place: in East City that is its king.
    pub(crate) fn house_of(&self, place: &str) -> WorkHolder {
        let (ctx, place) = (self.sim.context(), node(&self.sim, place));
        let nodes = ctx.services.get::<NodeTable>();
        WorkHolder::House(ctx.world.get::<NobleState>().house_at(nodes, place))
    }

    /// A work of any kind that the house of a place, or a state, finished in week `turn`.
    pub(crate) fn saw(&mut self, kind: WorkKind, holder: WorkHolder, place: &str, turn: i32) {
        let place = node(&self.sim, place);
        let work = level(&self.sim, kind, holder, place);
        let finished_by = turn;
        finish(
            &mut self.sim,
            Work {
                finished_by,
                ..work
            },
        );
    }
}

fn planned(kind: u8, node: i32, tile: u32) -> StateProject {
    StateProject {
        kind,
        nation: 0,
        node,
        to: -1,
        tiles: vec![tile],
        paves: false,
        def_index: -1,
        done_turn: -1,
    }
}

#[test]
fn an_improver_feeds_then_calms_then_paves() {
    let kind = |land: LandMap, supply, figure| {
        let mut manor = Manor::of(&land, MIDDLE, IMPROVER);
        manor.stock_of("grain");
        manor.world_mut::<LocalRule>().supply_last.fill(supply);
        manor.figure(figure);
        manor.kind()
    };
    let fields = || LandMap::new(&[]).fertile();
    assert_eq!(kind(fields(), 899, 301), Some(Farmland));
    assert_eq!(kind(fields(), 900, 301), Some(Temple));
    assert_eq!(kind(fields(), 900, 300), Some(Paving));
    let bare = LandMap::new(&[]);
    assert_eq!(kind(bare, 899, 301), Some(Temple), "no field to found");
}

#[test]
fn three_temples_and_no_fourth() {
    let mut manor = Manor::new(IMPROVER);
    manor.figure(301);
    let own = manor.own();
    for holder in [own, WorkHolder::Nation(0)] {
        assert_eq!(manor.kind(), Some(Temple));
        manor.has(Temple, holder);
    }
    let Some((LocalWork::Building { tile, .. }, price)) = manor.choice() else {
        panic!("no third temple");
    };
    assert_eq!(price, 500_000);
    let of_state = planned(project_kind::TEMPLE, manor.place, tile);
    manor.world_mut::<DevelopmentState>().projects = vec![of_state];
    assert_eq!(manor.kind(), Some(Paving), "the state planned the third");
    manor.world_mut::<DevelopmentState>().projects.clear();
    manor.has(Temple, own);
    assert_eq!(manor.kind(), Some(Paving));
}

/// 3,000,000 at 410 were collected of 3,773,585; with a wall they are 3,158,018.
#[test]
fn a_wall_pays_in_an_angry_town_only() {
    let config = config(&Manor::new(EXTRACTOR));
    let gain = |figure, strength| wall_gain(3_000_000, figure, strength, &config);
    assert_eq!(gain(410, 0), 158_018);
    assert_eq!(gain(60, 0), 0, "it takes more than it keeps");
    assert_eq!(gain(0, 0), 0);
    assert!(gain(435, 1_000) > gain(410, 0), "on what is left");
    assert_eq!(wall_gain(0, 410, 0, &config), 0);
    let years = |gain| Payback::of_building(800_000, 16_016, gain).years(&config);
    assert_eq!(years(gain(410, 0)), Some(6));
    assert_eq!(
        [116_016, 116_015, 16_016, 0].map(years),
        [Some(8), None, None, None]
    );

    let kind = |place, figure, tax| {
        let mut manor = Manor::of(&LandMap::new(&[]), place, EXTRACTOR);
        manor.figure(figure);
        manor.taxed(tax);
        manor.kind()
    };
    assert_eq!(kind(MIDDLE, 410, 3_000_000), Some(Wall));
    assert_eq!(kind(MIDDLE, 60, 3_000_000), Some(Villa), "nothing pays");
    let late = "105,345 a year without its upkeep: over 8 years with it";
    assert_eq!(kind(MIDDLE, 410, 2_000_000), Some(Villa), "{late}");
    assert_ne!(kind(VILLAGE, 410, 3_000_000), Some(Wall));
    assert_eq!(
        kind(WEST, 410, 3_000_000),
        Some(Villa),
        "the state walls the king's"
    );
}

#[test]
fn an_extractor_takes_the_soonest_return() {
    let config = config(&Manor::new(EXTRACTOR));
    let candidate = |kind, tile, price: i64, gain| Candidate {
        place: 0,
        work: LocalWork::Building { kind, tile },
        payback: Payback::of_building(price, 0, gain),
    };
    let taken = |candidates: &[Candidate]| {
        let first = soonest(candidates.iter().cloned(), &config)?;
        candidates.iter().position(|candidate| *candidate == first)
    };
    let years = [7, 3, 5, 9].map(|years| candidate(Wall, 1, years * 100, 100));
    assert_eq!(taken(&years), Some(1));
    assert_eq!(taken(&years[2..]), Some(0));
    assert_eq!(taken(&years[3..]), None, "never");
    // All of these take two years.
    let alike = [
        candidate(Wall, 1, 200, 100),
        candidate(Checkpoint, 2, 199, 100),
        candidate(Checkpoint, 1, 199, 100),
        candidate(Wall, 9, 199, 100),
    ];
    assert_eq!(taken(&alike), Some(3), "the cheaper, then the lower kind");
    assert_eq!(taken(&alike[..3]), Some(2), "the lower tile");
}

/// The first pays, and what shows comes after what pays.
#[test]
fn an_extractor_pays_and_shows_in_turns() {
    let mut manor = Manor::new(EXTRACTOR);
    let (own, house) = (manor.own(), manor.house);
    let shows = |manor: &Manor| next_is_show(manor.sim.world().get(), house);
    assert!(!shows(&manor));
    let mut turns = Vec::new();
    for (week, kind) in (1..).zip([Wall, Villa, Farmland, Castle, Paving]) {
        manor.saw(kind, own, MIDDLE, week);
        manor.saw(Castle, WorkHolder::House(house - 1), WEST, week);
        turns.push(shows(&manor));
    }
    assert_eq!(turns, [true, false, true, false, true]);
    manor.figure(410);
    manor.taxed(3_000_000);
    assert_eq!(manor.kind(), Some(Villa));
    manor.saw(Villa, own, MIDDLE, 6);
    assert_eq!(manor.kind(), Some(Wall));
}

/// The lord gets three tenths of the toll: of 90,000 a year the price comes back in 3 years.
#[test]
fn the_checkpoint_stands_where_most_slips_by() {
    let choice = |place, kind, tolls: &[(u32, i64)]| {
        let mut manor = Manor::of(&LandMap::new(&[]), place, kind);
        manor.slipped(tolls);
        let choice = manor.choice().map(|(work, _)| (work.kind(), work.tile()));
        choice.filter(|(kind, _)| *kind == Checkpoint)
    };
    let two = [(NORTH, 40_000), (SOUTH, 90_000)];
    let post = |tile| Some((Checkpoint, tile));
    assert_eq!(choice(MIDDLE, EXTRACTOR, &two), post(SOUTH));
    let two = [(NORTH, 90_000), (SOUTH, 40_000)];
    assert_eq!(choice(MIDDLE, EXTRACTOR, &two), post(NORTH));
    assert_eq!(choice(MIDDLE, EXTRACTOR, &[]), None);
    assert_eq!(
        choice(MIDDLE, EXTRACTOR, &[(NORTH, 28_000)]),
        None,
        "9 years"
    );
    assert_eq!(
        choice(MIDDLE_VILLAGE, EXTRACTOR, &two),
        None,
        "no lord here"
    );
    let mut manor = Manor::new(EXTRACTOR);
    manor.slipped(&two);
    let of_state = planned(project_kind::CHECKPOINT, manor.place, NORTH);
    manor.world_mut::<DevelopmentState>().projects = vec![of_state];
    let (work, _) = manor.choice().expect("another tile that sees as much");
    assert!(work.kind() == Checkpoint && work.tile() != NORTH);
    let royal = [(ROYAL, 90_000)];
    assert_eq!(choice(WEST, EXTRACTOR, &royal), None, "the treasury's toll");
}

#[test]
fn four_checkpoints_a_territory() {
    let mut manor = Manor::new(EXTRACTOR);
    manor.slipped(&[(SOUTH, 90_000)]);
    let guard = |manor: &mut Manor, place| {
        let place = node(&manor.sim, place);
        let post = level_on(
            &manor.sim,
            Checkpoint,
            WorkHolder::Nation(0),
            (place, NORTH),
        );
        finish(&mut manor.sim, post);
    };
    for place in [MIDDLE, MIDDLE_VILLAGE, MIDDLE] {
        guard(&mut manor, place);
    }
    guard(&mut manor, WEST);
    assert_eq!(manor.kind(), Some(Checkpoint), "another's do not count");
    guard(&mut manor, MIDDLE);
    assert_eq!(manor.kind(), Some(Villa));
}

#[test]
fn a_matcher_copies_the_last_one_within_the_year() {
    let copied = |place, by, kind, turn| {
        let mut manor = Manor::of(&LandMap::new(&[]), place, MATCHER);
        set_turn(&mut manor.sim, TURN);
        let holder = manor.house_of(by);
        manor.saw(kind, holder, by, turn);
        manor.kind()
    };
    assert_eq!(copied(MIDDLE, VILLAGE, Temple, TURN - 51), Some(Temple));
    assert_eq!(copied(MIDDLE, VILLAGE, Temple, TURN - 53), None);
    assert_eq!(copied(MIDDLE, EAST, Wall, TURN), Some(Wall));
    assert_eq!(copied(VILLAGE, MIDDLE, Wall, TURN), None, "in a village");
    assert_eq!(copied(MIDDLE, EAST, Checkpoint, TURN), None, "for nothing");

    let mut manor = Manor::of(&LandMap::new(&[]), MIDDLE, MATCHER);
    set_turn(&mut manor.sim, TURN);
    manor.slipped(&[(SOUTH, 1)]);
    let east = manor.house_of(EAST);
    manor.saw(Checkpoint, east, EAST, TURN);
    assert_eq!(manor.kind(), Some(Checkpoint), "it does not count years");
}

/// It holds East City too, where the road from its own leads.
#[test]
fn a_matcher_does_not_copy_itself() {
    let mut manor = Manor::of(&LandMap::new(&[]), MIDDLE, MATCHER);
    set_turn(&mut manor.sim, TURN);
    let (house, east) = (manor.house, node(&manor.sim, EAST) as usize);
    manor.world_mut::<NobleState>().city_holder[east] = house;
    let own = manor.own();
    manor.saw(Temple, own, MIDDLE, TURN);
    assert_eq!(manor.kind(), None);
    let village = manor.house_of(VILLAGE);
    manor.saw(Wall, village, VILLAGE, TURN - 1);
    assert_eq!(manor.kind(), Some(Wall), "the last one of another");
}

/// No road leads from the village; the one other village of its nation is its rival.
#[test]
fn a_matcher_copies_its_rival_too() {
    let mut manor = Manor::of(&LandMap::new(&[]), VILLAGE, MATCHER);
    set_turn(&mut manor.sim, TURN);
    let routes = manor.sim.context_mut().services.get_mut::<RouteTable>();
    for route in routes.out_of(manor.place as usize).to_vec() {
        routes.terrain[route as usize] = RouteTerrain::Trail as u8;
    }
    let stranger = manor.house_of(MIDDLE);
    manor.saw(Temple, stranger, MIDDLE, TURN);
    assert_eq!(manor.kind(), None);
    let rival = manor.house_of(MIDDLE_VILLAGE);
    manor.saw(Temple, rival, MIDDLE_VILLAGE, TURN - 1);
    assert_eq!(manor.kind(), Some(Temple));
}

/// The first nation in the first week of a year, its treasury full; its king has a type.
struct Realm(Manor);

impl Realm {
    fn new(kind: u8, rows: &[&str]) -> Self {
        let mut manor = Manor::of(&LandMap::new(rows), WEST, MATCHER);
        let king = manor.house as usize;
        manor.world_mut::<Dispositions>().ruling[king] = kind;
        manor.world_mut::<BankState>().reserve.fill(100_000_000);
        set_turn(&mut manor.sim, TURN);
        Self(manor)
    }

    fn at(&self, place: &str) -> i32 {
        node(&self.0.sim, place)
    }

    fn figures(mut self, west: i32, middle: i32) -> Self {
        let places = [(WEST, west), (MIDDLE, middle), (EAST, 999), (VILLAGE, 999)];
        for (place, figure) in places {
            let place = self.at(place) as usize;
            self.0.world_mut::<Discontent>().figure[place] = figure;
        }
        self
    }

    /// What the state got from Middle City in the year that ends, and what slipped by.
    fn year(mut self, tax: i64, tolls: &[(u32, i64)]) -> Self {
        let place = self.at(MIDDLE) as usize;
        let books = self.0.world_mut::<BuildingState>();
        books.state_tax_year[place] = tax;
        books.untolled_year = tolls.iter().copied().collect();
        self
    }

    /// What its state plans this year: the kind and the place.
    fn plans(&mut self) -> Vec<(u8, i32)> {
        let mut system = StateProjectSystem::default();
        run_alone(&mut system, self.0.sim.context_mut()).unwrap();
        let projects = &self.0.sim.world().get::<DevelopmentState>().projects;
        let own = projects.iter().filter(|project| project.nation == 0);
        own.map(|project| (project.kind, project.node)).collect()
    }

    fn building(mut self) -> Option<(u8, i32)> {
        let mut plans = self.plans().into_iter();
        plans.find(|&(kind, _)| kind >= project_kind::TEMPLE)
    }
}

#[test]
fn each_king_plans_by_his_type() {
    use project_kind::{CHECKPOINT, TEMPLE, WALL};
    let realm = |kind| Realm::new(kind, &[]);
    let [west, middle] = [WEST, MIDDLE].map(|place| realm(IMPROVER).at(place));
    let calms = |west, middle| realm(IMPROVER).figures(west, middle).building();
    assert_eq!(calms(301, 420), Some((TEMPLE, middle)));
    assert_eq!(calms(420, 420), Some((TEMPLE, west)), "the lower node");
    assert_eq!(calms(300, 300), None);

    let earns = |tax, tolls: &[(u32, i64)]| {
        let realm = realm(EXTRACTOR).figures(410, 410);
        realm.year(tax, tolls).building()
    };
    assert_eq!(earns(3_000_000, &[]), Some((WALL, middle)));
    assert_eq!(earns(2_000_000, &[]), None, "over 8 years");
    assert_eq!(
        earns(3_000_000, &[(ROYAL, 20_000)]),
        Some((CHECKPOINT, west))
    );
    assert_eq!(
        earns(3_000_000, &[(NORTH, 90_000)]),
        Some((WALL, middle)),
        "a lord's"
    );

    let copies = |kind, nation, week| {
        let mut realm = realm(MATCHER).figures(200, 250);
        let holder = WorkHolder::Nation(nation);
        realm.0.saw(kind, holder, EAST, week);
        realm.building()
    };
    assert_eq!(copies(Temple, 1, TURN - 51), Some((TEMPLE, middle)));
    assert_eq!(copies(Wall, 1, TURN), Some((WALL, middle)));
    assert_eq!(copies(Checkpoint, 1, TURN), None, "nothing slips by");
    assert_eq!(copies(Temple, 1, TURN - 52), None);
    assert_eq!(copies(Temple, 0, TURN), None, "its own");
    assert_eq!(copies(Road, 1, TURN), None, "it plans roads anyway");
}

#[test]
fn three_works_a_year_as_before() {
    let plans = |rows: &[&str], figure| Realm::new(IMPROVER, rows).figures(figure, figure).plans();
    let is_temple = |&(kind, _): &(u8, i32)| kind == project_kind::TEMPLE;
    let without = plans(&["state.projects_per_year,2"], 0);
    assert_eq!(without.len(), 2);
    let with = plans(&["state.projects_per_year,2"], 400);
    assert_eq!(
        (with.len(), is_temple(&with[0])),
        (2, true),
        "it comes first"
    );
    assert_eq!(with[1], without[0]);
    let one = plans(&["state.projects_per_year,1"], 400);
    assert_eq!(one, with[..1]);

    // One at a time, and none that the year's part of the treasury cannot pay.
    let mut realm = Realm::new(IMPROVER, &[]).figures(400, 400);
    realm.plans();
    let world = realm.0.sim.world();
    let sites = world.get::<TileWorks>().sites();
    let begun = sites.filter(|(work, _)| work.holder == WorkHolder::Nation(0));
    assert_eq!(begun.count(), 1);
    let poor = Realm::new(
        IMPROVER,
        &[
            "state.project_share_permille,0",
            "king.project_tilt_permille,0",
        ],
    );
    assert_eq!(poor.figures(400, 400).plans(), []);
}

/// The state builds as before: its works are its own, and all hear of a new level.
#[test]
fn a_temple_of_the_state_opens() {
    let mut realm = Realm::new(IMPROVER, &["state.projects_per_year,1"]).figures(0, 400);
    let place = realm.at(MIDDLE);
    assert_eq!(realm.plans(), [(project_kind::TEMPLE, place)]);
    let manor = &mut realm.0;
    for week in 1..=16 {
        let works = manor.sim.world().get::<TileWorks>();
        assert_eq!(strength(works, place, Temple), 0, "week {week}");
        if week == 8 {
            assert_saved_and_loaded(&manor.sim);
        }
        for good in ["cut_stone", "brick", "lumber"] {
            manor.stock_of(good);
        }
        set_turn(&mut manor.sim, TURN + week);
        let ctx = manor.sim.context_mut();
        run_alone(&mut SiteSystem, ctx).unwrap();
        run_alone(&mut StateProjectSystem::default(), ctx).unwrap();
    }
    let works = manor.sim.world().get::<TileWorks>();
    assert_eq!(strength(works, place, Temple), 1_000);
    let turn = TURN + 16;
    let kind = Temple as u8;
    let finished = BuildingFinished { kind, place, turn };
    assert_eq!(manor.events::<BuildingFinished>(), [finished]);
    let node = place;
    let kind = project_kind::TEMPLE;
    let finished = StateProjectFinished { kind, node, turn };
    assert_eq!(manor.events::<StateProjectFinished>(), [finished]);
    assert_saved_and_loaded(&manor.sim);
}

/// A town in need took the coins (BM4): the site rests, and goes on when the lord has some again.
#[test]
fn a_call_for_help_stops_the_site_and_it_goes_on() {
    let mut manor = Manor::new(IMPROVER);
    manor.figure(301);
    for good in ["cut_stone", "brick", "lumber"] {
        manor.stock_of(good);
    }
    manor.review(700_000);
    let work = manor.work().expect("a temple").clone();
    assert_eq!(
        (work.kind, work.from, work.to),
        (Temple, manor.place, manor.place)
    );
    manor.week();
    assert_eq!(manor.steps(), (1, 0));
    manor.spare(-KEEP);
    assert!(manor.week().is_empty());
    assert_eq!(manor.steps(), (1, 1));
    manor.spare(600_000);
    manor.week();
    assert_eq!(manor.steps(), (2, 0));
    assert_saved_and_loaded(&manor.sim);
}

#[test]
fn a_house_has_one_site() {
    let mut manor = Manor::new(IMPROVER);
    manor.figure(301);
    let begun = |manor: &Manor| {
        let works = manor.sim.world().get::<TileWorks>();
        let of_house = |(work, _): &(&Work, _)| work.holder == manor.own();
        works.sites().filter(of_house).count()
    };
    assert_eq!(manor.review(499_999), 399_999);
    assert_eq!(begun(&manor), 0);
    assert_eq!(manor.review(5_000_000), 500_000);
    assert_eq!(begun(&manor), 1);
    manor.review(5_000_000);
    assert_eq!(begun(&manor), 1);
    let due = manor.work().unwrap().finished_by;
    assert_eq!(due, manor.sim.turn() - 52 + 16);
}

/// What a tax of a place brought the treasury and the house there, as far as it was paid.
#[test]
fn the_tax_of_a_place_is_booked_by_who_got_it() {
    let mut manor = Manor::new(EXTRACTOR);
    let [middle, village] = [MIDDLE, MIDDLE_VILLAGE].map(|place| node(&manor.sim, place));
    let had = |manor: &Manor| {
        let world = manor.sim.world();
        let houses = &world.get::<NobleState>().cash;
        let houses = [middle, village].map(|house| houses[house as usize]);
        (world.get::<BankState>().reserve[0], houses)
    };
    let mut tax = |place: i32| {
        let (state, houses) = had(&manor);
        let ctx = manor.sim.context_mut();
        let payer = Account::Households(place);
        assert!(collect_tax(&mut ctx.world, &ctx.services, place, payer, 1_000) > 0);
        let (after, now) = had(&manor);
        (after - state, [now[0] - houses[0], now[1] - houses[1]])
    };
    let (city, land) = (tax(middle), tax(village));
    assert!(city.0 > 0 && city.1[0] > 0 && land.1[0] > 0 && land.1[1] > 0);
    let books = manor.sim.world().get::<BuildingState>();
    let booked = |place: i32| {
        let place = place as usize;
        (books.state_tax_year[place], books.house_tax_year[place])
    };
    assert_eq!(
        booked(middle),
        (city.0, city.1[0]),
        "not what villages paid"
    );
    assert_eq!(booked(village), (land.0, land.1[1]));
}

#[test]
fn the_books_of_taxes_are_saved() {
    let mut manor = Manor::new(EXTRACTOR);
    let columns = |books: &BuildingState| {
        let years = [&books.state_tax_year, &books.house_tax_year];
        let last = [&books.state_tax_last, &books.house_tax_last];
        [years, last].concat().into_iter().cloned().collect()
    };
    let books = manor.world_mut::<BuildingState>();
    books.state_tax_year.fill(1);
    books.state_tax_last.fill(2);
    books.house_tax_year.fill(3);
    books.house_tax_last.fill(4);
    let before: Vec<Vec<i64>> = columns(books);
    let loaded = saved_and_loaded(&manor.sim);
    assert_eq!(columns(loaded.world().get()), before);
}

/// 26 for a wall, whoever builds it; other works of a state or a house take 16.
#[test]
fn a_building_takes_its_own_weeks() {
    let mut manor = Manor::new(EXTRACTOR);
    manor.figure(410);
    manor.taxed(3_000_000);
    manor.review(5_000_000);
    let wall = manor.work().expect("a wall");
    assert_eq!((wall.kind, wall.finished_by), (Wall, 52 + 26));

    let mut realm = Realm::new(EXTRACTOR, &["state.projects_per_year,1"]);
    realm = realm.figures(410, 410).year(3_000_000, &[]);
    realm.plans();
    let mut works = realm.0.sim.world().get::<TileWorks>().iter();
    let wall = works.find(|work| work.holder == WorkHolder::Nation(0));
    let wall = wall.expect("a wall of the state");
    assert_eq!((wall.kind, wall.finished_by), (Wall, TURN + 26));
}
