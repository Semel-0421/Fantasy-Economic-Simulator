//! C# `HouseholdNeeds` (DEC-124): per market cell, the necessities its households wish to buy this
//! week at the price that nothing at hand covers (their stores, the stock, this week's supply).
//! Arriving merchants sell into it first. A pure function of saved state, refreshed every turn.
use crate::context::SimContext;
use crate::economy::pricing::demand::{
    cell_base, weekly_memo, CurveMemo, DemandParams, WeeklyWish,
};
use crate::economy::pricing::fresh::FreshGroups;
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
        let part = |_, _| sells.then_some(WishPart::Necessities);
        household_wish(ctx, &mut expected, &mut CurveMemo::default(), part);
        assert_eq!(*units, expected, "household wish of the merchant needs");
    }
    let markets = ctx.world.get::<MarketStore>();
    let home_grown = &ctx.world.get::<HouseholdCash>().home_grown;
    let probe = ctx.world.probe();
    let mark = probe.timer();
    // Each cell's stock is read alone, so the cells are read on several threads and joined in
    // cell order.
    let at_hand =
        ctx.services
            .fork_join
            .flat_map_ranges(probe, 0..units.len(), AT_HAND_CHUNK, |cells| {
                cells
                    .map(|c| i64::from(home_grown[c]) + i64::from(markets.owned_units(c)))
                    .collect()
            });
    probe.stop("merchants/refresh_needs/at_hand", mark);
    #[cfg(feature = "testing")]
    for (c, &held) in at_hand.iter().enumerate() {
        assert_eq!(
            held,
            i64::from(home_grown[c]) + i64::from(markets.owned_units(c)),
            "units at hand in cell {c}"
        );
    }
    for (wished, held) in units.iter_mut().zip(at_hand) {
        *wished = (*wished - held).max(0);
    }
}

/// Cells in one piece of the parallel stock reading.
const AT_HAND_CHUNK: usize = 4096;

/// Markets in one piece of the parallel wish.
const WISH_CHUNK: usize = 32;

/// Which units of a cell's wish are asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WishPart {
    /// What is bought as a necessity: nothing of a good bought as a luxury alone.
    Necessities,
    Whole,
}

impl WishPart {
    fn of(self, wish: WeeklyWish) -> i64 {
        match self {
            Self::Necessities => wish.met,
            Self::Whole => wish.units,
        }
    }
}

/// What a household wish reads, shared by the threads that work it out.
struct WishReaders<'a> {
    ctx: &'a SimContext,
    markets: &'a MarketStore,
    nodes: &'a NodeTable,
    population: &'a HouseholdState,
    currency: &'a CurrencyState,
    demand: DemandParams,
}

impl<'a> WishReaders<'a> {
    fn new(ctx: &'a SimContext) -> Self {
        Self {
            ctx,
            markets: ctx.world.get::<MarketStore>(),
            nodes: ctx.services.get::<NodeTable>(),
            population: ctx.world.get::<HouseholdState>(),
            currency: ctx.world.get::<CurrencyState>(),
            demand: DemandParams::from_config(&ctx.services.database.config),
        }
    }

    /// The wish of market `n`'s cells, in cell order: the part `include(n, cell)` asks for, 0 for
    /// a cell it refuses.
    fn market(
        &self,
        memo: &mut CurveMemo,
        n: usize,
        include: impl Fn(usize, usize) -> Option<WishPart>,
    ) -> Vec<i64> {
        let db = &self.ctx.services.database;
        let config = &db.config;
        let markets = self.markets;
        let start = markets.market_cell_start[n] as usize;
        let end = start + markets.market_cell_count[n] as usize;
        let mut cells = vec![0i64; end - start];
        let level = usize::from(self.nodes.level[n]);
        let index = self.currency.price_index[self.nodes.continent[n] as usize].raw();
        let necessity = self.population.necessity_weight(n, level, config).raw();
        let luxury = self.population.luxury_weight(n, level, config).raw();
        for (c, slot) in (start..end).zip(cells.iter_mut()) {
            let Some(part) = include(n, c) else {
                continue;
            };
            let groups = self.ctx.world.get::<FreshGroups>();
            if let Some(wish) = groups.wish(c, &self.demand, Some(memo), markets.price[c]) {
                *slot = part.of(wish);
                continue;
            }
            let good = markets.cell_good[c] as usize;
            let share = luxury_share(config, &db.goods[good]).raw();
            if part == WishPart::Necessities && share >= Fx::ONE_RAW {
                continue;
            }
            let def = &db.goods[good];
            let level_weight = config.level_demand_weight[level].raw();
            let (base, anchor) = cell_base(
                markets.need_of(def),
                def.base_price,
                level_weight,
                Fx::ONE_RAW,
                index,
            );
            *slot = part.of(weekly_memo(
                &self.demand,
                memo,
                base,
                markets.price[c],
                anchor,
                share,
                necessity,
                luxury,
            ));
        }
        cells
    }

    /// Writes each market's cells into `wish`, one entry per market cell.
    fn join(&self, wish: &mut Vec<i64>, by_market: impl IntoIterator<Item = Vec<i64>>) {
        wish.clear();
        wish.resize(self.markets.cell_count(), 0);
        for (n, cells) in by_market.into_iter().enumerate() {
            let start = self.markets.market_cell_start[n] as usize;
            wish[start..start + cells.len()].copy_from_slice(&cells);
        }
    }
}

/// `household_wish` for every cell (`include` is `sells` everywhere), markets shared out among
/// the memos.
fn household_wish_parallel(
    ctx: &SimContext,
    wish: &mut Vec<i64>,
    memos: &mut [&mut CurveMemo],
    sells: bool,
) {
    let r = WishReaders::new(ctx);
    for memo in memos.iter_mut() {
        memo.prepare(&r.demand);
    }
    let market_ids: Vec<usize> = (0..r.markets.market_count()).collect();
    let workers = ctx
        .services
        .fork_join
        .workers_for(market_ids.len().div_ceil(WISH_CHUNK))
        .min(memos.len());
    let by_market = ctx.services.fork_join.map(
        ctx.world.probe(),
        &market_ids,
        WISH_CHUNK,
        &mut memos[..workers.max(1)],
        |memo, _, &n| {
            if sells {
                r.market(memo, n, |_, _| Some(WishPart::Necessities))
            } else {
                vec![0; r.markets.market_cell_count[n] as usize]
            }
        },
    );
    r.join(wish, by_market);
}

/// Fills `wish` (one entry per market cell) with the units a cell's households wish to buy this
/// week at its price: the part `include(market, cell)` asks for, 0 where it asks for none.
pub fn household_wish(
    ctx: &SimContext,
    wish: &mut Vec<i64>,
    memo: &mut CurveMemo,
    include: impl Fn(usize, usize) -> Option<WishPart>,
) {
    let r = WishReaders::new(ctx);
    memo.prepare(&r.demand);
    let by_market: Vec<_> = (0..r.markets.market_count())
        .map(|n| r.market(memo, n, &include))
        .collect();
    r.join(wish, by_market);
}
