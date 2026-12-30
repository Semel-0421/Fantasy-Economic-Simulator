//! A new workshop takes the best way open to who founds it, and buys its machines (era change N1,
//! N3, M5).
use crate::common;
use common::assert_conserved;
use common::clear_market_cell;
use common::coin_gap;
use common::credibility::add_supply;
use common::eras::{db, know_all, know_one, mid, shelve, still_unlearned};
use fes_core::{Fx, GoodId, WorldLevel};
use fes_data::defs::{AidKind, FacilityDef, RecipeLine};
use fes_sim::agents::development::{DevelopmentState, StateProject, SubsidyPolicy};
use fes_sim::agents::eras::{Machines, TradeState};
use fes_sim::agents::facilities::{OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
use fes_sim::agents::investment::{repurpose_cost, InvestmentSystem};
use fes_sim::agents::places::{allowed, project_kind};
use fes_sim::agents::state_projects::StateProjectSystem;
use fes_sim::agents::subsidies::SubsidySystem;
use fes_sim::agents::{
    BankState, DemandForecast, FacilityTable, GroupTable, InputStore, LandState, PlayerState,
    PurseState,
};
use fes_sim::commands::facility::RepurposeFacility;
use fes_sim::economy::{HouseholdState, MarketStore};
use fes_sim::testing::run_alone;
use fes_sim::world::NodeTable;
use fes_sim::{Command, CommandResult, Simulation, System};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The week a year opens in.
const OPENING: i32 = 52;
const PLENTY: i64 = 1_000_000_000;
/// What a workshop builds in for a method of era 2.
const GEARS: i32 = 26;

/// A city where only the workshops of `rows` work, beside empty shelves, in the week a year opens.
/// One family there has coins, nobody else.
pub(crate) struct Town {
    pub(crate) sim: Simulation,
    rows: Vec<usize>,
    pub(crate) node: i32,
    family: usize,
}

impl Town {
    /// Every nation knows era 2.
    pub(crate) fn new(kinds: &[&str]) -> Self {
        let mut town = Self::unlearned(kinds);
        know_all(&mut town.sim, 2);
        town
    }

    fn unlearned(kinds: &[&str]) -> Self {
        let (mut sim, rows) = still_unlearned((1, 4), kinds);
        let ctx = sim.context_mut();
        ctx.clock_mut().turn = OPENING;
        let config = &mut Arc::make_mut(&mut ctx.services.database).config;
        config.company_debt_share = Fx::ZERO;
        config.investment_projects_per_node = 1;
        let node = ctx.world.get::<FacilityTable>().node[rows[0]];
        let land = ctx.world.get_mut::<LandState>();
        land.plots[node as usize] += 100;
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.cash.fill(0);
        let family = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, PLENTY, false) as usize;
        let markets = ctx.world.get_mut::<MarketStore>();
        for (price, &good) in markets.price.iter_mut().zip(&markets.cell_good) {
            *price = markets.good_usual_price[good as usize];
        }
        Self {
            sim,
            rows,
            node,
            family,
        }
    }

    pub(crate) fn table(&self) -> &FacilityTable {
        self.sim.world().get()
    }

    fn def(&self, key: &str) -> FacilityDef {
        let db = db(&self.sim);
        let def = db.facilities.iter().find(|def| def.key == key);
        def.expect("a type").clone()
    }

    pub(crate) fn nation(&self) -> usize {
        self.sim.world().get::<PurseState>().node_float[self.node as usize] as usize
    }

    /// Only what this type makes is asked for; ten weeks of what it takes in the first two eras are
    /// on the shelves of the place, and `gears`.
    pub(crate) fn ready_for(&mut self, key: &str, gears: i32) {
        let (db, def) = (db(&self.sim), self.def(key));
        let methods = def.methods_to(2).iter();
        let recipes: Vec<_> = methods.map(|m| &db.recipes[m.recipe]).collect();
        let outputs = || recipes.iter().flat_map(|recipe| &recipe.outputs);
        let world = &mut self.sim.context_mut().world;
        let goods = world.get::<MarketStore>().cell_good.clone();
        let forecast = world.get_mut::<DemandForecast>();
        forecast.by_recipe.clear();
        for (plan, good) in forecast.plan.iter_mut().zip(goods) {
            let is_made = outputs().any(|line| line.good.0 == good);
            *plan = if is_made { Fx::ONE_RAW } else { 0 };
        }
        let mut stock = BTreeMap::new();
        for RecipeLine { good, quantity } in recipes.iter().flat_map(|recipe| &recipe.inputs) {
            let units = stock.entry(good.0).or_insert(0);
            *units = 10 * *quantity.max(&(*units / 10));
        }
        for (good, units) in stock {
            shelve(&mut self.sim, self.node as usize, GoodId(good), units);
        }
        if gears > 0 {
            let gear = mid(&self.sim, "mill_gear");
            shelve(&mut self.sim, self.node as usize, gear, gears);
        }
    }

    /// What is on every shelf of a good, in any grade.
    fn on_sale(&self, key: &str) -> i64 {
        let base = mid(&self.sim, key).base_index();
        let markets = self.sim.world().get::<MarketStore>();
        let of_good = |&cell: &usize| GoodId(markets.cell_good[cell]).base_index() == base;
        let cells = (0..markets.cell_count()).filter(of_good);
        cells.map(|cell| i64::from(markets.owned_units(cell))).sum()
    }

    /// What the machines of a new workshop at `node` cost.
    fn gear_price(&self, node: i32) -> i64 {
        let ctx = self.sim.context();
        let gears = Machines {
            good: mid(&self.sim, "mill_gear"),
            units: i64::from(GEARS),
        };
        let quote = gears.quote(&ctx.world, &ctx.services, (0, node));
        quote.expect("gears on the shelves")
    }

    /// Puts every coin of the world on the books.
    fn settle(&mut self) {
        for (continent, gap) in coin_gap(&self.sim).into_iter().enumerate() {
            add_supply(&mut self.sim.context_mut().world, continent, gap);
        }
    }

    /// Runs one system alone, every coin of the world on the books; the rows it opened.
    pub(crate) fn run(&mut self, system: &mut dyn System) -> Vec<usize> {
        let before = self.table().count();
        self.settle();
        run_alone(system, self.sim.context_mut()).expect("a run");
        assert_conserved(&self.sim, "after the founding");
        (before..self.table().count()).collect()
    }

    /// The investors' turn; the one workshop it opens.
    fn found(&mut self) -> usize {
        let new = self.run(&mut InvestmentSystem::default());
        assert_eq!(new.len(), 1, "one workshop is founded");
        assert_eq!(self.table().node[new[0]], self.node);
        new[0]
    }

    /// The type of a workshop and the method it runs, with the turn that was taken up.
    fn way(&self, f: usize) -> (String, u8, i32) {
        let table = self.table();
        let key = &db(&self.sim).facilities[table.def_index[f] as usize].key;
        (key.clone(), table.method[f], table.method_turn[f])
    }

    fn cash(&self) -> i64 {
        self.sim.world().get::<GroupTable>().cash[self.family]
    }
}

