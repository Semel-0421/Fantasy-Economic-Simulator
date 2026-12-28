//! The first week in which households may want a good (era change U1, U2).
use super::*;
use crate::agents::eras::open_doors;
use crate::testing::eras::{finish, four_eras};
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
