//! A workshop runs the method of its own row, whatever its neighbours of the same type run (era
//! change M1, M8, S1, S3).
use crate::common;
use common::bank_kit::{add_auction, fund_local_bidder, refs};
use common::eras::{build_in, build_with, know_all, mid};
use common::seasons::Farmland;
use common::{assert_saved_and_loaded, clear_market_cell, free_config};
use fes_core::{Fx, GoodId};
use fes_data::database::GameDatabase;
use fes_data::defs::{RecipeDef, RecipeLine};
use fes_data::EraSpan;
use fes_sim::agents::asset_prices::weekly_earnings;
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::credit_system::working_cash_need;
use fes_sim::agents::eras::TradeState;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::production::{aid_week, lines_of};
use fes_sim::agents::{
    DemandForecast, DevelopmentState, FacilityTable, InputStore, LodState, ProductionSystem,
};
use fes_sim::economy::mining_rights::yearly_capacity;
use fes_sim::economy::MarketStore;
use fes_sim::seasons::crops::CropLine;
use fes_sim::testing::{dispatch_alone, run_alone};
use fes_sim::{Simulation, SimulationBuilder, System};
use std::sync::Arc;

const ERAS: (u8, u8) = (1, 2);
/// What a store holds of each input before a run: enough for any method.
const HELD: i64 = 100;

fn db(sim: &Simulation) -> Arc<GameDatabase> {
    sim.context().services.database.clone()
}

/// The open workshops of a type.
fn open_rows(sim: &Simulation, key: &str) -> Vec<usize> {
    let (db, table) = (db(sim), sim.world().get::<FacilityTable>());
    (0..table.count())
        .filter(|&f| db.facilities[table.def_index[f] as usize].key == key && table.level[f] > 0)
        .collect()
}

/// What the tests ask for a unit: more for a better grade, so that a quality aid pays.
fn price(good: GoodId) -> i64 {
    100 * (1 + good.grade() as i64)
}

fn worth(lines: &[RecipeLine]) -> i64 {
    let each = |l: &RecipeLine| i64::from(l.quantity) * price(l.good);
    lines.iter().map(each).sum()
}

/// The sample world of two known eras in which nothing works but `rows` bakeries at one place,
/// from full stores and beside empty shelves.
struct Bakeries {
    sim: Simulation,
    rows: Vec<usize>,
}

impl Bakeries {
    fn new(count: usize) -> Self {
        let still = [
            "production.variance_permille,0",
            "facility.output_wage_permille,0",
        ];
        let mut sim = build_with(ERAS, 42, &still);
        know_all(&mut sim, 2);
        let first = open_rows(&sim, "bakery")[0];
        let table = sim.context_mut().world.get_mut::<FacilityTable>();
        // Rows that stand become the others, so that no table has to learn of a new one.
        let others = (0..table.count()).filter(|&f| f != first).take(count - 1);
        let rows: Vec<usize> = others.chain([first]).collect();
        let (node, def) = (table.node[first], table.def_index[first]);
        table.level.fill(0);
        for &f in &rows {
            (table.node[f], table.def_index[f]) = (node, def);
            (table.level[f], table.cash[f]) = (1, 1_000_000);
            table.efficiency[f] = Fx::ONE_RAW;
        }
        let world = &mut sim.context_mut().world;
        *world.get_mut::<InputStore>() = InputStore::default();
        world.get_mut::<DemandForecast>().plan.fill(Fx::ONE_RAW);
        let markets = world.get_mut::<MarketStore>();
        (0..markets.cell_count()).for_each(|cell| clear_market_cell(markets, cell));
        let services = &mut sim.context_mut().services;
        services.get_mut::<LodState>().detail.fill(0);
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

    /// What was made of `bread` and `pastries` in the last run, in any grade.
    fn made(&self) -> [i64; 2] {
        let markets = self.sim.world().get::<MarketStore>();
        let produced = &self.sim.world().get::<DemandForecast>().produced;
        ["bread", "pastries"].map(|key| {
            let base = mid(&self.sim, key).base_index();
            let cells = markets.cell_good.iter().zip(produced);
            let of_good = cells.filter(|(&good, _)| GoodId(good).base_index() == base);
            of_good.map(|(_, &units)| units).sum()
        })
    }

    fn price_all(&mut self) {
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let cells = markets.price.iter_mut().zip(&markets.cell_good);
        cells.for_each(|(asked, &good)| *asked = price(GoodId(good)) as i32);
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
    b.price_all();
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
    b.price_all();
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
    b.change(f);
    b.run();
    let made = (b.used(f), b.made());
    let turn = b.sim.turn();
    let table = b.sim.context_mut().world.get_mut::<FacilityTable>();
    let group = table.group[f];
    (table.owner[f], table.method_turn[f]) = (OWNER_BANK, 7);
    fund_local_bidder(&mut b.sim, f);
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