fn way(key: &str, method: u8, turn: i32) -> (String, u8, i32) {
    (key.into(), method, turn)
}

#[test]
fn a_new_bakery_buys_its_gears_or_starts_the_old_way() {
    let mut costs = Vec::new();
    for (gears, method, turn, left) in [(GEARS, 2, OPENING, 0), (GEARS - 1, 1, -1, 25)] {
        let mut town = Town::new(&["mill"]);
        town.ready_for("bakery", gears);
        let had = town.cash();
        let f = town.found();
        assert_eq!(town.way(f), way("bakery", method, turn), "{gears} gears");
        assert_eq!(town.on_sale("mill_gear"), left);
        let tier = town.def("bakery").tier as usize;
        let start = db(&town.sim).config.facility_start_cash[tier];
        assert_eq!(town.table().cash[f], start, "its gears are paid");
        costs.push(had - town.cash());
    }
    let mut town = Town::new(&["mill"]);
    town.ready_for("bakery", GEARS);
    assert_eq!(costs[0] - costs[1], town.gear_price(town.node));
}

#[test]
fn an_owner_without_the_newest_machines_takes_the_next_best() {
    let mut town = Town::new(&["mill"]);
    know_all(&mut town.sim, 3);
    town.ready_for("bakery", GEARS);
    let f = town.found();
    assert_eq!(town.way(f), way("bakery", 2, OPENING));
}

