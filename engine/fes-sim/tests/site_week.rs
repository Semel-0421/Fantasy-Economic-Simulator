//! A work under way buys its material and pays its hands week by week (building race design, BM2 to
//! BM4; plan K-a to K-k and K-m).
use crate::common::{
    assert_conserved, assert_saved_and_loaded, clear_market_cell,
    fiscal::raw_excess_of,
    metals::{move_coins, set_turn},
    on_tiles::{build, load, load_changed, start},
    set_market_offer,
};
use crate::lord_toll::take_in_a_nobles_land;
use fes_core::testing::free_data_dir;
use fes_core::{Fx, QualityGrade, WorldLevel};
use fes_save::{read_save, write_save};
use fes_sim::agents::development::StateProject;
use fes_sim::agents::local_rule::toll::TollParts;
use fes_sim::agents::migration_system::MigrationSystem;
use fes_sim::agents::places::project_kind;
use fes_sim::agents::production::lines::input_sources;
use fes_sim::agents::road_works::RoadPlan;
use fes_sim::agents::roads::RoadSystem;
use fes_sim::agents::sites::{can_supply, hands, open_site, promised, SiteSystem, WorkGivenUp};
use fes_sim::agents::state_projects::StateProjectSystem;
use fes_sim::agents::{BankState, DevelopmentState, FacilityTable, NobleState, PlayerState};
use fes_sim::commands::places::BuildRoad;
use fes_sim::economy::{HouseholdState, MarketStore};
use fes_sim::pipeline::System;
use fes_sim::stats::macro_accounts::lines::{boundary_line, BoundaryLine};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{
    NodeBanks, NodePorts, NodeTable, RoadDistances, RouteTable, SettlementLand, Site, TileGround,
    TileRoads, TileWorks, Work, WorkHolder, WorkKind,
};
use fes_sim::{Command, CommandResult, Simulation};
use TransferKind::{Construction, Fee, SiteGoods};

const STONE: &str = "cut_stone";
const LUMBER: &str = "lumber";
const TOOLS: &str = "hand_tools";
const HARBOUR: i64 = 1_000_000;
const FARM: i64 = 500_000;
const START: i32 = 1;

/// A world in which only the works move, a place in it with nothing of their material on offer, and
/// the coins its works are paid from.
pub(crate) struct Yard {
    pub(crate) sim: Simulation,
    pub(crate) place: i32,
    pub(crate) account: Account,
}

impl Yard {
    pub(crate) fn at(fits: impl Fn(&Simulation, i32) -> bool) -> Self {
        Self::of(build(free_data_dir()), fits)
    }

    fn of(mut sim: Simulation, fits: impl Fn(&Simulation, i32) -> bool) -> Self {
        set_turn(&mut sim, START);
        let count = sim.context().services.get::<NodeTable>().count() as i32;
        let place = (0..count).find(|&node| fits(&sim, node));
        let place = place.expect("a place that fits");
        let services = &sim.context().services;
        let nation = services.get::<NodeBanks>().nation_of(services.get(), place);
        let mut yard = Self {
            sim,
            place,
            account: Account::BankReserve(nation),
        };
        for good in [STONE, LUMBER, TOOLS] {
            yard.clear(good);
        }
        yard
    }

    /// A port whose state has just begun a harbour, with the coins for all of it.
    pub(crate) fn harbour() -> Self {
        Self::harbour_of(build(free_data_dir()))
    }

    pub(crate) fn harbour_of(sim: Simulation) -> Self {
        let mut yard = Self::of(sim, |sim, node| {
            let services = &sim.context().services;
            services.get::<NodePorts>().contains(node)
                && services.get::<NodeTable>().level_of(node) == WorldLevel::City
        });
        let land = yard.sim.context().services.get::<SettlementLand>();
        let tile = land.tile_of(yard.place).unwrap() as u32;
        let project = StateProject {
            kind: project_kind::HARBOR,
            nation: yard.nation() as i32,
            node: yard.place,
            to: -1,
            tiles: vec![tile],
            paves: false,
            def_index: -1,
            done_turn: -1,
        };
        yard.world_mut::<DevelopmentState>().projects = vec![project];
        yard.fund(HARBOUR);
        yard.states();
        assert_eq!(yard.purse(), HARBOUR, "nothing is paid ahead");
        assert_eq!(yard.site().steps, 0);
        yard
    }

