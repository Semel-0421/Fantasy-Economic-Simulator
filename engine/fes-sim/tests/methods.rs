//! A workshop runs the method of its own row, whatever its neighbours of the same type run (era
//! change M1, M8, S1, S3).
use crate::common;
use common::bank_kit::{add_auction, fund_local_bidder, refs};
use common::eras::{
    build_in, db, know_all, made, mid, open_rows, price_by_grade, still_place, worth, ERAS,
};
use common::seasons::Farmland;
use common::{assert_saved_and_loaded, free_config};
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::{Fx, GoodId};
use fes_data::defs::{RecipeDef, RecipeLine};
use fes_data::EraSpan;
use fes_sim::agents::asset_prices::weekly_earnings;
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::credit_system::working_cash_need;
use fes_sim::agents::demand_forecast::DemandForecastSystem;
use fes_sim::agents::eras::TradeState;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::HABIT_CUSTOMARY;
use fes_sim::agents::order_system::QUARTER_WEEKS;
use fes_sim::agents::orders::RecipePlan;
use fes_sim::agents::production::lines::find_nearest_market;
use fes_sim::agents::production::{aid_week, lines_of};
use fes_sim::agents::{
    DemandForecast, DevelopmentState, FacilityTable, GroupTable, InputStore, ProductionSystem,
};
use fes_sim::economy::mining_rights::yearly_capacity;
use fes_sim::economy::MarketStore;
use fes_sim::seasons::crops::CropLine;
use fes_sim::testing::{dispatch_alone, run_alone};
use fes_sim::world::{Component, NodeTable};
use fes_sim::{Simulation, SimulationBuilder, System};
use std::sync::Arc;

/// What a store holds of each input before a run: enough for any method.
const HELD: i64 = 100;

/// Bakeries at one still place, from full stores.
struct Bakeries {
    sim: Simulation,
    rows: Vec<usize>,
}

impl Bakeries {
    fn new(count: usize) -> Self {
        let (sim, rows) = still_place(&vec!["bakery"; count]);
        let mut bakeries = Self { sim, rows };
        bakeries.fill_stores();
        bakeries
    }

    /// A bakery's recipe of an era.
    fn recipe(&self, era: u8) -> RecipeDef {
        let db = db(&self.sim);
        let def = self.sim.world().get::<FacilityTable>().def_index[self.rows[0]];
        let method = db.facilities[def as usize].method(era);
        assert_eq!(method.era, era);
        db.recipes[method.recipe].clone()
    }

    fn fill_stores(&mut self) {
        let recipe = self.recipe(2);
        let store = self.sim.context_mut().world.get_mut::<InputStore>();
        for &f in &self.rows {
            for line in recipe.inputs.iter().chain(&recipe.aids) {
                store.set_cap(f, line.good.0, HELD);
                store.add(f, line.good.0, HELD - store.held(f, line.good.0));
            }
        }
    }

    /// The method of era 2 from this turn on.
    fn change(&mut self, f: usize) {
        let turn = self.sim.turn();
        let table = self.sim.context_mut().world.get_mut::<FacilityTable>();
        table.set_method(f, 2, turn);
    }

    /// A week's production from full stores.
    fn run(&mut self) {
        self.fill_stores();
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<DemandForecast>().produced.fill(0);
        ProductionSystem.execute(self.sim.context_mut()).unwrap();
    }

    /// What `f` took out of its store of `flour`, `produce` and `mill_gear` in the last run.
    fn used(&self, f: usize) -> [i64; 3] {
        let store = self.sim.world().get::<InputStore>();
        ["flour", "produce", "mill_gear"].map(|key| HELD - store.held(f, mid(&self.sim, key).0))
    }

    /// What was made of bread and pastries in the last run.
    fn made(&self) -> [i64; 2] {
        made(&self.sim, ["bread", "pastries"])
    }
}

#[test]
fn a_changed_bakery_bakes_by_its_new_recipe_next_week() {
    let mut b = Bakeries::new(1);
    let f = b.rows[0];
    b.run();
    assert_eq!((b.used(f), b.made()), ([30, 0, 0], [45, 0]));
    b.change(f);
    b.run();
    assert_eq!((b.used(f), b.made()), ([30, 6, 1], [68, 12]));
}