#[test]
fn a_new_kind_needs_no_gears() {
    let mut town = Town::new(&["mill"]);
    town.ready_for("paper_mill", 0);
    let f = town.found();
    assert_eq!(town.way(f), way("paper_mill", 2, -1));
}

/// The first maker of a good is an ordinary investor (era change U3).
#[test]
fn a_first_mill_brings_paper_into_trade() {
    let mut town = Town::new(&["mill"]);
    town.ready_for("paper_mill", 0);
    let paper = mid(&town.sim, "paper").base_index() as usize;
    let in_trade = |town: &Town| town.sim.world().get::<TradeState>().in_trade[paper] == 1;
    let mill = town.found();
    assert_eq!(town.table().group[mill], town.family as i32);
    assert!(!in_trade(&town), "it has made none yet");
    town.sim.step().expect("the week of its first batch");
    assert!(in_trade(&town));
}

#[test]
fn a_full_place_founds_the_old_way() {
    for (changed, method, turn) in [(2, 1, -1), (1, 2, OPENING)] {
        let mut town = Town::new(&["mill", "weavery"]);
        let rows = town.rows.clone();
        let table = town.sim.context_mut().world.get_mut::<FacilityTable>();
        for &f in &rows[..changed] {
            table.method_turn[f] = OPENING - 51;
        }
        town.ready_for("bakery", GEARS);
        let f = town.found();
        assert_eq!(town.way(f), way("bakery", method, turn), "{changed} rows");
        assert_eq!(town.on_sale("mill_gear") == 0, method == 2);
    }
}

#[test]
fn where_the_node_is_open_the_old_way_is_founded() {
    for (key, method, turn) in [("bakery", 1, -1), ("toolsmith", 2, OPENING)] {
        let mut town = Town::unlearned(&["mill"]);
        let nation = town.nation() as i32;
        know_one(&mut town.sim, nation, "tools", 2);
        town.ready_for(key, GEARS);
        let f = town.found();
        assert_eq!(town.way(f), way(key, method, turn));
        assert_eq!(town.on_sale("mill_gear"), i64::from(GEARS), "none bought");
    }
}

#[test]
fn a_new_toolsmith_starts_without_gears_when_all_others_are_gone() {
    let mut town = Town::new(&["mill"]);
    town.ready_for("toolsmith", 0);
    let f = town.found();
    assert_eq!(town.way(f), way("toolsmith", 2, OPENING));
}

#[test]
fn a_second_toolsmith_is_founded_while_hand_tools_lie_unsold() {
    let mut town = Town::new(&["toolsmith"]);
    town.ready_for("toolsmith", 0);
    let tools = mid(&town.sim, "hand_tools");
    shelve(&mut town.sim, town.node as usize, tools, 100 * 12);
    let f = town.found();
    assert_eq!(town.way(f), way("toolsmith", 2, OPENING));
}

impl Town {
    /// The neediest place of its nation, which has coins and pays for what makes bread.
    pub(crate) fn subsidise_bread(&mut self) {
        let (node, nation) = (self.node as usize, self.nation());
        let bread = mid(&self.sim, "bread").0;
        let ctx = self.sim.context_mut();
        Arc::make_mut(&mut ctx.services.database)
            .config
            .subsidy_max_per_nation = 0;
        let reserve = &mut ctx.world.get_mut::<BankState>().reserve;
        reserve.fill(0);
        reserve[nation] = PLENTY;
        let households = ctx.world.get_mut::<HouseholdState>();
        households.necessity_wanted.fill(1000);
        households.necessity_met.fill(1000);
        households.necessity_met[node] = 0;
        ctx.world.get_mut::<DevelopmentState>().subsidies = vec![SubsidyPolicy {
            nation: nation as i32,
            good: bread,
            end_year: 99,
        }];
    }