    /// A village with a way to its city where the state lays out a farm.
    pub(crate) fn farm() -> Self {
        let mut yard = Self::at(|sim, node| {
            let services = &sim.context().services;
            let nodes = services.get::<NodeTable>();
            let city = nodes.parent[node as usize];
            nodes.level_of(node) == WorldLevel::Village
                && services.get::<RoadDistances>().cost(node, city) > Some(0)
        });
        let services = &yard.sim.context().services;
        let land = services.get::<SettlementLand>();
        let ground = TileGround::of(services).unwrap();
        let own =
            |&tile: &usize| land.of(tile) == yard.place && ground.tiles.node_key[tile].is_none();
        let tile = (0..ground.tiles.terrain.len()).find(own).unwrap();
        let holder = WorkHolder::Nation(yard.nation() as i32);
        let ends = (yard.place, yard.place);
        let work = ground.work(
            WorkKind::Farmland,
            vec![tile as u32],
            holder,
            ends,
            START + 16,
        );
        let ctx = yard.sim.context_mut();
        open_site(&mut ctx.world, &ctx.services.database, work);
        yard.fund(FARM);
        yard
    }

    pub(crate) fn world_mut<C: fes_sim::world::Component>(&mut self) -> &mut C {
        self.sim.context_mut().world.get_mut::<C>()
    }

    pub(crate) fn nation(&self) -> usize {
        match self.account {
            Account::BankReserve(nation) => nation as usize,
            _ => unreachable!("a work of a state"),
        }
    }

    /// The cells the place buys this good from, the nearest market and its middle grade first.
    pub(crate) fn cells(&self, good: &str) -> Vec<usize> {
        let services = &self.sim.context().services;
        let good = services.database.try_get_good(good, QualityGrade::Mid);
        let markets = self.sim.world().get::<MarketStore>();
        let nodes = services.get();
        let sources = input_sources(nodes, markets, services.get(), self.place, good.unwrap());
        sources.iter().map(|&(_, cell, _)| cell).collect()
    }

    /// The cell of the middle grade on the nearest market.
    pub(crate) fn cell(&self, good: &str) -> usize {
        self.cells(good)[0]
    }

    pub(crate) fn clear(&mut self, good: &str) {
        for cell in self.cells(good) {
            let markets = self.world_mut::<MarketStore>();
            clear_market_cell(markets, cell);
            markets.input_bid[cell] = 0;
        }
    }

    pub(crate) fn base(&self, good: &str) -> i64 {
        let markets = self.sim.world().get::<MarketStore>();
        i64::from(markets.good_base_price[markets.cell_good[self.cell(good)] as usize])
    }

    pub(crate) fn offer(&mut self, good: &str, units: i32, price: i64) {
        let cell = self.cell(good);
        self.world_mut::<MarketStore>().price[cell] = price as i32;
        set_market_offer(&mut self.sim, cell, units);
    }

    /// Plenty of everything at the base price.
    pub(crate) fn stock(&mut self) {
        for good in [STONE, LUMBER, TOOLS] {
            self.offer(good, 10_000, self.base(good));
        }
    }

    /// Nothing on offer at the base price, and no bids.
    pub(crate) fn dry(&mut self) {
        for good in [STONE, LUMBER, TOOLS] {
            self.clear(good);
            self.offer(good, 0, self.base(good));
        }
    }

    /// Another site of the same builder for the same work.
    pub(crate) fn again(&mut self) {
        let work = Work {
            site: None,
            ..self.work().unwrap().clone()
        };
        let ctx = self.sim.context_mut();
        open_site(&mut ctx.world, &ctx.services.database, work);
    }

    /// The bids for stone and lumber.
    pub(crate) fn bids(&self) -> (i32, i32) {
        (self.bid(STONE), self.bid(LUMBER))
    }

    /// What each site has, by its number.
    pub(crate) fn goods(&self) -> Vec<(i32, Vec<i32>)> {
        let sites = self.sim.world().get::<TileWorks>().sites();
        let mut goods: Vec<_> = sites.map(|(_, site)| (site.id, site.got.clone())).collect();
        goods.sort();
        goods
    }

