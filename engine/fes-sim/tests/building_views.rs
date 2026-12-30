//! What the player sees of buildings, sites and plans (building race design 8.7).
use crate::buildings::{finish, level};
use crate::common::fiscal::systems_of;
use crate::common::land::{node, LandMap, MIDDLE, VILLAGE, WEST};
use crate::common::set_market_offer;
use crate::common::splendour::Show;
use crate::lord_works::{Manor, EXTRACTOR, IMPROVER, MATCHER};
use fes_core::QualityGrade::Mid;
use fes_sim::agents::buildings::BuildingState;
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::sites::{bill, open_site};
use fes_sim::agents::splendour::Host;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::views::{
    dispositions, ladder, map_tiles, settlement, sites, ChestView, HouseLine, MapWorkHolder,
    NextWork, Rest, SiteView, Why,
};
use fes_sim::world::{NodeTable, TileWorks, Work, WorkHolder, WorkKind};
use WorkKind::{Castle, Farmland, Paving, Temple, Villa, Wall};

const BILL: [&str; 3] = ["cut_stone", "brick", "lumber"];

impl Manor {
    /// Its temple is under way.
    fn with_site() -> Self {
        let mut manor = Self::new(IMPROVER);
        let work = level(&manor.sim, Temple, manor.own(), manor.place);
        let ctx = manor.sim.context_mut();
        open_site(&mut ctx.world, &ctx.services, work);
        manor
    }

    fn site(&self) -> SiteView {
        let [site] = &sites(self.sim.context())[..] else {
            panic!("one site");
        };
        site.clone()
    }

    /// Nobody offers anything the temple takes.
    fn sold_out(&mut self) {
        for good in BILL {
            self.stock_of(good);
            let services = &self.sim.context().services;
            let good = services.database.try_get_good(good, Mid).unwrap();
            let nodes = services.get::<NodeTable>().count();
            let markets = self.sim.world().get::<MarketStore>();
            let cells = (0..nodes).filter_map(|node| markets.try_find_cell(node, good.0));
            for cell in cells.collect::<Vec<_>>() {
                set_market_offer(&mut self.sim, cell, 0);
            }
        }
    }

    fn page(&self) -> HouseLine {
        let mut lines = dispositions(self.sim.context()).houses.into_iter();
        let own = lines.find(|line| line.node == self.house);
        own.expect("its page")
    }

    /// Its page says that it begins this for that reason; then the year comes.
    fn does(mut self, kind: WorkKind, why: Why) {
        self.set_aside(1_234);
        let NextWork {
            kind: said, price, ..
        } = self.page().next.expect("a next work");
        let next = NextWork {
            kind: kind as u8,
            saved: 1_234,
            price,
            why,
        };
        assert_eq!((said, self.page().next), (kind as u8, Some(next)));
        self.set_aside(price);
        let aside = self.review(price);
        let mut works = self.sim.world().get::<TileWorks>().iter();
        let begun = works.find(|work| !work.finished && work.holder == self.own());
        let begun = begun.map(|work| work.kind);
        assert_eq!((begun, aside), (Some(kind), price));
        let page = self.page();
        assert_eq!(page.next, None, "it builds now");
        assert_eq!(page.work.map(|work| work.kind), Some(kind as u8));
    }
}

#[test]
fn a_site_says_what_it_lacks_and_why_it_rests() {
    let mut manor = Manor::with_site();
    let work = manor.work().unwrap();
    let goods = bill(&manor.sim.context().services, work).goods;
    let new = SiteView {
        kind: Temple as u8,
        place: manor.place,
        holder: MapWorkHolder::House(manor.house),
        steps: 0,
        weeks: 16,
        lacks: goods.clone(),
        rest: Rest::None,
    };
    assert_eq!(manor.site(), new);
    let rests = |rest| SiteView {
        rest,
        ..new.clone()
    };

    manor.sold_out();
    manor.spare(1_000_000);
    manor.week();
    assert_eq!(manor.site(), rests(Rest::Material));
    manor.spare(0);
    assert_eq!(manor.site(), rests(Rest::Material), "nothing to pay for");
    for good in BILL {
        manor.stock_of(good);
    }
    manor.spare(0);
    manor.week();
    assert_eq!(manor.site(), rests(Rest::Coins));
    manor.spare(1_000_000);
    manor.week();
    let site = manor.site();
    assert_eq!((site.steps, site.rest), (1, Rest::None));
    let fewer = site.lacks.iter().zip(&goods);
    assert!(fewer
        .clone()
        .all(|(left, all)| left.0 == all.0 && left.1 < all.1));

    let mut work = manor.work().unwrap().clone();
    let got = goods.iter().map(|&(_, units)| units).collect();
    work.site.as_mut().unwrap().got = got;
    let works = manor.world_mut::<TileWorks>();
    let at = works.iter().position(|work| work.site.is_some());
    works.give_up(at.unwrap());
    works.begin(work);
    manor.spare(0);
    manor.week();
    let site = manor.site();
    assert_eq!((site.lacks, site.rest), (vec![], Rest::Coins), "the hands");
}