    /// The state has laid out land for a farm in a village of the city; the village.
    fn lay_out_farm(&mut self) -> i32 {
        let farm = self.def("grain_farm");
        let nodes = self.sim.context().services.get::<NodeTable>();
        let is_site = |&n: &i32| {
            nodes.parent[n as usize] == self.node
                && nodes.level_of(n) == WorldLevel::Village
                && allowed(&farm, nodes, n)
        };
        let village = (0..nodes.count() as i32).find(is_site).expect("a village");
        let nation = self.nation() as i32;
        let development = self.sim.context_mut().world.get_mut::<DevelopmentState>();
        development.projects = vec![StateProject {
            kind: project_kind::FARMLAND,
            nation,
            node: village,
            to: -1,
            tiles: Vec::new(),
            paves: false,
            def_index: farm.index,
            done_turn: OPENING,
        }];
        village
    }

    fn reserve(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation()]
    }
}

#[test]
fn state_money_buys_the_machines_of_a_finished_node() {
    let mut spent = Vec::new();
    for (known, gears, method, left) in [
        (true, 100, 2, 48),
        (true, GEARS - 1, 1, 25),
        (false, 100, 1, 100),
    ] {
        let mut town = if known {
            Town::new(&["mill"])
        } else {
            Town::unlearned(&["mill"])
        };
        town.ready_for("bakery", gears);
        let grain = mid(&town.sim, "grain");
        shelve(&mut town.sim, town.node as usize, grain, 1000);
        town.subsidise_bread();
        let village = town.lay_out_farm();
        let price = (gears > GEARS).then(|| [town.node, village].map(|n| town.gear_price(n)));
        let had = town.reserve();
        let bakery = town.run(&mut SubsidySystem::default());
        town.sim.context_mut().clock_mut().turn += 1;
        let farm = town.run(&mut StateProjectSystem::default());
        let turn = |opened: i32| if method == 2 { opened } else { -1 };
        let ways: Vec<_> = [bakery, farm]
            .concat()
            .iter()
            .map(|&f| town.way(f))
            .collect();
        let expected = [
            way("bakery", method, turn(OPENING)),
            way("grain_farm", method, turn(OPENING + 1)),
        ];
        assert_eq!(ways, expected, "known {known}, {gears} gears");
        assert_eq!(town.on_sale("mill_gear"), left);
        spent.push((had - town.reserve(), price));
    }
    let machines: i64 = spent[0].1.expect("gears for both").iter().sum();
    assert_eq!(spent[0].0 - spent[2].0, machines, "the reserve pays them");
    assert_eq!(spent[1].0, spent[2].0);
}

/// Machines are paid from what lies above the target of the reserve, a first method from all of it.
#[test]
fn a_state_keeps_its_target_from_the_machines() {
    let farm = |reserve: Option<i64>| {
        let mut town = Town::new(&["mill"]);
        town.ready_for("grain_farm", 100);
        town.lay_out_farm();
        let nation = town.nation();
        let had = reserve.unwrap_or_else(|| town.reserve());
        let world = &mut town.sim.context_mut().world;
        world.get_mut::<BankState>().reserve[nation] = had;
        town.sim.context_mut().clock_mut().turn += 1;
        let new = town.run(&mut StateProjectSystem::default());
        (town.way(new[0]), had - town.reserve())
    };
    let (way_new, price) = farm(None);
    assert_eq!(way_new, way("grain_farm", 2, OPENING + 1));
    assert_eq!(farm(Some(price)).0, way("grain_farm", 1, -1));
}

/// Nothing between the newest and the first: a state waits for no second best.
#[test]
fn a_state_without_the_newest_machines_builds_the_first_way() {
    let mut town = Town::new(&["mill"]);
    know_all(&mut town.sim, 3);
    town.ready_for("bakery", 100);
    town.subsidise_bread();
    let new = town.run(&mut SubsidySystem::default());
    assert_eq!(town.way(new[0]), way("bakery", 1, -1));
    assert_eq!(town.on_sale("mill_gear"), 100);
}