    pub(crate) fn left(&self, good: &str) -> i32 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.shelf_units(self.cell(good))
    }

    pub(crate) fn bid(&self, good: &str) -> i32 {
        self.sim.world().get::<MarketStore>().input_bid[self.cell(good)]
    }

    pub(crate) fn purse(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation()]
    }

    /// The treasury holds just this; the difference goes to or comes from the households.
    pub(crate) fn fund(&mut self, coins: i64) {
        let (near, more) = (self.near(), coins - self.purse());
        move_coins(&mut self.sim, self.account, near, more);
    }

    /// A facility of its continent.
    pub(crate) fn near(&self) -> usize {
        let nodes = self.sim.context().services.get::<NodeTable>();
        let continent = nodes.continent[self.place as usize];
        let places = &self.sim.world().get::<FacilityTable>().node;
        let near = |&node: &i32| nodes.continent[node as usize] == continent;
        places.iter().position(near).unwrap()
    }

    pub(crate) fn week(&mut self) {
        let turn = self.sim.turn() + 1;
        set_turn(&mut self.sim, turn);
        SiteSystem.execute(self.sim.context_mut()).unwrap();
    }

    pub(crate) fn weeks(&mut self, count: i32) {
        (0..count).for_each(|_| self.week());
    }

    pub(crate) fn states(&mut self) {
        let ctx = self.sim.context_mut();
        StateProjectSystem::default().execute(ctx).unwrap();
    }

    pub(crate) fn work(&self) -> Option<&Work> {
        let mut works = self.sim.world().get::<TileWorks>().iter();
        works.find(|work| work.site.is_some())
    }

    pub(crate) fn site(&self) -> &Site {
        self.work()
            .and_then(|work| work.site.as_ref())
            .expect("a site")
    }

    pub(crate) fn site_count(&self) -> usize {
        let works = self.sim.world().get::<TileWorks>();
        works.iter().filter(|work| work.site.is_some()).count()
    }

    /// What it paid this week.
    pub(crate) fn records(&self) -> Vec<Record> {
        let turn = self.sim.turn();
        let records = self.sim.world().journal.records().iter();
        let own = records.filter(|r| r.turn == turn && r.payer == self.account);
        own.copied().collect()
    }

    pub(crate) fn paid(&self, kind: TransferKind) -> i64 {
        let own = self.records().into_iter().filter(|r| r.kind == kind);
        own.map(|r| r.amount).sum()
    }

    pub(crate) fn promised(&self) -> i64 {
        promised(self.sim.world(), WorkHolder::Nation(self.nation() as i32))
    }
}

#[test]
fn a_harbour_buys_its_part_and_pays_its_hands() {
    let mut yard = Yard::harbour();
    yard.stock();
    yard.week();
    assert_eq!(
        (yard.site().got.as_slice(), yard.site().steps),
        (&[17, 6][..], 1)
    );
    assert_eq!((yard.left(STONE), yard.left(LUMBER)), (9_983, 9_994));
    let material = 17 * yard.base(STONE) + 6 * yard.base(LUMBER);
    assert_eq!(
        (yard.paid(SiteGoods), yard.paid(Construction)),
        (material, 31_250)
    );
    assert_eq!(yard.purse(), HARBOUR - material - 31_250);
    let wages = yard.records().into_iter().find(|r| r.kind == Construction);
    assert_eq!(wages.unwrap().payee, Account::Households(yard.place));
    assert_eq!((yard.bid(STONE), yard.bid(LUMBER)), (0, 0));
}

/// Three tenths of a toll in a noble's land are not the state's to build with. A treasury that holds
/// nothing else pays a week of work out of the other seven, and no work that costs a coin more.
#[test]
fn the_lords_part_of_the_week_builds_nothing() {
    for (short, steps) in [(0, 1), (1, 0)] {
        let mut yard = Yard::harbour();
        yard.stock();
        let material = 17 * yard.base(STONE) + 6 * yard.base(LUMBER);
        let own = material + 31_250 - short;
        let toll = (own..).find(|toll| toll - toll * 3 / 10 == own).unwrap();
        yard.fund(toll);
        let nation = yard.nation();
        let house = take_in_a_nobles_land(&mut yard.sim, nation, toll) as usize;
        yard.week();
        assert_eq!(yard.site().steps, steps, "{short} short");
        let part = toll - own;
        let left = part + if steps == 0 { 31_250 - short } else { 0 };
        assert_eq!(yard.purse(), left, "{short} short");
        let held = yard.world_mut::<NobleState>().cash[house];
        TollParts.execute(yard.sim.context_mut()).unwrap();
        assert_eq!(yard.world_mut::<NobleState>().cash[house], held + part);
        assert_eq!(yard.purse(), left - part);
    }
}

#[test]
fn no_stone_no_wages_no_step() {
    let mut yard = Yard::harbour();
    let price = yard.base(LUMBER);
    for (offered, got, idle) in [(4, 4, 0), (2, 6, 0), (5, 6, 1), (5, 6, 2)] {
        yard.offer(LUMBER, offered, price);
        let before = yard.purse() + yard.escrows();
        let had = yard.site().got[1];
        yard.week();
        assert_eq!(yard.site().got, [0, got]);
        assert_eq!((yard.site().steps, yard.site().idle), (0, idle));
        let left = yard.purse() + yard.escrows();
        assert_eq!(left, before - i64::from(got - had) * price);
    }
}

#[test]
fn over_the_cap_it_neither_buys_nor_bids() {
    let mut yard = Yard::harbour();
    yard.offer(STONE, 5, 1_951);
    yard.week();
    assert_eq!((yard.site().got[0], yard.bid(STONE)), (0, 0));
    yard.offer(STONE, 5, 1_950);
    yard.week();
    assert_eq!((yard.site().got[0], yard.bid(STONE)), (5, 12));
}