#[test]
fn twins_of_two_methods_do_not_share_lines() {
    // The first of a kind at a place is the one whose lines the others copy.
    for changed in [0, 1] {
        let mut b = Bakeries::new(2);
        let (new, old) = (b.rows[changed], b.rows[1 - changed]);
        b.change(new);
        b.run();
        assert_eq!(b.used(new), [30, 6, 1], "changed: {changed}");
        assert_eq!(b.used(old), [30, 0, 0], "changed: {changed}");
        assert_eq!(b.made(), [68 + 45, 12]);
    }
}

/// How often the lines were built in the next week.
#[cfg(feature = "probe")]
fn builds(sim: &mut Simulation) -> u64 {
    let mut clock = 0.0;
    let mut now = move || {
        clock += 1.0;
        clock
    };
    sim.step_clocked(&mut now).expect("step");
    let counters = sim.probe_counters();
    let found = counters.iter().find(|(l, _)| *l == "lines_cache.builds");
    found.map_or(0, |c| c.1)
}

#[cfg(feature = "probe")]
#[test]
fn a_kept_line_table_notices_the_change() {
    let world = || {
        let mut sim = build_in(ERAS, 42);
        know_all(&mut sim, 2);
        sim
    };
    let mut kept = world();
    let week = (0..12).find(|_| builds(&mut kept) == 0);
    let week = week.expect("a week in which the lines are kept");
    let mut sim = world();
    for _ in 0..week {
        sim.step().unwrap();
    }
    let f = open_rows(&sim, "bakery")[0];
    let turn = sim.turn();
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    table.set_method(f, 2, turn);
    assert_eq!(builds(&mut sim), 1, "built once and kept from then on");
}

#[test]
fn worth_cash_need_and_aid_follow_the_method() {
    let mut b = Bakeries::new(1);
    let f = b.rows[0];
    price_by_grade(&mut b.sim);
    let read = |b: &Bakeries| {
        let (world, refs) = (b.sim.world(), refs(&b.sim));
        (
            weekly_earnings(world, refs, f),
            working_cash_need(world, refs, f),
        )
    };
    let aids = |b: &mut Bakeries| {
        b.run();
        let development = b.sim.world().get::<DevelopmentState>();
        [&development.aid_lined, &development.aid_aided].map(|runs| runs.iter().sum::<i32>())
    };
    let config = db(&b.sim).config.clone();
    let (old, new) = (b.recipe(1), b.recipe(2));
    let earned = |r: &RecipeDef| worth(&r.outputs) - worth(&r.inputs) - worth(&r.aids);
    let needed = |r: &RecipeDef| i64::from(config.working_weeks) * worth(&r.inputs);

    let before = read(&b);
    assert_eq!(aids(&mut b), [0, 0], "no aid to use");
    price_by_grade(&mut b.sim);
    b.change(f);
    let after = read(&b);
    assert_eq!(after.0 - before.0, earned(&new) - earned(&old));
    assert_eq!(after.1 - before.1, needed(&new) - needed(&old));
    assert_eq!(aids(&mut b), [1, 1], "a mill gear");
}

/// The nation's aid policies name the good a workshop makes first. No shipped type changes it
/// with its method.
#[test]
fn the_aid_terms_follow_the_method() {
    let mut b = Bakeries::new(1);
    let f = b.rows[0];
    let mut db = (*db(&b.sim)).clone();
    let def = b.sim.world().get::<FacilityTable>().def_index[f];
    let recipe = db.facilities[def as usize].method(2).recipe;
    db.recipes[recipe].outputs.reverse();
    let good = |b: &Bakeries| aid_week(b.sim.world(), &db).key[f] % db.base_good_count() as i32;
    assert_eq!(good(&b), mid(&b.sim, "bread").base_index());
    b.change(f);
    assert_eq!(good(&b), mid(&b.sim, "pastries").base_index());
}

/// Whether `now` holds at least `permille` of what `grown` had standing, good by good.
fn at_least(
    now: &[CropLine],
    units: fn(&CropLine) -> i64,
    grown: &[CropLine],
    permille: i32,
) -> bool {
    grown.iter().all(|old| {
        let same = now.iter().find(|line| line.good == old.good);
        same.map_or(0, units) >= old.growing * i64::from(permille) / 1000
    })
}