#[test]
fn a_change_of_use_takes_the_best_way_too() {
    for (gears, method, turn) in [(GEARS, 2, OPENING), (GEARS - 1, 1, -1)] {
        let mut town = Town::new(&["mill"]);
        let f = town.offer_for_change();
        town.ready_for("bakery", gears);
        let cash = town.table().cash[f];
        let new = town.run(&mut InvestmentSystem::default());
        assert!(new.is_empty(), "no plot for another");
        assert_eq!(town.way(f), way("bakery", method, turn), "{gears} gears");
        assert_eq!(town.table().cash[f], cash);
        assert_eq!(town.on_sale("mill_gear") == 0, method == 2);
    }
}

impl Town {
    /// The first workshop is the family's and may change its use, and no plot is left for another.
    fn offer_for_change(&mut self) -> usize {
        let (f, node) = (self.rows[0], self.node as usize);
        let family = self.family as i32;
        let world = &mut self.sim.context_mut().world;
        let table = world.get_mut::<FacilityTable>();
        (table.owner[f], table.group[f], table.repurposable[f]) = (OWNER_NPC, family, 1);
        let land = world.get_mut::<LandState>();
        land.plots[node] = land.used[node];
        f
    }

    /// The first workshop is the player's, who stands beside it with `coins`; the order to make it
    /// a workshop of type `key`.
    fn order_change(&mut self, key: &str, coins: i64) -> RepurposeFacility {
        let (f, continent) = (self.rows[0], self.continent());
        let world = &mut self.sim.context_mut().world;
        let table = world.get_mut::<FacilityTable>();
        (table.owner[f], table.repurposable[f]) = (OWNER_PLAYER, 1);
        let player = world.get_mut::<PlayerState>();
        (player.node, player.coins[continent]) = (self.node, coins);
        RepurposeFacility {
            facility: f as i32,
            def_key: key.into(),
        }
    }

    fn continent(&self) -> usize {
        let nodes = self.sim.context().services.get::<NodeTable>();
        nodes.continent[self.node as usize] as usize
    }

    /// Carries the order out; the method the workshop then runs.
    fn change(&mut self, order: RepurposeFacility) -> (String, u8, i32) {
        assert_eq!(order.validate(self.sim.context()), CommandResult::Ok);
        order.apply(self.sim.context_mut());
        self.way(self.rows[0])
    }

    /// Takes a good off every shelf.
    fn take_off(&mut self, key: &str) {
        let base = mid(&self.sim, key).base_index();
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        for cell in 0..markets.cell_count() {
            if GoodId(markets.cell_good[cell]).base_index() == base {
                clear_market_cell(markets, cell);
            }
        }
    }
}

#[test]
fn the_player_turns_a_workshop_to_the_best_way_the_purse_allows() {
    for (gears, short, method, turn) in [
        (GEARS, 0, 2, OPENING),
        (GEARS, 1, 1, -1),
        (GEARS - 1, 0, 1, -1),
    ] {
        let mut town = Town::new(&["mill"]);
        town.ready_for("bakery", GEARS);
        let machines = town.gear_price(town.node);
        town.take_off("mill_gear");
        town.ready_for("bakery", gears);
        let works = repurpose_cost(&town.def("bakery"), &db(&town.sim).config);
        let (f, continent) = (town.rows[0], town.continent());
        let cash = town.table().cash[f];
        let order = town.order_change("bakery", works + machines - short);
        assert_eq!(town.change(order), way("bakery", method, turn));
        let left = town.sim.world().get::<PlayerState>().coins[continent];
        let paid = if method == 2 { machines } else { 0 };
        assert_eq!(left, machines - short - paid);
        assert_eq!(town.table().cash[f], cash);
        let gears_left = if method == 2 { 0 } else { gears };
        assert_eq!(town.on_sale("mill_gear"), i64::from(gears_left));
    }
}