#[test]
fn the_page_of_a_house_says_what_it_does_next_year() {
    let mut hungry = Manor::of(&LandMap::new(&[]).fertile(), MIDDLE, IMPROVER);
    hungry.stock_of("grain");
    hungry.world_mut::<LocalRule>().supply_last.fill(899);
    hungry.does(Farmland, Why::Hunger(899));
    let mut restless = Manor::new(IMPROVER);
    restless.figure(410);
    restless.does(Temple, Why::Discontent(410));
    Manor::new(IMPROVER).does(Paving, Why::Road);

    let mut taxing = Manor::new(EXTRACTOR);
    taxing.figure(410);
    taxing.taxed(3_000_000);
    taxing.does(Wall, Why::Payback(6));
    Manor::new(EXTRACTOR).does(Villa, Why::Rival(0));
    Manor::behind(250_000).does(Villa, Why::Rival(250_000));
    Manor::behind(350_000).does(Castle, Why::Rival(350_000));

    let mut copies = Manor::new(MATCHER);
    let village = copies.house_of(VILLAGE);
    copies.saw(Temple, village, VILLAGE, 51);
    let seen = node(&copies.sim, VILLAGE);
    copies.does(Temple, Why::Copies(seen));
    assert_eq!(Manor::new(MATCHER).page().next, None);
}

#[test]
fn the_chest_is_on_the_page_of_the_town() {
    let mut sim = systems_of(&LandMap::new(&[]), &[]);
    let town = node(&sim, MIDDLE);
    let world = &mut sim.context_mut().world;
    let player = world.get_mut::<PlayerState>();
    (player.node, player.travel_destination) = (town, -1);
    world.get_mut::<HouseholdCash>().necessity_at_base[town as usize] = 1_250;
    let books = world.get_mut::<BuildingState>();
    books.chest_given[town as usize] = 90;
    books.chest_paid[town as usize] = 20;
    assert_eq!(settlement(&sim).unwrap().chest, None, "no temple");

    let mut temple = level(&sim, Temple, WorkHolder::Nation(0), town);
    temple.condition = 500;
    finish(&mut sim, temple);
    let world = &mut sim.context_mut().world;
    world.get_mut::<BuildingState>().chest[town as usize] = 70;
    let weeks = sim
        .context()
        .services
        .database
        .config
        .buildings
        .temple_chest_weeks;
    let chest = ChestView {
        coins: 70,
        room: 1_000 * weeks / 2,
        given: 90,
        paid: 20,
    };
    assert_eq!(settlement(&sim).unwrap().chest, Some(chest));
}

#[test]
fn the_ladder_shows_the_part_of_buildings() {
    let mut show = Show::new();
    let [middle, village] = [MIDDLE, VILLAGE].map(|place| show.at(place));
    show.row_mut(Host::House(middle)).quarters[0] = 900_000;
    let villa = level(&show.sim, Villa, WorkHolder::House(middle), middle);
    finish(&mut show.sim, villa);
    let wall = level(&show.sim, Wall, WorkHolder::Nation(0), middle);
    finish(&mut show.sim, wall);
    let ctx = show.sim.context();
    let rungs = ladder(&ctx.world, &ctx.services, 0);
    let of = |house| {
        let rung = rungs.iter().find(|rung| rung.host == Host::House(house));
        rung.map(|rung| (rung.figure, rung.buildings))
    };
    assert_eq!(of(middle), Some((900_000, 300_000)));
    assert_eq!(of(village), Some((0, 0)));
}

#[test]
fn the_map_shows_level_and_condition() {
    let mut manor = Manor::new(MATCHER).with_road();
    let (own, king) = (manor.own(), manor.house_of(WEST));
    let place = node(&manor.sim, WEST);
    let built = [
        (Castle, own, manor.place, 1_000),
        (Wall, WorkHolder::Nation(0), manor.place, 700),
        (Castle, king, place, 900),
        (Castle, own, manor.place, 500),
    ];
    for (kind, holder, place, condition) in built {
        let work = level(&manor.sim, kind, holder, place);
        finish(&mut manor.sim, Work { condition, ..work });
    }
    let begun = level(&manor.sim, Castle, own, manor.place);
    let ctx = manor.sim.context_mut();
    open_site(&mut ctx.world, &ctx.services, begun);
    let works = map_tiles(manor.sim.context()).unwrap().land.unwrap().works;
    let of = |wanted: WorkKind| {
        let rows = works.iter().filter(|work| work.kind == wanted as u8);
        let rows = rows.map(|work| (work.level, work.condition, work.finished));
        rows.collect::<Vec<_>>()
    };
    let castles = [
        (1, 1_000, true),
        (1, 900, true),
        (2, 500, true),
        (3, 1_000, false),
    ];
    assert_eq!(of(Castle), castles);
    assert_eq!(of(Wall), [(1, 700, true)]);
    assert!(of(Paving).iter().all(|&(level, ..)| level == 0));
}
