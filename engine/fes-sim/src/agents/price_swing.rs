//! How far prices move from week to week, by nation and base good (regional guilds design 8.7, MH1).
use super::discontent::Discontent;
use super::policy::PolicyState;
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::world::{NodeTable, WorldState};
use fes_core::{Fx, QualityGrade};

/// The swing before a market has moved, in permille.
const START_PERMILLE: i64 = 10;
/// A swing goes one part of these a week to what the week shows: a quarter's memory.
const MEMORY_WEEKS: i64 = 13;

pub(crate) fn at_start(world: &WorldState) -> Vec<i64> {
    let nations = world.get::<PurseState>().nation_count;
    let goods = world.get::<PolicyState>().base_good_count;
    vec![Fx::from_permille(START_PERMILLE).raw(); nations * goods]
}

/// The mean change of prices in a week, as a part of the price before.
#[derive(Clone, Copy, Debug, Default)]
pub struct MeanSwing {
    sum: i128,
    markets: i128,
}

impl MeanSwing {
    /// A market whose last step, over `weeks`, went from `before` to `now`; without a last price it
    /// counts for nothing.
    pub fn add(&mut self, before: i32, now: i32, weeks: i32) {
        if before <= 0 {
            return;
        }
        let change = i64::from(now.abs_diff(before)) << Fx::FRACTION_BITS;
        self.sum += i128::from(change / (i64::from(before) * i64::from(weeks.max(1))));
        self.markets += 1;
    }

    pub fn mean(self) -> Option<Fx> {
        (self.markets > 0).then(|| Fx::from_raw((self.sum / self.markets) as i64))
    }
}

/// How likely the price of a load falls on a trip of `weeks`, in whole thousandths.
pub fn fall_chance(swing: Fx, weeks: i32, factor: i64, most_permille: i64) -> Fx {
    let permille = Fx::mul_int_clamped(1000 * i64::from(weeks) * factor, swing.raw());
    Fx::from_permille(permille.clamp(0, most_permille))
}

/// What the markets of each nation show this week, by nation and base good.
fn week_swings(ctx: &SimContext, count: usize) -> Vec<MeanSwing> {
    let (world, nodes) = (&ctx.world, ctx.services.get::<NodeTable>());
    let (markets, purses) = (world.get::<MarketStore>(), world.get::<PurseState>());
    let goods = world.get::<PolicyState>().base_good_count;
    let mut swings = vec![MeanSwing::default(); count];
    for market in 0..markets.market_count() {
        let nation = purses.node_float[market] as usize;
        if nation >= purses.nation_count {
            continue;
        }
        let weeks = ctx.schedule.cadence(nodes.level_of(market as i32)).period;
        let first = markets.market_cell_start[market] as usize;
        for cell in first..first + markets.market_cell_count[market] as usize {
            let good = markets.cell_good[cell] as usize / QualityGrade::COUNT;
            let swing = &mut swings[nation * goods + good];
            swing.add(markets.prev_price[cell], markets.price[cell], weeks);
        }
    }
    swings
}

/// A good that no market of the nation trades keeps its swing.
pub fn close_week(ctx: &mut SimContext) {
    let Some(books) = ctx.world.try_get::<Discontent>() else {
        return;
    };
    let week = week_swings(ctx, books.swing.len());
    let books = ctx.world.get_mut::<Discontent>();
    for (swing, week) in books.swing.iter_mut().zip(week) {
        if let Some(mean) = week.mean() {
            *swing += (mean.raw() - *swing) / MEMORY_WEEKS;
        }
    }
}