/// Gears left in the store that the new recipe has no use for: the machines are bought from the
/// others' shelves as quoted, and its own go on sale after that.
#[test]
fn gears_left_in_the_store_are_sold_and_not_built_in() {
    const LEFT: i64 = 10;
    for by_player in [true, false] {
        let mut town = Town::new(&["mill"]);
        let f = town.offer_for_change();
        let (def, gear) = (town.def("bakery"), mid(&town.sim, "mill_gear").0);
        let data = Arc::make_mut(&mut town.sim.context_mut().services.database);
        let recipe = &mut data.recipes[def.method(2).recipe];
        recipe.aids.clear();
        recipe.aid_kind = AidKind::None;
        town.ready_for("bakery", GEARS);
        let cost = repurpose_cost(&def, &db(&town.sim).config) + town.gear_price(town.node);
        let store = town.sim.context_mut().world.get_mut::<InputStore>();
        store.set_cap(f, gear, LEFT);
        assert_eq!(store.add(f, gear, LEFT), 0);
        let (cash, had) = (town.table().cash[f], town.cash());
        if by_player {
            let order = town.order_change("bakery", cost);
            town.settle();
            town.change(order);
            assert_conserved(&town.sim, "after the change");
            let player = town.sim.world().get::<PlayerState>();
            assert_eq!(player.coins[town.continent()], 0);
        } else {
            town.run(&mut InvestmentSystem::default());
            assert_eq!(had - town.cash(), cost);
        }
        assert_eq!(town.way(f), way("bakery", 2, OPENING));
        assert_eq!(
            town.table().cash[f],
            cash,
            "its own gears bring nothing yet"
        );
        let held = town.sim.world().get::<InputStore>().held(f, gear);
        assert_eq!((held, town.on_sale("mill_gear")), (0, LEFT));
    }
}

/// The later way earns more on paper, by prices that stand without a unit on the shelf.
#[test]
fn the_player_buys_no_machines_for_a_way_that_cannot_run() {
    for (gone, method) in [
        (&[][..], 2),
        (&["produce"], 1),
        // No way could run: the order goes through as if all could.
        (&["produce", "flour"], 2),
    ] {
        let mut town = Town::new(&["mill"]);
        town.ready_for("bakery", GEARS);
        gone.iter().for_each(|good| town.take_off(good));
        let order = town.order_change("bakery", PLENTY);
        let turn = if method == 2 { OPENING } else { -1 };
        assert_eq!(town.change(order), way("bakery", method, turn), "{gone:?}");
        assert_eq!(town.on_sale("mill_gear") == 0, method == 2);
    }
}

/// A right or a method the player has, but no machines in reach for the only way open.
#[test]
fn the_player_hears_that_the_machines_are_missing() {
    let mut town = Town::unlearned(&["mill"]);
    let nation = town.nation() as i32;
    know_one(&mut town.sim, nation, "wood", 3);
    town.ready_for("paper_mill", 0);
    let order = town.order_change("paper_mill", PLENTY);
    let refused = CommandResult::Error("The machines for that use are not to be had here.".into());
    assert_eq!(order.validate(town.sim.context()), refused);
}

#[test]
fn a_full_town_can_be_built_on_again() {
    use fes_sim::agents::{asset_prices::land_price, land::ClosedPlot};
    use fes_sim::stats::Account;
    for state in [false, true] {
        let mut town = Town::new(&["mill"]);
        town.ready_for("bakery", GEARS);
        if state {
            town.subsidise_bread();
        }
        let n = town.node as usize;
        let ctx = town.sim.context_mut();
        let seller =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_PRIVATE_ENTERPRISE, town.node, -1, 0, false);
        let land = ctx.world.get_mut::<LandState>();
        land.used[n] += 1;
        land.plots[n] = land.used[n] + land.player_plots[n];
        let used = land.used[n];
        land.closed.push(ClosedPlot {
            node: town.node,
            since: 0,
            owner: Account::Group(seller),
            facility: -1,
            reserved: false,
            estate_week: -1,
        });
        assert_eq!((land.free(n), land.offered(n)), (0, 1));
        let price = land_price(
            &ctx.world,
            ctx.services.get(),
            &ctx.services.database.config,
            n,
        );
        let f = if state {
            town.run(&mut SubsidySystem::default())[0]
        } else {
            town.found()
        };
        assert_eq!(town.table().node[f], town.node);
        assert_eq!(town.way(f).0, "bakery");
        let world = town.sim.world();
        let land = world.get::<LandState>();
        assert_eq!(
            world.get::<GroupTable>().cash[seller as usize],
            price,
            "state {state}"
        );
        assert_eq!((land.used[n], land.offered(n)), (used, 0));
    }
}
