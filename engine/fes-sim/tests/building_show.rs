//! What stands shows for whom it belongs to (building race design BK5, BK6, BB1 and BB4).
use crate::buildings::{finish, level, level_on};
use crate::common::assert_saved_and_loaded;
use crate::common::land::{LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::splendour::Show;
use crate::lord_works::{Manor, IMPROVER, KEEP, MATCHER};
use fes_core::QualityGrade::{High, Mid};
use fes_sim::agents::buildings::show::shown;
use fes_sim::agents::roads::RoadSystem;
use fes_sim::agents::sites::{bill, open_site, SiteSystem};
use fes_sim::agents::splendour::{Host, Row};
use fes_sim::agents::{BankState, NobleState};
use fes_sim::economy::treasure::Holder;
use fes_sim::economy::MarketStore;
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeTable, TileGround, TileWorks, Work, WorkHolder, WorkKind};
use fes_sim::Simulation;
use WorkKind::{Castle, Checkpoint, Farmland, Harbour, Highway, Mine, Paving, Temple, Villa, Wall};

/// Free tiles in the middle region.
const FREE: u32 = 21;
const WAY: [u32; 3] = [20, 21, 22];

fn shows(sim: &Simulation, host: Host) -> i64 {
    let ctx = sim.context();
    shown(&ctx.world, &ctx.services, host)
}

/// A work on some tiles that starts at a place.
fn work_on(sim: &Simulation, kind: WorkKind, holder: WorkHolder, from: i32, tiles: &[u32]) -> Work {
    let ground = TileGround::of(&sim.context().services).unwrap();
    ground.work(kind, tiles.to_vec(), holder, (from, from), 0)
}

impl Manor {
    fn host(&self) -> Host {
        Host::House(self.house)
    }

    fn built(&mut self, kind: WorkKind, holder: WorkHolder) {
        let work = level_on(&self.sim, kind, holder, (self.place, FREE));
        finish(&mut self.sim, work);
    }

    fn shows(&self) -> i64 {
        shows(&self.sim, self.host())
    }

    /// Sets the price of a good of the middle grade on every market, in permille of its base.
    fn dear(&mut self, good: &str, permille: i64) {
        self.stock_of(good);
        let services = &self.sim.context().services;
        let good = services.database.try_get_good(good, Mid).unwrap();
        let nodes = services.get::<NodeTable>().count();
        let markets = self.sim.world().get::<MarketStore>();
        let cells = (0..nodes).filter_map(|node| markets.try_find_cell(node, good.0));
        for cell in cells.collect::<Vec<_>>() {
            let price = &mut self.world_mut::<MarketStore>().price[cell];
            *price = (i64::from(*price) * permille / 1000) as i32;
        }
    }
}

#[test]
fn the_weights_of_the_spec() {
    let one = |kind| {
        let mut manor = Manor::new(MATCHER);
        let own = manor.own();
        manor.built(kind, own);
        manor.shows()
    };
    let kinds = [Castle, Villa, Temple, Wall, Checkpoint, Farmland];
    let farm = Manor::new(MATCHER);
    let config = &farm.sim.context().services.database.config;
    let farm = config.state_farmland_cost / 4;
    assert_eq!(
        kinds.map(one),
        [600_000, 300_000, 250_000, 200_000, 15_000, farm]
    );
    assert_eq!([Mine, Harbour, Highway].map(one), [0; 3], "a state's");

    let mut manor = Manor::new(MATCHER);
    let own = manor.own();
    let road = work_on(&manor.sim, Paving, own, manor.place, &WAY);
    finish(&mut manor.sim, road);
    assert_eq!(manor.shows(), 3_750);
    for kind in [Castle, Castle, Temple] {
        manor.built(kind, own);
    }
    assert_eq!(manor.shows(), 1_453_750, "they add up");
}

/// The stone of one of them costs four tenths more; both have a temple of three levels at last.
#[test]
fn twice_the_price_paid_the_same_splendour() {
    let temple = |permille| {
        let mut manor = Manor::new(IMPROVER);
        let work = level(&manor.sim, Temple, manor.own(), manor.place);
        let ctx = manor.sim.context_mut();
        open_site(&mut ctx.world, &ctx.services, work);
        let mut paid = 0;
        for _ in 0..16 {
            for good in ["cut_stone", "brick", "lumber"] {
                manor.dear(good, permille);
            }
            manor.spare(1_000_000);
            manor.week();
            paid += KEEP + 1_000_000 - manor.cash();
        }
        assert!(manor.work().unwrap().finished);
        (paid, manor.shows())
    };
    let ((cheap, shown), (dear, same)) = (temple(1_000), temple(1_400));
    assert!(dear > cheap + 50_000, "{cheap} and {dear}");
    assert_eq!((shown, same), (250_000, 250_000));
}