#[test]
fn a_crop_stands_through_a_change() {
    let source = free_config(&["world.prehistory_weeks,0"]);
    let span = EraSpan { start: 1, last: 2 };
    let builder = SimulationBuilder::from_data_in(&source, span, 42).expect("builder");
    let mut sim = builder.build().expect("build");
    know_all(&mut sim, 2);
    let mut land = Farmland::of(sim, "grain_farm");
    land.step(20);
    let in_field = |&&f: &&usize| land.growing(f) > 0 && land.left(f) == 0;
    let farm = land.farms.iter().find(in_field);
    let f = *farm.expect("a farm with a crop in the field");
    let standing = land.crops().lines(f).to_vec();
    land.table().set_method(f, 2, 20);
    assert_eq!(land.crops().lines(f), standing);
    let mut grown = standing;
    while land.left(f) == 0 {
        land.step(1);
        assert!(land.sim.turn() < 72, "a harvest");
        if land.left(f) == 0 {
            let lines = land.crops().lines(f).to_vec();
            assert!(
                at_least(&lines, |l| l.growing, &grown, 1000),
                "nothing is lost"
            );
            grown = lines;
        }
    }
    // The harvest is all that grew, by the yield of the year, and is brought in to its end.
    let (harvest, lines) = (land.season(f).yield_permille, land.crops().lines(f));
    assert!(at_least(lines, |l| l.target, &grown, harvest), "{lines:?}");
    while land.left(f) > 0 {
        land.step(1);
        assert!(land.sim.turn() < 104, "the end of the harvest");
    }
}

/// The workshop of a type that works in the sample world, once by each of its two methods.
fn by_each_method<T>(key: &str, mut read: impl FnMut(&mut Simulation, usize) -> T) -> [T; 2] {
    let mut sim = build_in(ERAS, 42);
    know_all(&mut sim, 2);
    let f = open_rows(&sim, key)[0];
    [1, 2].map(|era| {
        let table = sim.context_mut().world.get_mut::<FacilityTable>();
        table.set_method(f, era, 0);
        (table.level[f], table.efficiency[f]) = (1, Fx::ONE_RAW);
        read(&mut sim, f)
    })
}

#[test]
fn a_mine_is_measured_by_its_method() {
    let [old, new] = by_each_method("mine", |sim, f| {
        yearly_capacity(sim.world(), &sim.context().services, f)
    });
    // 50 and 75 units of ore a week, each rounded after the multiplier of the place.
    let off = new * 50 - old * 75;
    assert!(new > old && off.abs() < 52 * 75, "{old} {new}");
}

#[test]
fn a_changed_cartwright_opens_the_trade_in_wagons() {
    let opened = by_each_method("cartwright", |sim, _| {
        sim.step().expect("step");
        let wagon = mid(sim, "wagon").base_index() as usize;
        sim.world().get::<TradeState>().in_trade[wagon]
    });
    assert_eq!(opened, [0, 1]);
}

#[test]
fn a_sold_workshop_keeps_its_method() {
    let mut b = Bakeries::new(1);
    let f = b.rows[0];
    fund_local_bidder(&mut b.sim, f);
    // The seller and the buyer use the aid alike.
    let groups = b.sim.context_mut().world.get_mut::<GroupTable>();
    groups.aid_habit.fill(HABIT_CUSTOMARY);
    b.change(f);
    b.run();
    let made = (b.used(f), b.made());
    let turn = b.sim.turn();
    let table = b.sim.context_mut().world.get_mut::<FacilityTable>();
    let group = table.group[f];
    (table.owner[f], table.method_turn[f]) = (OWNER_BANK, 7);
    add_auction(&mut b.sim, f, 0, turn, 1, false);
    run_alone(&mut BankSystem, b.sim.context_mut()).expect("banks");
    dispatch_alone(b.sim.context_mut()).expect("events");
    let table = b.sim.world().get::<FacilityTable>();
    assert_eq!(table.owner[f], OWNER_NPC);
    assert_ne!(table.group[f], group, "it has a new owner");
    assert_eq!((table.method[f], table.method_turn[f]), (2, 7));
    b.run();
    assert_eq!((b.used(f), b.made()), made);
}

