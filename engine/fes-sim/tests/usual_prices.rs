//! What goods usually cost follows the methods in use (era change P1 to P6, S2).
use crate::common;
use common::assert_saved_and_loaded;
use common::bank_kit::refs;
use common::eras::{build_in, db, mid, still_place};
use fes_core::testing::{flat_free_data_dir, free_data_dir, fullscale_data_dir};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeLine;
use fes_data::{EraSpan, FileDataSource};
use fes_sim::agents::asset_prices::weekly_earnings;
use fes_sim::agents::eras::TradeState;
use fes_sim::agents::places::add_prices;
use fes_sim::agents::requests::town::anchor_price;
use fes_sim::agents::{FacilityTable, InputStore, ProductionSystem};
use fes_sim::economy::mining_rights::{mined_metal, METAL_KEYS};
use fes_sim::economy::usual_prices::{at_start, close_year, method_figure};
use fes_sim::economy::{
    CurrencyState, HouseholdCash, MarketStore, MiningRights, MiningRightsSystem, PricingSystem,
};
use fes_sim::testing::eras::{set_base_price, set_figure};
use fes_sim::testing::run_alone;
use fes_sim::world::NodeTable;
use fes_sim::{SimClock, Simulation};
use std::path::PathBuf;
use std::sync::Arc;

fn load(dir: PathBuf, start: u8, last: u8) -> GameDatabase {
    let span = EraSpan { start, last };
    GameDatabase::load_eras(&FileDataSource::new(dir), span).expect("data")
}

fn base_prices(db: &GameDatabase) -> Vec<i32> {
    db.goods.iter().map(|good| good.base_price).collect()
}

fn index_of(db: &GameDatabase, key: &str) -> usize {
    let found = db.facilities.iter().position(|def| def.key == key);
    found.expect("a type")
}

fn figure(sim: &Simulation, key: &str) -> i32 {
    sim.world().get::<TradeState>().figure[mid(sim, key).base_index() as usize]
}

fn close(sim: &mut Simulation) {
    let db = db(sim);
    close_year(&mut sim.context_mut().world, &db);
}

/// Gives the first two methods of a bakery one input of 10 at 1,000 and one output at 1,500: 8 a
/// run by the first, `more` by the second. The first leaves 2,000 above its input.
fn plain_bakery(db: &mut GameDatabase, more: i32) {
    let good = |key| db.try_get_good(key, QualityGrade::Mid).expect("a good");
    let (flour, bread) = (good("flour"), good("bread"));
    let methods = db.facilities[index_of(db, "bakery")].methods.clone();
    for (method, quantity) in methods.iter().zip([8, more]) {
        let recipe = &mut db.recipes[method.recipe];
        let line = |good, quantity| RecipeLine { good, quantity };
        recipe.inputs = vec![line(flour, 10)];
        recipe.aids = Vec::new();
        recipe.outputs = vec![line(bread, quantity)];
    }
    db.goods[flour.0 as usize].base_price = 1_000;
    db.goods[bread.0 as usize].base_price = 1_500;
}

/// One bakery in a still world, at the second of the methods of `plain_bakery`.
fn changed_bakery(more: i32) -> Simulation {
    let (mut sim, rows) = still_place(&["bakery"]);
    let ctx = sim.context_mut();
    let data = Arc::make_mut(&mut ctx.services.database);
    plain_bakery(data, more);
    let markets = ctx.world.get_mut::<MarketStore>();
    for good in &data.goods {
        set_base_price(markets, good.id.0, good.base_price);
    }
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.set_method(rows[0], 2, 0);
    sim
}

#[test]
fn era_one_costs_one_thousand() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        for last in [1, 4] {
            let db = load(dir.clone(), 1, last);
            assert!(at_start(&db).iter().all(|&figure| figure == 1000));
            let usual = base_prices(&db);
            for def in db.start_types() {
                let first = method_figure(&db, &usual, def, def.methods[0]);
                assert_eq!(first, 1000, "{}", def.key);
            }
        }
    }
}

