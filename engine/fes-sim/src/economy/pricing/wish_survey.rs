//! The households' weekly wish of every cell that consumes this pass, worked out on several
//! threads before the pass changes anything. A wish reads the cell's price, its good and the
//! node's weights only; no price moves before every market has consumed and been served
//! (`Reprice::run` steps prices last), so the surveyed wish is the one the cell would work out.
use super::consumption::Scratch;
use super::demand::{CurveMemo, WeeklyWish};
use crate::economy::MarketStore;
use crate::parallel::ForkJoin;
use crate::probe::{Counter, Probe};
use std::ops::Range;

/// Markets one survey piece reads.
const MARKETS: usize = 64;

impl Scratch<'_> {
    /// Fills `wishes` for every cell of the markets whose level bit is set in `level_mask`.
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
        let ranges: Vec<Range<usize>> = (0..count)
            .step_by(MARKETS)
            .map(|start| start..(start + MARKETS).min(count))
            .collect();
        let workers = fork.workers_for(ranges.len());
        curves.resize_with(workers.max(curves.len()), CurveMemo::default);
        for curve in curves.iter_mut() {
            curve.prepare(&self.demand);
        }
        let mark = probe.timer();
        let this = &*self;
        let parts = fork.map(
            probe,
            &ranges,
            1,
            &mut curves[..workers],
            |curve, _, range| {
                let wishes = this.survey_markets(markets, curve, range.clone(), level_mask);
                probe.count(Counter::PricingWishSurveyed, wishes.len() as u64);
                wishes
            },
        );
        probe.stop("pricing/wish_survey_wall", mark);
        let mut wishes = vec![None; markets.cell_count()];
        for (cell, wish) in parts.into_iter().flatten() {
            wishes[cell] = Some(wish);
        }
        self.wishes = wishes;
    }

    fn survey_markets(
        &self,
        markets: &MarketStore,
        curve: &mut CurveMemo,
        range: Range<usize>,
        level_mask: i32,
    ) -> Vec<(usize, WeeklyWish)> {
        let mut out = Vec::new();
        for market in range {
            if level_mask & (1 << i32::from(self.level[market])) == 0 {
                continue;
            }
            let start = markets.market_cell_start[market] as usize;
            let end = start + markets.market_cell_count[market] as usize;
            for c in start..end {
                let value_mul = self.value_mul(market, c, markets);
                let good = markets.cell_good[c] as usize;
                let wish = self.wish(market, good, markets.price[c], value_mul, markets, curve);
                out.push((c, wish));
            }
        }
        out
    }
}