#[test]
fn methods_come_back_from_a_save() {
    let mut sim = build_in(ERAS, 42);
    know_all(&mut sim, 2);
    sim.context_mut().clock_mut().turn = 9;
    let bakeries = open_rows(&sim, "bakery");
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    table.set_method(bakeries[0], 2, 7);
    table.set_method(bakeries[1], 2, 9);
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let loaded = Simulation::load(db, map, &sim.save()).expect("load");
    let [before, after] = [&sim, &loaded].map(|sim| sim.world().get::<FacilityTable>());
    assert_eq!(before, after);
    assert_eq!(
        (after.method[bakeries[1]], after.method_turn[bakeries[1]]),
        (2, 9)
    );
    assert_eq!(lines_of(sim.context()), lines_of(loaded.context()));
}

/// A quarter of planning at a still place, where a market wants what a test says and nothing else.
struct Town {
    sim: Simulation,
    rows: Vec<usize>,
}

impl Town {
    fn new(kinds: &[&str]) -> Self {
        let (mut sim, rows) = still_place(kinds);
        sim.context_mut().clock_mut().turn = QUARTER_WEEKS;
        let db = Arc::make_mut(&mut sim.context_mut().services.database);
        // What the quarter before sold is all that is wanted.
        db.config.forecast_household_weight = Fx::ZERO;
        db.config.forecast_cover = Fx::ZERO;
        let forecast = sim.context_mut().world.get_mut::<DemandForecast>();
        *forecast = DemandForecast::new(forecast.plan.len());
        Self { sim, rows }
    }

    /// Lodges and butcheries that sell mid meat first: of the shipped types no two share the good
    /// they make first. A lodge has hides beside it.
    fn of_meat(kinds: &[&str]) -> Self {
        let mut town = Self::new(kinds);
        let (meat, hides) = (mid(&town.sim, "meat"), mid(&town.sim, "hides"));
        let mut makes = |kind: &str, goods: &[(GoodId, i32)]| {
            let recipe = town.recipe(kind, 1);
            let db = Arc::make_mut(&mut town.sim.context_mut().services.database);
            let line = |&(good, quantity): &(GoodId, i32)| RecipeLine { good, quantity };
            db.recipes[recipe].outputs = goods.iter().map(line).collect();
        };
        makes("hunting_lodge", &[(meat, 7), (hides, 10)]);
        makes("butchery", &[(meat, 24)]);
        town
    }

    /// The recipe of a type in an era, as an index.
    fn recipe(&self, kind: &str, era: u8) -> usize {
        let db = db(&self.sim);
        let def = db.facilities.iter().find(|def| def.key == kind);
        def.expect("a type").method(era).recipe
    }

    /// The cell the workshops of the place sell a good at.
    fn cell(&self, key: &str) -> usize {
        let good = mid(&self.sim, key).0;
        let (node, sim) = (self.table().node[self.rows[0]], self.sim.context());
        let (nodes, markets) = (
            sim.services.get::<NodeTable>(),
            sim.world.get::<MarketStore>(),
        );
        let found = find_nearest_market(nodes, markets, node, good);
        found.expect("a market").1
    }

    fn table(&self) -> &FacilityTable {
        self.sim.world().get::<FacilityTable>()
    }

    fn forecast(&self) -> &DemandForecast {
        self.sim.world().get::<DemandForecast>()
    }

    /// Plans a quarter in which `wanted` units of these goods are asked for.
    fn plan(&mut self, wanted: &[(&str, i64)]) {
        for &(key, units) in wanted {
            let cell = self.cell(key);
            let forecast = self.sim.context_mut().world.get_mut::<DemandForecast>();
            (forecast.forecast[cell], forecast.produced[cell]) = (units, units);
        }
        let mut system = DemandForecastSystem::default();
        system.execute(self.sim.context_mut()).unwrap();
    }