#[test]
fn what_decays_shows_less() {
    let mut manor = Manor::new(MATCHER);
    let own = manor.own();
    let mut wall = level(&manor.sim, Wall, own, manor.place);
    wall.condition = 500;
    finish(&mut manor.sim, wall);
    assert_eq!(manor.shows(), 100_000);
    let turn = manor.sim.turn() + 1;
    let mut castle = level(&manor.sim, Castle, own, manor.place);
    castle.condition = 5;
    finish(&mut manor.sim, castle);
    assert_eq!(manor.shows(), 103_000);
    // Nobody pays a week: the wall loses five, the castle all that is left.
    manor.world_mut::<NobleState>().cash.fill(0);
    set_turn(&mut manor.sim, turn);
    run_alone(&mut RoadSystem, manor.sim.context_mut()).unwrap();
    assert_eq!(manor.shows(), 99_000);
}

/// Four times the size: the price, the bill, the upkeep and the splendour, in the same weeks.
#[test]
fn the_kings_castle_is_four_times_as_large() {
    let of = |place, kind| {
        let mut manor = Manor::of(&LandMap::new(&[]), place, MATCHER);
        let own = manor.own();
        let work = level_on(&manor.sim, kind, own, (manor.place, FREE));
        let bill = bill(&manor.sim.context().services, &work);
        finish(&mut manor.sim, work);
        manor.spare(0);
        let turn = manor.sim.turn() + 1;
        set_turn(&mut manor.sim, turn);
        run_alone(&mut RoadSystem, manor.sim.context_mut()).unwrap();
        let upkeep = KEEP - manor.cash();
        let stone = bill.goods[0].1;
        (manor.shows(), bill.price, bill.weeks, stone, upkeep)
    };
    assert_eq!(of(MIDDLE, Castle), (600_000, 600_000, 26, 138, 231));
    assert_eq!(of(WEST, Castle), (2_400_000, 2_400_000, 26, 554, 923));
    assert_eq!(of(WEST, Villa).0, 1_200_000);
    assert_eq!(of(WEST, Temple).0, 250_000, "what serves is not larger");
}

/// A king who copies a neighbour begins what he can pay for at his size.
#[test]
fn a_king_saves_for_his_size() {
    let price = |kind| {
        let mut king = Manor::of(&LandMap::new(&[]), WEST, MATCHER);
        let neighbour = king.house_of(MIDDLE);
        king.saw(kind, neighbour, MIDDLE, king.sim.turn());
        king.choice().map(|(work, price)| (work.kind(), price))
    };
    assert_eq!(price(Castle), Some((Castle, 2_400_000)));
    assert_eq!(price(Temple), Some((Temple, 500_000)));
    let mut king = Manor::of(&LandMap::new(&[]), WEST, MATCHER);
    let neighbour = king.house_of(MIDDLE);
    king.saw(Villa, neighbour, MIDDLE, 51);
    king.set_aside(1_200_000);
    king.review(1_200_000);
    let site = king
        .work()
        .and_then(|work| work.site.as_ref())
        .expect("a site");
    assert_eq!(
        (site.price, site.weeks, king.promised()),
        (1_200_000, 16, 1_200_000)
    );
}

#[test]
fn what_the_state_paid_shows_for_nobody() {
    let mut show = Show::new();
    let hosts = |show: &Show| {
        let places = [WEST, MIDDLE, VILLAGE, EAST].map(|place| show.at(place));
        let nodes = show.sim.context().services.get::<NodeTable>();
        let houses = show.sim.world().get::<NobleState>().houses(nodes);
        let houses: Vec<Host> = houses.map(Host::House).collect();
        let places = places.map(Host::Place).into_iter();
        let others = (0..2).flat_map(|n| [Host::Player(n), Host::Owner(n)]);
        houses.into_iter().chain(places).chain(others)
    };
    let before: Vec<i64> = hosts(&show).map(|host| show.figure(host)).collect();
    for holder in [WorkHolder::Nation(0), WorkHolder::Nobody] {
        let middle = show.at(MIDDLE);
        let road = work_on(&show.sim, Paving, holder, middle, &WAY);
        finish(&mut show.sim, road);
    }
    for kind in [Temple, Wall] {
        let work = level(&show.sim, kind, WorkHolder::Nation(0), show.at(WEST));
        finish(&mut show.sim, work);
    }
    let after: Vec<i64> = hosts(&show).map(|host| show.figure(host)).collect();
    assert_eq!(after, before);
}

