//! C# `HouseholdNeeds` (DEC-124): per market cell, the necessities its households wish to buy this
//! week at the price that nothing at hand covers (their stores, the stock, this week's supply).
//! Arriving merchants sell into it first. A pure function of saved state, refreshed every turn.
use crate::context::SimContext;
use crate::economy::pricing::demand::{cell_base, weekly_memo, CurveMemo, DemandParams};
use crate::economy::pricing::luxury_share;
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketStore};
use crate::world::NodeTable;
use fes_core::Fx;

/// Fills `units` (one entry per market cell). `memos` holds one curve memo per worker (at least
/// one); markets are priced on up to that many threads, each into its own cells, and joined in
/// market order, so the result does not depend on the count.
pub fn refresh_needs(ctx: &SimContext, units: &mut Vec<i64>, memos: &mut [&mut CurveMemo]) {
    let sells = ctx.services.database.config.merchant_sell_to_households;
    household_wish_parallel(ctx, units, memos, sells);
    #[cfg(feature = "testing")]
    {
        let mut expected = Vec::new();
        household_wish(ctx, &mut expected, &mut CurveMemo::default(), |_, _| sells);
        assert_eq!(*units, expected, "household wish of the merchant needs");
    }
    let markets = ctx.world.get::<MarketStore>();
    let home_grown = &ctx.world.get::<HouseholdCash>().home_grown;
    for (c, wished) in units.iter_mut().enumerate() {
        let at_hand = i64::from(home_grown[c]) + i64::from(markets.owned_units(c));
        *wished = (*wished - at_hand).max(0);
    }
}

/// Markets in one piece of the parallel wish.
const WISH_CHUNK: usize = 32;

/// `household_wish` for every cell (`include` is `sells` everywhere), markets shared out among
/// the memos.
fn household_wish_parallel(
    ctx: &SimContext,
    wish: &mut Vec<i64>,
    memos: &mut [&mut CurveMemo],
    sells: bool,
) {
    let db = &ctx.services.database;
    let config = &db.config;
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let population = ctx.world.get::<HouseholdState>();
    let currency = ctx.world.get::<CurrencyState>();
    let demand = DemandParams::from_config(config);
    for memo in memos.iter_mut() {
        memo.prepare(&demand);
    }
    let market_ids: Vec<usize> = (0..markets.market_count()).collect();
    let workers = ctx
        .services
        .fork_join
        .workers_for(market_ids.len().div_ceil(WISH_CHUNK))
        .min(memos.len());
    let market_wish = |memo: &mut &mut CurveMemo, _, &n: &usize| {
        let start = markets.market_cell_start[n] as usize;
        let end = start + markets.market_cell_count[n] as usize;
        let mut cells = vec![0i64; end - start];
        if !sells {
            return cells;
        }
        let level = usize::from(nodes.level[n]);
        let index = currency.price_index[nodes.continent[n] as usize].raw();
        let necessity = population.necessity_weight(n, level, config).raw();
        let luxury = population.luxury_weight(n, level, config).raw();
        for (c, slot) in (start..end).zip(cells.iter_mut()) {
            let good = markets.cell_good[c] as usize;
            let share = luxury_share(config, &db.goods[good]).raw();
            if share >= Fx::ONE_RAW {
                continue;
            }
            let def = &db.goods[good];
            let level_weight = config.level_demand_weight[level].raw();
            let (base, anchor) = cell_base(
                def.base_demand,
                def.base_price,
                level_weight,
                Fx::ONE_RAW,
                index,
            );
            *slot = weekly_memo(
                &demand,
                memo,
                base,
                markets.price[c],
                anchor,
                share,
                necessity,
                luxury,
            )
            .met;
        }
        cells
    };
    let by_market = ctx.services.fork_join.map(
        ctx.world.probe(),
        &market_ids,
        WISH_CHUNK,
        &mut memos[..workers.max(1)],
        market_wish,
    );
    wish.clear();
    wish.resize(markets.cell_count(), 0);
    for (n, cells) in by_market.into_iter().enumerate() {
        let start = markets.market_cell_start[n] as usize;
        wish[start..start + cells.len()].copy_from_slice(&cells);
    }
}

/// Fills `wish` (one entry per market cell) with the units a cell's households wish to buy this
/// week at its price, for the cells `include(market, cell)` accepts and that are bought mostly as
/// necessities; 0 for the rest.
pub fn household_wish(
    ctx: &SimContext,
    wish: &mut Vec<i64>,
    memo: &mut CurveMemo,
    include: impl Fn(usize, usize) -> bool,
) {
    let db = &ctx.services.database;
    let config = &db.config;
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let population = ctx.world.get::<HouseholdState>();
    let currency = ctx.world.get::<CurrencyState>();
    let demand = DemandParams::from_config(config);
    memo.prepare(&demand);
    wish.clear();
    wish.resize(markets.cell_count(), 0);
    for n in 0..markets.market_count() {
        let level = usize::from(nodes.level[n]);
        let start = markets.market_cell_start[n] as usize;
        let end = start + markets.market_cell_count[n] as usize;
        let index = currency.price_index[nodes.continent[n] as usize].raw();
        let necessity = population.necessity_weight(n, level, config).raw();
        let luxury = population.luxury_weight(n, level, config).raw();
        for (c, slot) in wish.iter_mut().enumerate().take(end).skip(start) {
            if !include(n, c) {
                continue;
            }
            let good = markets.cell_good[c] as usize;
            let share = luxury_share(config, &db.goods[good]).raw();
            if share >= Fx::ONE_RAW {
                continue;
            }
            let def = &db.goods[good];
            let level_weight = config.level_demand_weight[level].raw();
            let (base, anchor) = cell_base(
                def.base_demand,
                def.base_price,
                level_weight,
                Fx::ONE_RAW,
                index,
            );
            *slot = weekly_memo(
                &demand,
                memo,
                base,
                markets.price[c],
                anchor,
                share,
                necessity,
                luxury,
            )
            .met;
        }
    }
}