#[test]
fn the_haul_counts_against_the_cap() {
    let mut yard = Yard::farm();
    let cap = yard.base(LUMBER) * 3 / 2 - haul(&yard);
    yard.offer(LUMBER, 100, cap + 1);
    yard.week();
    assert_eq!((yard.site().got[0], yard.bid(LUMBER)), (0, 0));
    yard.offer(LUMBER, 100, cap);
    yard.week();
    assert_eq!(yard.site().got[0], 6);
}

#[test]
fn what_the_reach_lacks_is_a_bid() {
    let mut yard = Yard::harbour();
    yard.stock();
    yard.offer(STONE, 10, yard.base(STONE));
    let cell = yard.cell(STONE);
    yard.world_mut::<MarketStore>().input_bid[cell] = 3;
    yard.week();
    assert_eq!((yard.site().got[0], yard.site().steps), (10, 0));
    assert_eq!((yard.bid(STONE), yard.bid(LUMBER)), (3 + 7, 0));
}

/// The road charge between the village and the market of its city.
fn haul(yard: &Yard) -> i64 {
    let services = &yard.sim.context().services;
    let city = services.get::<NodeTable>().parent[yard.place as usize];
    let markets = yard.sim.world().get::<MarketStore>();
    let good = markets.cell_good[yard.cell(LUMBER)];
    let is_city = markets.try_find_cell(city as usize, good) == Some(yard.cell(LUMBER));
    assert!(is_city, "a village has no lumber of its own");
    let roads = services.get::<RoadDistances>();
    i64::from(roads.cost(yard.place, city).unwrap())
}

#[test]
fn a_village_fetches_lumber_from_its_city() {
    let mut yard = Yard::farm();
    yard.stock();
    yard.week();
    assert_eq!(
        (yard.site().got.as_slice(), yard.site().steps),
        (&[6, 1][..], 1)
    );
    let tools = yard.paid(SiteGoods) - 6 * yard.base(LUMBER);
    assert_eq!(tools, yard.base(TOOLS));
    let fees = yard.records().into_iter().filter(|r| r.kind == Fee);
    let of_village = |r: &Record| r.payee.node(yard.sim.world()) == yard.place;
    let fees: Vec<Record> = fees.collect();
    assert!(!fees.is_empty() && fees.iter().all(of_village));
    assert!(yard.paid(Fee) >= 6 * haul(&yard));
    assert_eq!(yard.paid(Construction), FARM / 2 / 16);
}

#[test]
fn it_is_never_ready_before_its_weeks() {
    for (dry, ready) in [(None, 16), (Some(4), 17)] {
        let mut yard = Yard::harbour();
        yard.stock();
        let harbours = |yard: &Yard| {
            let development = yard.sim.world().get::<DevelopmentState>();
            development.harbor_level[yard.place as usize]
        };
        let before = harbours(&yard);
        for week in 1..=ready {
            let coins = yard.purse();
            if dry == Some(week) {
                yard.fund(0);
            }
            yard.week();
            if dry == Some(week) {
                yard.fund(coins);
            }
            yard.states();
            assert_eq!(
                harbours(&yard),
                before + i32::from(week == ready),
                "week {week}"
            );
        }
        let works = yard.sim.world().get::<TileWorks>();
        let built = works
            .iter()
            .find(|w| w.kind == WorkKind::Harbour && w.from == yard.place);
        let built = built.unwrap();
        assert_eq!((built.finished, built.finished_by), (true, START + ready));
        assert_eq!((&built.site, yard.promised()), (&None, 0));
        assert_eq!(yard.site_count(), 0);
        assert!(yard
            .sim
            .world()
            .get::<DevelopmentState>()
            .projects
            .is_empty());
    }
}

#[test]
fn after_a_rest_it_asks_for_one_part() {
    let mut yard = Yard::harbour();
    yard.stock();
    yard.fund(0);
    yard.weeks(10);
    assert_eq!(
        (yard.site().steps, yard.site().idle, yard.bid(STONE)),
        (0, 10, 0)
    );
    yard.fund(HARBOUR);
    yard.week();
    assert_eq!(
        (yard.site().got.as_slice(), yard.site().idle),
        (&[17, 6][..], 0)
    );
}