/// It goes with the place, and keeps the size it was built in.
#[test]
fn a_new_lord_shines_with_what_he_found() {
    let mut manor = Manor::new(MATCHER);
    let (own, place) = (manor.own(), manor.place as usize);
    manor.built(Castle, own);
    let king = {
        let nodes = manor.sim.context().services.get::<NodeTable>();
        nodes.ancestor_at(manor.place, fes_core::WorldLevel::Nation)
    };
    manor.world_mut::<NobleState>().city_holder[place] = king;
    assert_eq!(manor.shows(), 0);
    assert_eq!(shows(&manor.sim, Host::House(king)), 600_000);
    manor.world_mut::<NobleState>().city_holder[place] = -1;
    assert_eq!(shows(&manor.sim, Host::House(king)), 0, "nobody holds it");
}

/// In the nation where it starts.
#[test]
fn the_player_shines_for_his_road() {
    let road = |from, kind| {
        let mut show = Show::new();
        let from = show.at(from);
        let road = work_on(&show.sim, kind, WorkHolder::Player, from, &WAY);
        finish(&mut show.sim, road);
        [0, 1].map(|nation| show.figure(Host::Player(nation)))
    };
    assert_eq!(road(MIDDLE, Paving), [3_750, 0]);
    assert_eq!(road(EAST, Paving), [0, 3_750]);
    assert_eq!(road(EAST, WorkKind::Road), [0, 3_750]);
}

#[test]
fn a_site_shows_nothing_yet() {
    let mut manor = Manor::new(IMPROVER);
    let work = level(&manor.sim, Castle, manor.own(), manor.place);
    let ctx = manor.sim.context_mut();
    open_site(&mut ctx.world, &ctx.services, work);
    for good in ["cut_stone", "lumber", "furniture"] {
        manor.stock_of(good);
    }
    manor.spare(1_000_000);
    manor.week();
    assert_eq!((manor.steps().0, manor.shows()), (1, 0));
}

/// The week adds them to goods and treasure, and the quarter closes on them.
#[test]
fn it_stands_beside_goods_and_treasure() {
    let mut show = Show::new();
    let middle = show.at(MIDDLE);
    let host = Host::House(middle);
    let worth = show.keeps(Holder::Noble(middle), "argen", Mid, 5);
    show.buys(host, "luneth_silk", High, 1);
    let silk = show.figure(host) - worth / 4;
    assert!(silk > 0);
    let wall = level(&show.sim, Wall, WorkHolder::House(middle), middle);
    finish(&mut show.sim, wall);
    assert_eq!(show.figure(host), silk + worth / 4 + 200_000);
    *show.row_mut(host) = Row::default();
    show.close();
    let row = show.row(host);
    assert_eq!(row.quarters[0], (worth / 4 + 200_000 + 6) / 13);
    assert_eq!((row.used, row.lasting), (0, 0), "nothing of it fades");
    assert_saved_and_loaded(&show.sim);
}

/// BB1: stone for one of them, whichever was begun first.
#[test]
fn what_serves_buys_before_what_shows() {
    let built = |first, second| {
        let mut manor = Manor::new(IMPROVER);
        let ground = |manor: &Manor, kind, place| level(&manor.sim, kind, manor.own(), place);
        for kind in [first, second] {
            let work = Work {
                holder: WorkHolder::Nation(0),
                ..ground(&manor, kind, manor.place)
            };
            let ctx = manor.sim.context_mut();
            open_site(&mut ctx.world, &ctx.services, work);
        }
        manor.world_mut::<BankState>().reserve.fill(10_000_000);
        for good in ["brick", "lumber", "furniture"] {
            manor.stock_of(good);
        }
        manor.stone(6);
        let turn = manor.sim.turn() + 1;
        set_turn(&mut manor.sim, turn);
        run_alone(&mut SiteSystem, manor.sim.context_mut()).unwrap();
        let works = manor.sim.world().get::<TileWorks>();
        let steps = |kind| {
            let site = works.sites().find(|(work, _)| work.kind == kind);
            site.unwrap().1.steps
        };
        (steps(first), steps(second))
    };
    assert_eq!(built(Castle, Temple), (0, 1));
    assert_eq!(built(Temple, Castle), (1, 0));
}

impl Manor {
    /// So many cut stones lie on one market of its place, and none elsewhere.
    fn stone(&mut self, units: i32) {
        self.stock_of("cut_stone");
        let services = &self.sim.context().services;
        let good = services.database.try_get_good("cut_stone", Mid).unwrap();
        let nodes = services.get::<NodeTable>().count();
        let markets = self.sim.world().get::<MarketStore>();
        let cells = (0..nodes).filter_map(|node| markets.try_find_cell(node, good.0));
        let own = markets.try_find_cell(self.place as usize, good.0);
        for cell in cells.collect::<Vec<_>>() {
            let units = if Some(cell) == own { units } else { 0 };
            crate::common::set_market_offer(&mut self.sim, cell, units);
        }
    }
}