    /// The method of era 2 for the workshop `at`.
    fn change(&mut self, at: usize) {
        let table = self.sim.context_mut().world.get_mut::<FacilityTable>();
        table.set_method(self.rows[at], 2, QUARTER_WEEKS);
    }

    /// The plan of the recipe a type runs in an era, in permille.
    fn plan_of(&self, kind: &str, era: u8, first: &str) -> i64 {
        let (recipe, cell) = (self.recipe(kind, era), self.cell(first));
        permille(self.forecast().plan_of(&db(&self.sim), cell, recipe))
    }

    /// `plan_of` as a founder reads it.
    fn asked_plan(&self, kind: &str, era: u8, first: &str) -> i64 {
        let (recipe, cell) = (self.recipe(kind, era), self.cell(first));
        permille(self.forecast().asked_plan(&db(&self.sim), cell, recipe))
    }

    /// A week's production at `level` with all that the workshops need. Gives what each took of
    /// its first input.
    fn work(&mut self, level: i32) -> Vec<i64> {
        let (db, held) = (db(&self.sim), 1_000 * i64::from(level));
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<DemandForecast>().produced.fill(0);
        let table = world.get_mut::<FacilityTable>();
        self.rows.iter().for_each(|&f| table.level[f] = level);
        let recipes: Vec<&RecipeDef> = self.rows.iter().map(|&f| table.recipe_of(&db, f)).collect();
        let store = world.get_mut::<InputStore>();
        for (&f, recipe) in self.rows.iter().zip(&recipes) {
            for line in recipe.inputs.iter().chain(&recipe.aids) {
                store.set_cap(f, line.good.0, held);
                store.add(f, line.good.0, held - store.held(f, line.good.0));
            }
        }
        ProductionSystem.execute(self.sim.context_mut()).unwrap();
        let store = self.sim.world().get::<InputStore>();
        let took = |(&f, recipe): (&usize, &&RecipeDef)| {
            let input = recipe.inputs.first();
            input.map_or(0, |line| held - store.held(f, line.good.0))
        };
        self.rows.iter().zip(&recipes).map(took).collect()
    }
}

fn permille(raw: i64) -> i64 {
    Fx::from_raw(raw).mul_int(1000)
}

/// More than any test's workshops can make.
const IN_FULL: i64 = 1_000_000;

#[test]
fn two_recipes_of_one_cell_keep_their_own_plans() {
    let mut town = Town::of_meat(&["hunting_lodge", "butchery"]);
    town.plan(&[("meat", IN_FULL), ("hides", 0)]);
    // 7 of the lodge's 17 units are wanted.
    assert_eq!(town.plan_of("hunting_lodge", 1, "meat"), 412);
    assert_eq!(town.plan_of("butchery", 1, "meat"), 1000);
    // Level 5 runs 10 times the recipe.
    assert_eq!(town.work(5), [0, 300], "livestock");
    assert_eq!(made(&town.sim, ["meat", "hides"]), [240 + 29, 41]);
}

#[test]
fn row_order_does_not_change_a_plan() {
    let plans = |kinds: &[&str]| {
        let mut town = Town::of_meat(kinds);
        town.plan(&[("meat", IN_FULL)]);
        let of_cell = permille(town.forecast().plan[town.cell("meat")]);
        (of_cell, town.forecast().clone())
    };
    let [first, last] =
        [["hunting_lodge", "butchery"], ["butchery", "hunting_lodge"]].map(|kinds| plans(&kinds));
    assert_eq!((first.0, last.0), (1000, 1000), "the largest of the cell");
    assert_eq!(first.1, last.1);
    assert_eq!(first.1.by_recipe.len(), 2);
}

#[test]
fn a_recipe_new_to_a_cell_starts_with_the_cells_plan() {
    let mut town = Town::new(&["tailor", "tailor"]);
    // Half of what two of them sew in 13 weeks at 28.
    town.plan(&[("clothes", 364)]);
    assert_eq!(town.plan_of("tailor", 1, "clothes"), 500);
    town.change(1);
    assert_eq!(town.plan_of("tailor", 2, "clothes"), 500);
    assert_eq!(town.work(5), [120, 120], "cloth");
    // A quarter later each has its own: 6 of the new one's 48 are fine clothes nobody asked for.
    town.plan(&[("clothes", IN_FULL)]);
    let plans = [1, 2].map(|era| town.plan_of("tailor", era, "clothes"));
    assert_eq!(plans, [1000, 875]);
    assert_eq!(town.work(5), [240, 210], "cloth");
}

