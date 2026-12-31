//! The households' weekly wish of every cell that consumes this pass, worked out on several
//! threads before the pass changes anything. A wish reads the cell's price, its good and the
//! node's weights only; no price moves before every market has consumed and been served
//! (`Reprice::run` steps prices last), so the surveyed wish is the one the cell would work out.
//! The same survey finds each cell's good in the markets above it (`Scratch::reach_cells`): the
//! market layout never changes in a pass.
use super::consumption::Scratch;
use super::demand::{CurveMemo, WeeklyWish};
use crate::economy::MarketStore;
use crate::parallel::ForkJoin;
use crate::probe::{Counter, Probe};
use std::ops::Range;

/// Markets one survey piece reads.
const MARKETS: usize = 64;

/// One survey piece: per surveyed cell its wish and how many reach cells it has, and the reach
/// cells of all of them in cell order.
#[derive(Default)]
struct Part {
    cells: Vec<(usize, WeeklyWish, u32)>,
    reach: Vec<(u32, u32)>,
}

impl Scratch<'_> {
    /// Fills `wishes` for every cell in trade of the markets whose level bit is set in
    /// `level_mask`.
    /// `curves` holds one curve memo per worker, kept across turns; a memo only remembers what
    /// the curve gives, so which worker reads a cell does not matter.
    pub(super) fn survey_wishes(
        &mut self,
        fork: ForkJoin,
        probe: &Probe,
        markets: &MarketStore,
        curves: &mut Vec<CurveMemo>,
        level_mask: i32,
    ) {
        let count = markets.market_count();
        let workers = fork.workers_for(count.div_ceil(MARKETS));
        curves.resize_with(workers.max(curves.len()), CurveMemo::default);
        for curve in curves.iter_mut() {
            curve.prepare(&self.demand);
        }
        let mark = probe.timer();
        let this = &*self;
        let parts = fork.map_ranges_with(
            probe,
            0..count,
            MARKETS,
            &mut curves[..workers],
            |curve, range| {
                let part = this.survey_markets(markets, curve, range, level_mask);
                probe.count(Counter::PricingWishSurveyed, part.cells.len() as u64);
                probe.count(Counter::PricingReachCellsKept, part.reach.len() as u64);
                part
            },
        );
        probe.stop("pricing/wish_survey_wall", mark);
        // The tables may hold a former pass's memory (`PricingSystem`): refilled, never read.
        let cells = markets.cell_count();
        self.wishes.clear();
        self.wishes.resize(cells, None);
        self.reach_span.clear();
        self.reach_span.resize(cells, None);
        self.reach_cells.clear();
        self.reach_cells
            .reserve(parts.iter().map(|p| p.reach.len()).sum());
        for part in parts {
            let mut from = self.reach_cells.len() as u32;
            for (cell, wish, len) in part.cells {
                self.wishes[cell] = Some(wish);
                self.reach_span[cell] = Some((from, len));
                from += len;
            }
            self.reach_cells.extend(part.reach);
        }
    }

    fn survey_markets(
        &self,
        markets: &MarketStore,
        curve: &mut CurveMemo,
        range: Range<usize>,
        level_mask: i32,
    ) -> Part {
        let mut out = Part::default();
        let mut at = Vec::new();
        for market in range {
            if level_mask & (1 << i32::from(self.level[market])) == 0 {
                continue;
            }
            let start = markets.market_cell_start[market] as usize;
            let end = start + markets.market_cell_count[market] as usize;
            let ancestors = self.ancestors(market);
            at.clear();
            at.extend(
                ancestors
                    .iter()
                    .map(|&a| markets.market_cell_start[a as usize] as usize),
            );
            for c in (start..end).filter(|&c| !markets.rests(c)) {
                let value_mul = self.value_mul(market, c, markets);
                let good = markets.cell_good[c] as usize;
                let wish = self.wish(market, c, markets.price[c], value_mul, markets, curve);
                let before = out.reach.len();
                push_reach(&mut out.reach, markets, ancestors, &mut at, good as i32);
                out.cells.push((c, wish, (out.reach.len() - before) as u32));
            }
        }
        out
    }
}

/// Appends the cell of `good` in each ancestor market that has one.
fn push_reach(
    reach: &mut Vec<(u32, u32)>,
    markets: &MarketStore,
    ancestors: &[i32],
    at: &mut [usize],
    good: i32,
) {
    for (&a, at) in ancestors.iter().zip(at.iter_mut()) {
        if let Some(cell) = next_cell(markets, a as usize, at, good) {
            reach.push((a as u32, cell as u32));
        }
    }
}

/// `MarketStore::try_find_cell(market, good)` for goods asked in ascending order: `at` walks
/// the market's sorted cells forward from where the last search left it.
fn next_cell(markets: &MarketStore, market: usize, at: &mut usize, good: i32) -> Option<usize> {
    let end =
        markets.market_cell_start[market] as usize + markets.market_cell_count[market] as usize;
    while *at < end && markets.cell_good[*at] < good {
        *at += 1;
    }
    (*at < end && markets.cell_good[*at] == good).then_some(*at)
}