#[test]
fn a_later_start_settles_below_the_first_era() {
    let db = load(free_data_dir(), 3, 3);
    let figures = at_start(&db);
    let of = |key| {
        figures[db
            .try_get_good(key, QualityGrade::Mid)
            .unwrap()
            .base_index() as usize]
    };
    assert!(of("bread") < 1000 && of("grain") < 1000);
    assert_eq!(METAL_KEYS.map(of), [1000, 1000]);
}

#[test]
fn a_later_start_opens_its_markets_at_the_usual_price() {
    let sim = build_in((2, 2), 42);
    let config = &db(&sim).config;
    let markets = sim.world().get::<MarketStore>();
    let mut cheaper = 0;
    for cell in 0..markets.cell_count() {
        let good = markets.cell_good[cell] as usize;
        let special = markets.cell_specialty[cell] != 0;
        let anchor = [Fx::ONE, config.specialty_price_multiplier][usize::from(special)];
        let usual = anchor.mul_int(i64::from(markets.good_usual_price[good]));
        assert_eq!(i64::from(markets.price[cell]), usual.max(100));
        cheaper += i32::from(markets.good_usual_price[good] < markets.good_base_price[good]);
    }
    assert!(cheaper > 0);
}

#[test]
fn more_from_the_same_is_cheaper() {
    let mut db = load(flat_free_data_dir(), 1, 2);
    plain_bakery(&mut db, 12);
    let def = &db.facilities[index_of(&db, "bakery")];
    let figures = [0, 1].map(|m| method_figure(&db, &base_prices(&db), def, def.methods[m]));
    assert_eq!(figures, [1000, 666]);
}

#[test]
fn two_outputs_share_one_figure() {
    let (mut sim, rows) = still_place(&["bakery"]);
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.set_method(rows[0], 2, 0);
    close(&mut sim);
    let bread = figure(&sim, "bread");
    assert!(bread < 1000, "{bread}");
    assert_eq!(bread, figure(&sim, "pastries"));
}

#[test]
fn a_larger_workshop_counts_for_more() {
    let (mut sim, rows) = still_place(&["bakery", "bakery"]);
    let mut other = |levels: [i32; 2]| {
        let world = &mut sim.context_mut().world;
        let facilities = world.get_mut::<FacilityTable>();
        facilities.set_method(rows[0], 2, 0);
        for (&f, level) in rows.iter().zip(levels) {
            facilities.level[f] = level;
        }
        let bread = mid(&sim, "bread");
        set_figure(&mut sim.context_mut().world, bread, 1000);
        close(&mut sim);
        figure(&sim, "bread")
    };
    let [alone, even, small] = [[1, 0], [1, 1], [1, 3]].map(&mut other);
    assert!(alone < even && even < small && small < 1000);
}

#[test]
fn cheaper_inputs_pass_on() {
    let mut db = load(flat_free_data_dir(), 1, 2);
    plain_bakery(&mut db, 12);
    let flour = db.try_get_good("flour", QualityGrade::Mid).unwrap();
    let mut usual = base_prices(&db);
    usual[flour.0 as usize] = 700;
    let def = &db.facilities[index_of(&db, "bakery")];
    // 10 flour are 10,000 of the 12,000 that 8 loaves cost.
    let first = method_figure(&db, &usual, def, def.methods[0]);
    assert_eq!(first, 1000 - 300 * 10 / 12);
}

#[test]
fn the_figure_moves_three_tenths_a_year_and_not_below_its_floor() {
    let mut sim = changed_bakery(12);
    let years = [(); 2].map(|()| {
        close(&mut sim);
        figure(&sim, "bread")
    });
    assert_eq!(years, [900, 830]);
    assert_eq!(figure(&sim, "timber"), 1000, "nobody makes it");

    let mut sim = changed_bakery(12_000);
    (0..20).for_each(|_| close(&mut sim));
    assert_eq!(figure(&sim, "bread"), 100);
}