#[test]
fn after_a_year_without_progress_it_is_given_up() {
    let mut yard = Yard::harbour();
    yard.weeks(51);
    let promised = yard.promised() + yard.escrows();
    assert_eq!((yard.site().idle, promised), (51, HARBOUR));
    yard.week();
    assert_eq!((yard.site_count(), yard.promised()), (0, 0));
    assert!(yard
        .sim
        .world()
        .get::<DevelopmentState>()
        .projects
        .is_empty());
    let (turn, from) = (yard.sim.turn(), yard.place);
    let ctx = yard.sim.context_mut();
    ctx.dispatch_events().unwrap();
    let mut log = ctx.events.turn_log().iter();
    let given_up = log.find_map(|e| e.as_any().downcast_ref::<WorkGivenUp>());
    let kind = WorkKind::Harbour as u8;
    assert_eq!(given_up, Some(&WorkGivenUp { kind, from, turn }));
    assert_saved_and_loaded(&yard.sim);
}

#[test]
fn the_treasury_looks_as_before() {
    let mut yard = Yard::harbour();
    yard.stock();
    let excess = |yard: &Yard| raw_excess_of(&yard.sim, yard.nation());
    let begun = excess(&yard);
    yard.week();
    // At base prices a week takes its material and wages from the purse and from the promise alike.
    let spent = HARBOUR - yard.purse();
    assert_eq!(excess(&yard), begun - spent + HARBOUR / 16);
    let nation = WorkHolder::Nation(yard.nation() as i32);
    let works = yard.world_mut::<TileWorks>();
    let at = works.find_begun(|work| work.holder == nation).unwrap();
    works.give_up(at);
    assert_eq!(excess(&yard), begun - spent + HARBOUR);
}

/// Two ways out of a city that share no tile, each with something to build on it, and its price.
fn two_ways(sim: &Simulation) -> (i32, [(i32, i64); 2]) {
    let services = &sim.context().services;
    let (routes, config) = (services.get::<RouteTable>(), &services.database.config);
    let nodes = services.get::<NodeTable>();
    let roads = sim.world().get::<TileRoads>();
    let plan = |r: usize| RoadPlan::road(&routes.entry(r)?.tiles, roads, config);
    let plans: Vec<(usize, RoadPlan)> = (0..routes.count())
        .filter_map(|r| Some((r, plan(r)?)))
        .collect();
    let apart = |a: &RoadPlan, b: &RoadPlan| a.tiles.iter().all(|tile| !b.tiles.contains(tile));
    let city = |r: usize| nodes.level_of(routes.from[r]) == WorldLevel::City;
    let found = plans.iter().find_map(|(r, a)| {
        let from = |s: usize| routes.from[s] == routes.from[*r];
        let other = plans.iter().find(|(s, b)| from(*s) && apart(a, b));
        let (s, b) = other.filter(|_| city(*r))?;
        Some((
            routes.from[*r],
            [(routes.to[*r], a.price), (routes.to[*s], b.price)],
        ))
    });
    found.expect("two ways")
}

/// The player in that city with these coins of its continent.
pub(crate) fn settle(yard: &mut Yard, coins: i64) {
    let place = yard.place;
    let nodes = yard.sim.context().services.get::<NodeTable>();
    let continent = nodes.continent[place as usize] as usize;
    let player = yard.world_mut::<PlayerState>();
    player.node = place;
    player.coins.fill(0);
    player.coins[continent] = coins;
}

fn refusal(yard: &Yard, destination: i32) -> Option<String> {
    match (BuildRoad { destination }).validate(yard.sim.context()) {
        CommandResult::Ok => None,
        CommandResult::Error(text) => Some(text),
        CommandResult::Rejected(r) => Some(r.text),
    }
}

/// A yard at the first of `two_ways`, the player there, and the ways.
pub(crate) fn crossroads() -> (Yard, [(i32, i64); 2]) {
    let (place, ways) = two_ways(&build(free_data_dir()));
    let mut yard = Yard::at(|_, node| node == place);
    let nodes = yard.sim.context().services.get::<NodeTable>();
    yard.account = Account::Player(nodes.continent[place as usize]);
    (yard, ways)
}

#[test]
fn the_player_cannot_promise_a_coin_twice() {
    let (mut yard, [(first, price), (second, other)]) = crossroads();
    settle(&mut yard, price);
    assert_eq!(refusal(&yard, first), None);
    let order = BuildRoad { destination: first };
    order.apply(yard.sim.context_mut());
    assert_eq!(promised(yard.sim.world(), WorkHolder::Player), price);
    assert_eq!(refusal(&yard, second).as_deref(), Some("Not enough cash."));
    settle(&mut yard, price + other - 1);
    assert_eq!(refusal(&yard, second).as_deref(), Some("Not enough cash."));
    settle(&mut yard, price + other);
    assert_eq!(refusal(&yard, second), None);

    yard.stock();
    settle(&mut yard, 0);
    yard.weeks(3);
    assert_eq!((yard.site().steps, yard.site().idle), (0, 3));
    settle(&mut yard, price);
    yard.week();
    assert_eq!((yard.site().steps, yard.site().idle), (1, 0));
    assert!(yard.paid(Construction) > 0 && yard.paid(SiteGoods) > 0);
}

