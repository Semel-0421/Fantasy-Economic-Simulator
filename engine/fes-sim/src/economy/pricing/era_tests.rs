//! What households want of a good that is new or cheaper than it was (era change U1, U2, P3).
use super::*;
use crate::agents::demand_forecast::{at_anchor, wholesale_retail, RetailPrice};
use crate::agents::eras::{open_doors, TradeState};
use crate::testing::eras::{finish, four_eras, set_figure};
use std::sync::Arc;

/// What the households of each city ask of the good at the price it stands at, by its cell, if
/// they can pay for all they wish.
fn basic_wishes(ctx: &mut SimContext, good: GoodId) -> Vec<(usize, i64)> {
    let mut cash = ctx.world.get::<HouseholdCash>().clone();
    let pass = scratch(&ctx.services, &ctx.world, ctx.turn(), &mut cash);
    let mut curve = CurveMemo::default();
    curve.prepare(&pass.demand);
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let cities = (0..nodes.count()).filter(|&n| nodes.level_of(n as i32) == WorldLevel::City);
    let mut wish = |n: usize| {
        let cell = markets.try_find_cell(n, good.0)?;
        let value = pass.value_mul(n, cell, markets);
        let base = i64::from(markets.good_base_price[good.0 as usize]);
        let usual = Fx::from_raw(value).mul_int(base) as i32;
        assert_eq!(
            markets.price[cell], usual,
            "a resting price is the usual one"
        );
        let wish = pass.own_wish(n, good.0 as usize, usual, value, markets, &mut curve);
        Some((cell, wish.units))
    };
    cities.filter_map(&mut wish).collect()
}

#[test]
fn households_begin_with_the_basic_wish() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    let db = Arc::clone(&ctx.services.database);
    let soap = db.try_get_good("soap", QualityGrade::Mid).expect("soap");
    let tech = db.tech_of_good(soap.base_index()).expect("its node");
    finish(&mut ctx.world, 0, tech);
    ctx.world
        .get_mut::<HouseholdCash>()
        .quintile_cash
        .fill(1 << 40);
    PricingSystem::default().execute(ctx).unwrap();
    let asked = |ctx: &SimContext, cells: &[(usize, i64)]| {
        let markets = ctx.world.get::<MarketStore>();
        let asked = cells
            .iter()
            .map(|&(c, _)| i64::from(markets.weekly_demand[c]));
        asked.collect::<Vec<_>>()
    };
    // Shut, it is asked for by nobody; the first unit stands in one city alone.
    let shut = basic_wishes(ctx, soap);
    assert!(
        shut.iter().all(|&(_, units)| units == 0) && asked(ctx, &shut).iter().sum::<i64>() == 0
    );
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.stock[shut[0].0] = 1;
    open_doors(&mut ctx.world, &db);

    let wished = basic_wishes(ctx, soap);
    PricingSystem::default().execute(ctx).unwrap();
    let first = asked(ctx, &wished);
    let wished: Vec<i64> = wished.into_iter().map(|(_, units)| units).collect();
    assert!(wished.iter().sum::<i64>() > 0);
    assert_eq!(first, wished);
}

/// A city whose modifiers are neutral for the good, and its plain cell of it.
fn plain_cell(ctx: &SimContext, good: GoodId) -> (usize, usize) {
    let (nodes, flows) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<MarketFlows>(),
    );
    let markets = ctx.world.get::<MarketStore>();
    let category = markets.good_category[good.0 as usize] as usize;
    let neutral = |&n: &usize| {
        let of = |target| flows.multipliers[flows.multiplier_index(n, category, target)];
        nodes.level_of(n as i32) == WorldLevel::City && [1, 2].map(of) == [Fx::ONE_RAW; 2]
    };
    let cell = |n| Some((n, markets.try_find_cell(n, good.0)?));
    let mut cells = (0..nodes.count()).filter(neutral).filter_map(cell);
    let plain = cells.find(|&(_, c)| markets.cell_specialty[c] == 0);
    plain.expect("a plain cell")
}

/// The units a week a plan counts on where the good is at its usual price, and what the
/// households of the place ask for at that price.
fn planned_and_wished(ctx: &mut SimContext, good: GoodId) -> (i64, i64) {
    let (node, cell) = plain_cell(ctx, good);
    let mut cash = ctx.world.get::<HouseholdCash>().clone();
    let pass = scratch(&ctx.services, &ctx.world, ctx.turn(), &mut cash);
    let mut curve = CurveMemo::default();
    curve.prepare(&pass.demand);
    let (config, nodes) = (
        &ctx.services.database.config,
        ctx.services.get::<NodeTable>(),
    );
    let markets = ctx.world.get::<MarketStore>();
    let index = ctx.world.get::<CurrencyState>().price_index[nodes.continent[node] as usize];
    let usual = index.mul_int(i64::from(markets.good_usual_price[good.0 as usize])) as i32;
    let value = pass.value_mul(node, cell, markets);
    let wish = pass.own_wish(node, good.0 as usize, usual, value, markets, &mut curve);

    let (people, level) = (
        ctx.world.get::<HouseholdState>(),
        usize::from(nodes.level[node]),
    );
    let planned = at_anchor(
        &DemandParams::from_config(config),
        config,
        level,
        (ctx.services.database.good(good), markets),
        index.raw(),
        people.necessity_weight(node, level, config).raw(),
        people.luxury_weight(node, level, config).raw(),
    );
    (planned, wish.units)
}

#[test]
fn plans_count_on_what_is_wanted_at_the_usual_price() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    // No plan knows what the rich have put by.
    let data = Arc::make_mut(&mut ctx.services.database);
    data.config.luxury_wealth_per_year = Fx::ZERO;
    let db = Arc::clone(&ctx.services.database);
    for (key, share) in [("bread", Fx::ZERO), ("fine_clothes", Fx::ONE)] {
        let good = db.try_get_good(key, QualityGrade::Mid).expect("a good");
        assert_eq!(luxury_share(&db.config, db.good(good)), share, "{key}");
        ctx.world.get_mut::<TradeState>().in_trade[good.base_index() as usize] = 1;
        let mut at = |figure| {
            set_figure(&mut ctx.world, good, figure);
            planned_and_wished(ctx, good)
        };
        let [whole, cheap] = [1000, 700].map(&mut at);
        assert_eq!((whole.0, cheap.0), (whole.1, cheap.1), "{key}");
        assert!(
            0 < whole.0 && whole.0 < cheap.0,
            "{key}: {whole:?}, {cheap:?}"
        );
    }
}

#[test]
fn a_dealer_expects_the_usual_price_where_nobody_asked() {
    let mut sim = four_eras();
    let ctx = sim.context_mut();
    ctx.world.get_mut::<crate::SimClock>().turn = 1;
    let db = Arc::clone(&ctx.services.database);
    let bread = db.try_get_good("bread", QualityGrade::Mid).expect("bread");
    let (node, cell) = plain_cell(ctx, bread);
    let mut expected = |figure, asked| {
        set_figure(&mut ctx.world, bread, figure);
        ctx.world.get_mut::<MarketStore>().weekly_demand[cell] = asked;
        wholesale_retail(ctx, node, cell)
    };
    let RetailPrice::Anchor(whole) = expected(1000, 0) else {
        panic!("nobody asked");
    };
    assert_eq!(expected(500, 0), RetailPrice::Anchor(whole / 2));
    let seen = expected(1000, 1);
    assert!(matches!(seen, RetailPrice::Observed(_)));
    assert_eq!(expected(500, 1), seen);
}