#[test]
fn the_new_year_closes_the_figures() {
    let mut sim = changed_bakery(12);
    let mut eras = fes_sim::agents::eras::EraSystem;
    for (turn, expected) in [(0, 1000), (51, 1000), (52, 900), (53, 900), (104, 830)] {
        sim.context_mut().world.get_mut::<SimClock>().turn = turn;
        run_alone(&mut eras, sim.context_mut()).unwrap();
        assert_eq!(figure(&sim, "bread"), expected, "turn {turn}");
    }
}

/// The market of the first city of a still world and its cell of a good.
fn city_cell(sim: &Simulation, good: GoodId) -> (usize, usize) {
    let markets = sim.world().get::<MarketStore>();
    let nodes = sim.context().services.get::<NodeTable>();
    let is_city = |&n: &usize| nodes.level_of(n as i32) == fes_core::WorldLevel::City;
    let city = (0..nodes.count()).find(is_city).expect("a city");
    (city, markets.try_find_cell(city, good.0).expect("a cell"))
}

fn anchor(sim: &Simulation, (node, cell): (usize, usize)) -> i64 {
    let (ctx, db) = (sim.context(), db(sim));
    let nodes = ctx.services.get::<NodeTable>();
    let world = &ctx.world;
    anchor_price(
        &db,
        world.get(),
        world.get::<CurrencyState>(),
        nodes,
        (node, cell),
    )
}

#[test]
fn the_market_is_pulled_to_the_usual_price() {
    let (mut sim, _) = still_place(&["bakery"]);
    let timber = mid(&sim, "timber");
    set_figure(&mut sim.context_mut().world, timber, 500);
    let place = city_cell(&sim, timber);
    let base = i64::from(db(&sim).good(timber).base_price);
    let mut pricing = PricingSystem::default();
    for turn in 1..=150 {
        sim.context_mut().world.get_mut::<SimClock>().turn = turn;
        run_alone(&mut pricing, sim.context_mut()).unwrap();
    }
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(markets.weekly_demand[place.1], 0, "nobody asks for it");
    let price = i64::from(markets.price[place.1]);
    let usual = anchor(&sim, place);
    assert!(usual < base * 6 / 10);
    assert!((price - usual).abs() <= usual / 50, "{price} at {usual}");
}

/// The wages a week of a still bakery that bakes `loaves` a run, at this figure for bread.
fn wages(loaves: i32, figure: i32) -> i64 {
    let (mut sim, rows) = still_place(&["bakery"]);
    let ctx = sim.context_mut();
    let data = Arc::make_mut(&mut ctx.services.database);
    data.config.facility_upkeep.fill(0);
    data.config.dividend_share = Fx::ZERO;
    data.config.facility_output_wage = Fx::ONE / Fx::from_int(5);
    plain_bakery(data, 0);
    let method = data.facilities[index_of(data, "bakery")].methods[0];
    data.recipes[method.recipe].outputs[0].quantity = loaves;
    let bread = data.recipes[method.recipe].outputs[0].good;
    let markets = ctx.world.get_mut::<MarketStore>();
    set_base_price(markets, bread.0, 1_500);
    set_figure(&mut ctx.world, bread, figure);
    let flour = mid(&sim, "flour");
    let store = sim.context_mut().world.get_mut::<InputStore>();
    store.set_cap(rows[0], flour.0, 100);
    store.add(rows[0], flour.0, 100);
    let coins = |sim: &Simulation| sim.world().get::<HouseholdCash>().cash.iter().sum::<i64>();
    let before = coins(&sim);
    run_alone(&mut ProductionSystem, sim.context_mut()).unwrap();
    coins(&sim) - before
}

#[test]
fn wages_a_run_stay_when_a_batch_grows() {
    let (before, after) = (wages(100, 1000), wages(150, 667));
    assert!(before > 0);
    // 150 loaves at 667 of 1000 are worth 100.05 at the whole price.
    assert!(
        (after - before).abs() <= before / 1000,
        "{before} and {after}"
    );
}