#[test]
fn the_use_of_a_glutted_maker_is_seen_below_the_least_plan() {
    let mut town = Town::of_meat(&["butchery"]);
    let f = town.rows[0];
    let table = town.sim.context_mut().world.get_mut::<FacilityTable>();
    table.level[f] = 5;
    // A twentieth of 13 weeks at 240.
    town.plan(&[("meat", 156)]);
    let key = (town.cell("meat") as i32, town.recipe("butchery", 1) as u32);
    let own = town.forecast().by_recipe[&key];
    assert_eq!((permille(own.plan()), permille(own.used)), (100, 50));
}

#[test]
fn a_toolsmith_runs_for_what_is_wanted_more() {
    let mut town = Town::new(&["toolsmith", "toolsmith"]);
    town.plan(&[("hand_tools", 0)]);
    assert_eq!(town.plan_of("toolsmith", 1, "hand_tools"), 100);
    town.change(1);
    // New to its cell it does not wait for the hand tools.
    assert_eq!(town.plan_of("toolsmith", 2, "hand_tools"), 1000);
    assert_eq!(town.work(5), [6, 60], "iron");
    town.plan(&[("hand_tools", 0), ("mill_gear", IN_FULL)]);
    assert_eq!(town.plan_of("toolsmith", 1, "hand_tools"), 100);
    assert_eq!(town.plan_of("toolsmith", 2, "hand_tools"), 1000);
    assert_eq!(town.work(5), [6, 60], "iron");
    assert_eq!(town.asked_plan("toolsmith", 2, "hand_tools"), 1000);
    town.plan(&[("hand_tools", IN_FULL), ("mill_gear", 0)]);
    assert_eq!(town.plan_of("toolsmith", 2, "hand_tools"), 1000);
    assert_eq!(town.work(5), [60, 60], "iron");
    // Who would found one looks at the gears alone.
    assert_eq!(town.asked_plan("toolsmith", 2, "hand_tools"), 100);
    assert_eq!(town.asked_plan("toolsmith", 1, "hand_tools"), 1000);
    town.plan(&[("hand_tools", 0), ("mill_gear", 0)]);
    assert_eq!(town.plan_of("toolsmith", 2, "hand_tools"), 100);
}

/// A smith asks for iron by the plan it runs at, whichever of its goods sets it.
#[test]
fn a_toolsmith_asks_for_iron_by_what_is_wanted_more() {
    let mut town = Town::new(&["iron_smelter", "toolsmith"]);
    town.change(1);
    let db = Arc::make_mut(&mut town.sim.context_mut().services.database);
    db.config.forecast_household_weight = Fx::from_permille(500);
    let smelter = (
        town.cell("iron") as i32,
        town.recipe("iron_smelter", 1) as u32,
    );
    let mut iron = |tools: i64, gears: i64| {
        town.plan(&[("hand_tools", tools), ("mill_gear", gears)]);
        town.forecast().by_recipe[&smelter].used
    };
    let [little, by_tools, by_gears] =
        [(0, 0), (IN_FULL, 0), (0, IN_FULL)].map(|(t, g)| iron(t, g));
    assert!(little < by_tools, "{little} {by_tools}");
    assert_eq!(by_tools, by_gears);
}