#[test]
fn the_player_pays_from_his_deposit_first() {
    let (mut yard, [(destination, price), _]) = crossroads();
    settle(&mut yard, price);
    yard.stock();
    BuildRoad { destination }.apply(yard.sim.context_mut());
    let services = &yard.sim.context().services;
    let nation = services
        .get::<NodeBanks>()
        .nation_of(services.get(), yard.place);
    let bank = yard.world_mut::<BankState>();
    bank.player_deposit[nation as usize] = 100;
    bank.national_custody[nation as usize] += 100;
    yard.week();
    let spent = yard.records().iter().map(|r| r.amount).sum::<i64>();
    assert_eq!(
        yard.sim.world().get::<BankState>().player_deposit[nation as usize],
        0
    );
    let continent = match yard.account {
        Account::Player(continent) => continent as usize,
        _ => unreachable!("the player's yard"),
    };
    let coins = yard.sim.world().get::<PlayerState>().coins[continent];
    assert_eq!(coins, price - (spent - 100));
}

/// The roads of the player are finished by the road keeper once their work is done.
#[test]
fn the_road_of_the_player_is_ready_after_its_weeks() {
    let (mut yard, [(destination, price), _]) = crossroads();
    settle(&mut yard, 2 * price);
    yard.stock();
    let order = BuildRoad { destination };
    order.apply(yard.sim.context_mut());
    let weeks = yard.sim.context().services.database.config.road_build_weeks;
    for week in 1..=weeks {
        assert_eq!(yard.site_count(), 1, "week {week}");
        yard.week();
        RoadSystem.execute(yard.sim.context_mut()).unwrap();
    }
    assert_eq!(yard.site_count(), 0);
    let done = |work: &&Work| work.holder == WorkHolder::Player && work.finished;
    let works = yard.sim.world().get::<TileWorks>();
    assert_eq!(works.iter().filter(done).count(), 1);
}

#[test]
fn hands_have_a_job() {
    let mut yard = Yard::harbour();
    yard.stock();
    let place = yard.place;
    let at = place as usize;
    yard.world_mut::<HouseholdState>().income_per_head[at] = Fx::from_int(125).raw();
    let jobs = |yard: &mut Yard| {
        set_turn(&mut yard.sim, 52);
        let mut system = MigrationSystem::default();
        system.execute(yard.sim.context_mut()).unwrap();
        system.live_values()[0].values[at]
    };
    assert_eq!(hands(yard.sim.world(), place), 0);
    yard.week();
    assert_eq!(hands(yard.sim.world(), place), 250);
    let busy = jobs(&mut yard);
    yard.fund(0);
    yard.week();
    assert_eq!(hands(yard.sim.world(), place), 0);
    assert_eq!(busy - jobs(&mut yard), 250);
    yard.world_mut::<HouseholdState>().income_per_head[at] = 0;
    yard.fund(HARBOUR);
    yard.week();
    assert_eq!(hands(yard.sim.world(), place), 0, "nobody has an income");
}

/// The stone is in the output of its yard already.
#[test]
fn stone_stands_once_in_the_product() {
    let mut yard = Yard::harbour();
    yard.stock();
    yard.week();
    let lines = yard.records().into_iter();
    let lines: Vec<(BoundaryLine, i64)> = lines
        .filter_map(|r| Some((boundary_line(&r)?, r.amount)))
        .collect();
    assert!(yard.paid(SiteGoods) > 0);
    assert_eq!(lines, [(BoundaryLine::Construction, 31_250)]);
}

/// The works as version 1 of the section wrote them.
fn version_1(sim: &Simulation) -> Vec<u8> {
    let works = sim.world().get::<TileWorks>();
    let size = sim
        .context()
        .services
        .map
        .tiles
        .as_ref()
        .unwrap()
        .terrain
        .len();
    let mut bytes = Vec::new();
    let mut put = |value: i32| bytes.extend(value.to_le_bytes());
    put(size as i32);
    put(works.count() as i32);
    for work in works.iter() {
        let mut put = |value: i32| bytes.extend(value.to_le_bytes());
        let kind = work.kind as u8;
        put(work.tiles.len() as i32);
        work.tiles.iter().for_each(|&tile| put(tile as i32));
        put(work.granted_by.len() as i32);
        work.granted_by.iter().for_each(|&node| put(node));
        [work.holder.code(), work.from, work.to, work.finished_by]
            .into_iter()
            .for_each(&mut put);
        let whole = 4 * (2 + work.tiles.len() + work.granted_by.len() + 4);
        bytes.insert(bytes.len() - whole, kind);
        bytes.push(u8::from(work.finished));
        bytes.extend(work.condition.to_le_bytes());
    }
    bytes
}