/// The loaves the first city wants a week at `price` permille of the base price.
fn loaves_wanted(price: i64, figure: i32) -> i32 {
    let mut sim = build_in((1, 1), 42);
    let bread = mid(&sim, "bread");
    set_figure(&mut sim.context_mut().world, bread, figure);
    let (_, cell) = city_cell(&sim, bread);
    let base = i64::from(db(&sim).good(bread).base_price);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    markets.price[cell] = (base * price / 1000) as i32;
    run_alone(&mut PricingSystem::default(), sim.context_mut()).unwrap();
    sim.world().get::<MarketStore>().weekly_demand[cell]
}

#[test]
fn households_eat_more_of_cheaper_bread() {
    let [before, cheaper] = [(1000, 1000), (700, 700)].map(|(p, f)| loaves_wanted(p, f));
    assert!(before > 0 && cheaper > before, "{before} and {cheaper}");
    assert_eq!(
        cheaper,
        loaves_wanted(700, 1000),
        "the figure asks for none"
    );
}

#[test]
fn coin_metals_keep_their_price_and_their_quota() {
    let quota = |era: u8| {
        let mut sim = build_in((1, 4), 42);
        let db = db(&sim);
        let world = &mut sim.context_mut().world;
        let facilities = world.get_mut::<FacilityTable>();
        for f in 0..facilities.count() {
            if mined_metal(&db, facilities.def_index[f]).is_some() {
                facilities.set_method(f, era, 0);
            }
        }
        world.get_mut::<SimClock>().turn = 52;
        close(&mut sim);
        assert_eq!(METAL_KEYS.map(|key| figure(&sim, key)), [1000, 1000]);
        run_alone(&mut MiningRightsSystem, sim.context_mut()).unwrap();
        sim.world().get::<MiningRights>().quota.clone()
    };
    let (first, fourth) = (quota(1), quota(4));
    assert!(first.iter().sum::<i64>() > 0);
    assert!(first.iter().zip(&fourth).all(|(old, new)| new >= old));
}

#[test]
fn money_does_not_move_the_figure() {
    let figures = |times: i64| {
        let mut sim = changed_bakery(12);
        let world = &mut sim.context_mut().world;
        let money = world.get_mut::<CurrencyState>();
        money
            .price_index
            .iter_mut()
            .for_each(|index| *index = *index * Fx::from_int(times));
        let markets = world.get_mut::<MarketStore>();
        markets
            .price
            .iter_mut()
            .for_each(|price| *price *= times as i32);
        close(&mut sim);
        sim.world().get::<TradeState>().figure.clone()
    };
    assert_eq!(figures(1), figures(2));
}

#[test]
fn figures_come_back_from_a_save() {
    let mut sim = build_in((1, 2), 42);
    let bread = mid(&sim, "bread");
    set_figure(&mut sim.context_mut().world, bread, 640);
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let loaded = Simulation::load(db, map, &sim.save()).expect("load");
    assert_eq!(figure(&loaded, "bread"), 640);
    let usual = |sim: &Simulation| sim.world().get::<MarketStore>().good_usual_price.clone();
    assert_eq!(usual(&loaded), usual(&sim));
}

#[test]
fn what_is_paid_by_a_price_takes_the_usual_one() {
    let (mut sim, rows) = still_place(&["bakery"]);
    let ctx = sim.context_mut();
    Arc::make_mut(&mut ctx.services.database)
        .config
        .facility_output_wage = Fx::ONE / Fx::from_int(5);
    let bread = mid(&sim, "bread");
    let place = city_cell(&sim, bread);
    let read = |sim: &Simulation| {
        let ctx = sim.context();
        let earned = weekly_earnings(&ctx.world, refs(sim), rows[0]);
        let (mut price, mut dear) = (0, 0);
        let markets = ctx.world.get::<MarketStore>();
        add_prices(markets, &[place.0 as i32], bread.0, &mut price, &mut dear);
        (anchor(sim, place), dear, earned)
    };
    let whole = read(&sim);
    set_figure(&mut sim.context_mut().world, bread, 500);
    let half = read(&sim);
    assert_eq!((half.0, half.1), (whole.0 / 2, whole.1 / 2));
    assert!(half.2 > whole.2, "less is paid for the same loaves");
}