/// Who is new to a cell plans as those who make the same machine there, by whatever recipe.
#[test]
fn a_new_maker_plans_as_the_others_of_its_machine() {
    let db = db(&build_in((1, 4), 42));
    let recipe = |kind: &str, era: u8| {
        let def = db.facilities.iter().find(|def| def.key == kind);
        def.expect("a type").method(era).recipe
    };
    let smith = |era: u8| recipe("toolsmith", era);
    let plans = |of_cell: i64, rows: &[(i32, usize, i64)]| {
        let mut forecast = DemandForecast::new(2);
        forecast.plan[1] = Fx::from_permille(of_cell).raw();
        let row = |&(cell, recipe, permille): &(i32, usize, i64)| {
            let plan = Fx::from_permille(permille).raw();
            ((cell, recipe as u32), RecipePlan::new(plan, plan))
        };
        forecast.by_recipe = rows.iter().map(row).collect();
        [
            permille(forecast.plan_of(&db, 1, smith(4))),
            permille(forecast.asked_plan(&db, 1, smith(4))),
        ]
    };
    let planned = |rows: &[(i32, usize, i64)]| {
        let [plan, asked] = plans(100, rows);
        assert_eq!(plan, asked, "the cell plans less");
        plan
    };
    let foundry = recipe("gear_foundry", 3);
    let others = [(1, smith(1), 200), (1, foundry, 300), (0, smith(2), 400)];
    assert_eq!(planned(&[]), 1000);
    assert_eq!(planned(&others), 1000, "no machine, another, another cell");
    let siblings = [(1, smith(2), 600), (1, smith(3), 500)];
    assert_eq!(planned(&siblings[1..]), 500);
    assert_eq!(planned(&siblings), 600, "the busiest");
    let own = [(1, smith(2), 600), (1, smith(4), 500)];
    assert_eq!(planned(&own), 500, "its own before all");
    let of_cell = |plan: i64| plans(plan, &siblings);
    assert_eq!([500, 700].map(of_cell), [[600, 600], [700, 600]], "tools");
}

/// The plan of a cell speaks of the good sold there, not of the gears its only maker may run for.
#[test]
fn the_plan_of_a_cell_is_that_of_its_good() {
    let mut town = Town::new(&["toolsmith"]);
    town.change(0);
    town.plan(&[("hand_tools", 0), ("mill_gear", IN_FULL)]);
    let plans = [1, 2].map(|era| town.plan_of("toolsmith", era, "hand_tools"));
    assert_eq!(plans, [100, 1000]);
    town.plan(&[("hand_tools", IN_FULL), ("mill_gear", 0)]);
    let plans = [1, 2].map(|era| town.plan_of("toolsmith", era, "hand_tools"));
    assert_eq!(plans, [1000, 1000]);
}

#[test]
fn plans_of_recipes_come_back_from_a_save() {
    const ROW: usize = 32;
    let mut town = Town::new(&["toolsmith", "toolsmith"]);
    town.change(1);
    town.plan(&[("hand_tools", IN_FULL), ("mill_gear", 0)]);
    let kept = town.forecast();
    let shown = |forecast: &DemandForecast| -> Vec<[i64; 2]> {
        let rows = forecast.by_recipe.values();
        rows.map(|own| [own.asked, own.rest].map(permille))
            .collect()
    };
    assert_eq!(shown(kept), [[1000, 1000], [100, 1000]]);
    let mut bytes = DotNetWriter::new(Vec::new());
    kept.write(&mut bytes);
    let mut read = DemandForecast::new(kept.plan.len());
    let bytes = bytes.into_inner();
    read.read(&mut DotNetReader::new(&bytes), kept.version())
        .unwrap();
    assert_eq!(&read, kept);
    // Version 3 knows one plan of a row, version 2 the plans of the cells alone.
    let (cells, rows) = bytes.split_at(bytes.len() - 2 * ROW);
    let third: Vec<u8> = rows
        .chunks(ROW)
        .flat_map(|row| &row[..24])
        .copied()
        .collect();
    let third = [cells, &third].concat();
    read.read(&mut DotNetReader::new(&third), 3).unwrap();
    assert_eq!(shown(&read), [[1000, 1000], [100, 100]]);
    let before = &cells[..cells.len() - 4];
    read.read(&mut DotNetReader::new(before), 2).unwrap();
    assert!(read.by_recipe.is_empty());
    assert_eq!(read.plan, kept.plan);
    for unknown in [0, 5] {
        assert!(read.read(&mut DotNetReader::new(&bytes), unknown).is_err());
    }
    let short = &bytes[..bytes.len() - 1];
    assert!(read.read(&mut DotNetReader::new(short), 4).is_err());
    let last = &rows[ROW..];
    let twice = [cells, last, last].concat();
    assert!(read.read(&mut DotNetReader::new(&twice), 4).is_err());
}