#[test]
fn an_open_work_of_version_1_ends_in_its_week() {
    let yard = Yard::harbour();
    let (header, mut sections) = read_save(&yard.sim.save()).unwrap();
    let section = sections
        .iter_mut()
        .find(|s| s.key == "world.works")
        .unwrap();
    assert_eq!(section.version, 2);
    (section.version, section.bytes) = (1, version_1(&yard.sim));
    let (db, map) = load(free_data_dir());
    let sim = Simulation::load(db, map, &write_save(&header, &sections)).expect("load");
    let mut old = Yard { sim, ..yard };
    assert_eq!((old.site_count(), old.promised()), (0, 0));
    let begun = |yard: &Yard| yard.sim.world().get::<TileWorks>().find_begun(|_| true);
    let coins = old.purse();
    for week in 1..=16 {
        assert!(begun(&old).is_some(), "week {week}");
        old.week();
        old.states();
    }
    assert!(begun(&old).is_none());
    assert_eq!(old.purse(), coins, "it was paid whole before");
}

/// Two sites want the same stone: the lower number at a place is served first.
#[test]
fn the_lower_number_at_a_place_buys_first() {
    let mut yard = Yard::harbour();
    yard.again();
    yard.offer(STONE, 20, yard.base(STONE));
    yard.week();
    assert_eq!(yard.goods(), [(0, vec![17, 0]), (1, vec![3, 0])]);
}

#[test]
fn one_purse_backs_the_bids_for_all_goods() {
    let mut yard = Yard::harbour();
    let (stone, lumber) = (yard.base(STONE), yard.base(LUMBER));
    for (coins, bids) in [
        (17 * stone + 6 * lumber, (17, 6)),
        (17 * stone + 2 * lumber, (17, 2)),
        (5 * stone, (5, 0)),
        (0, (0, 0)),
    ] {
        yard.dry();
        yard.fund(coins);
        yard.week();
        assert_eq!((yard.bids(), yard.purse()), (bids, coins));
    }
}

/// With coins for one of them the lower number has the bids, and the goods when they are there.
#[test]
fn two_sites_do_not_bid_with_the_same_coins() {
    let mut yard = Yard::harbour();
    yard.again();
    let part = 17 * yard.base(STONE) + 6 * yard.base(LUMBER);
    yard.fund(part);
    yard.dry();
    yard.week();
    assert_eq!(yard.bids(), (17, 6));
    yard.dry();
    yard.stock();
    yard.week();
    assert_eq!(yard.goods(), [(0, vec![17, 6]), (1, vec![0, 0])]);
    assert_eq!((yard.bids(), yard.purse()), ((0, 0), 0));
}

/// The lower number lacks everything, and the other pays its hands after it.
#[test]
fn the_wages_of_the_week_are_not_bid_with_again() {
    let mut yard = Yard::harbour();
    yard.again();
    let (stone, lumber) = (yard.base(STONE), yard.base(LUMBER));
    yard.stock();
    yard.fund(2 * (17 * stone + 6 * lumber) + 31_250);
    yard.week();
    assert_eq!(yard.goods(), [(0, vec![17, 6]), (1, vec![17, 6])]);
    let works = yard.world_mut::<TileWorks>();
    let first = works.find_begun(|work| work.site.as_ref().is_some_and(|site| site.id == 0));
    works.give_up(first.unwrap());
    yard.again();
    yard.dry();
    yard.fund(31_250 + 2 * stone);
    yard.week();
    assert_eq!(yard.paid(Construction), 31_250);
    assert_eq!((yard.bids(), yard.purse()), ((2, 0), 2 * stone));
}

#[test]
fn a_site_given_up_leaves_no_bid() {
    let mut yard = Yard::harbour();
    yard.weeks(50);
    for bids in [(17, 6), (0, 0)] {
        yard.dry();
        yard.week();
        assert_eq!(yard.bids(), bids);
    }
    assert_eq!(yard.site_count(), 0);
}

#[test]
fn a_player_in_debt_takes_no_bid_of_others_away() {
    let (mut yard, [(destination, price), _]) = crossroads();
    settle(&mut yard, price);
    BuildRoad { destination }.apply(yard.sim.context_mut());
    settle(&mut yard, -100_000);
    yard.dry();
    let cell = yard.cell(STONE);
    yard.world_mut::<MarketStore>().input_bid[cell] = 3;
    yard.week();
    assert_eq!(yard.bid(STONE), 3);
}

/// The treasury pays the households of the place in its own coins, so a save that moves the place
/// to another continent, or to where nobody lives, is refused.
#[test]
fn a_state_builds_only_where_its_coins_are_spent() {
    let yard = Yard::harbour();
    let services = &yard.sim.context().services;
    let (nodes, land) = (
        services.get::<NodeTable>(),
        services.get::<SettlementLand>(),
    );
    let continent = |node: i32| nodes.continent[node as usize];
    let place = |near: bool, settled: bool| {
        let fits = |&node: &i32| {
            node != yard.place
                && (continent(node) == continent(yard.place)) == near
                && land.tile_of(node).is_some() == settled
        };
        (0..nodes.count() as i32).find(fits).expect("such a place")
    };
    let loads = |from: i32| {
        let (db, map) = load(free_data_dir());
        let mut moved = Simulation::load(db, map, &yard.sim.save()).expect("load");
        let works = moved.context_mut().world.get_mut::<TileWorks>();
        let at = works.find_begun(|work| work.site.is_some()).unwrap();
        let work = Work {
            from,
            ..works.get(at).clone()
        };
        works.give_up(at);
        works.begin(work);
        let (db, map) = load(free_data_dir());
        Simulation::load(db, map, &moved.save()).is_ok()
    };
    assert!(loads(yard.place) && loads(place(true, true)));
    assert!(!loads(place(false, true)), "across the sea");
    assert!(!loads(place(true, false)), "nobody lives there");
}

/// A kind of which nothing can come to the place is no candidate, and no order of the player.
#[test]
fn nothing_is_built_where_its_material_cannot_come_from() {
    let (yard, [(destination, _), _]) = crossroads();
    let supplied = |yard: &Yard, kind| {
        let ctx = yard.sim.context();
        can_supply(&ctx.world, &ctx.services, yard.place, kind)
    };
    assert!(supplied(&yard, WorkKind::Road) && supplied(&yard, WorkKind::Farmland));
    let unknown = |text: String| text.replace("250,cut_stone:1000", "250,mill_gear:1000");
    let mut other = Yard {
        sim: start(load_changed(free_data_dir(), "buildings.csv", unknown)),
        ..yard
    };
    settle(&mut other, HARBOUR * 1_000);
    assert!(!supplied(&other, WorkKind::Road) && supplied(&other, WorkKind::Farmland));
    let text = "No market in reach sells the material.";
    assert_eq!(refusal(&other, destination).as_deref(), Some(text));
}

/// K-j for a state: with none of the material known it plans nothing.
#[test]
fn a_state_plans_what_it_can_supply() {
    let planned = |data| {
        let mut yard =
            Yard::at(|sim, node| sim.context().services.get::<NodePorts>().contains(node));
        yard.sim = start(data);
        yard.fund(60 * HARBOUR);
        set_turn(&mut yard.sim, 52);
        yard.states();
        let nation = yard.nation() as i32;
        let projects = &yard.sim.world().get::<DevelopmentState>().projects;
        projects.iter().filter(|p| p.nation == nation).count()
    };
    let unknown = |text: String| {
        let stone = text.replace("cut_stone:", "mill_gear:");
        stone.replace("hand_tools:", "mill_gear:")
    };
    assert!(planned(load(free_data_dir())) > 0);
    let without = load_changed(free_data_dir(), "buildings.csv", unknown);
    assert_eq!(planned(without), 0);
}

/// Weeks of the whole engine with a harbour of a state and a road of the player under way.
#[test]
fn coins_are_conserved_every_week() {
    let mut yard = Yard::harbour();
    let ends = {
        let routes = yard.sim.context().services.get::<RouteTable>();
        let at = |r: &usize| routes.from[*r] == yard.place && routes.entry(*r).is_some();
        (0..routes.count())
            .filter(at)
            .map(|r| routes.to[r])
            .collect::<Vec<_>>()
    };
    yard.stock();
    yard.world_mut::<PlayerState>().node = yard.place;
    let to = ends.into_iter().find(|&to| {
        let refused = refusal(&yard, to);
        refused.is_none() || refused.as_deref() == Some("Not enough cash.")
    });
    let nodes = yard.sim.context().services.get::<NodeTable>();
    let player = Account::Player(nodes.continent[yard.place as usize]);
    let near = yard.near();
    move_coins(&mut yard.sim, player, near, HARBOUR);
    yard.sim.queue(Box::new(BuildRoad {
        destination: to.unwrap(),
    }));
    let mut steps = Vec::new();
    for week in 0..12 {
        yard.sim.step().unwrap();
        assert_conserved(&yard.sim, &format!("week {week}"));
        let works = yard.sim.world().get::<TileWorks>().iter();
        steps = works
            .filter_map(|work| Some((work.holder, work.site.as_ref()?.steps)))
            .collect();
        if week == 3 {
            assert_eq!(steps.len(), 2, "{steps:?}");
            assert_saved_and_loaded(&yard.sim);
        }
    }
    assert!(steps.iter().any(|&(_, steps)| steps > 0), "{steps:?}");
}
