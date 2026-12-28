//! The price steps of every due market, worked out on several threads. A cell's step reads that
//! cell alone (its sales, deposits, demand, price and titled stock) and changes that cell alone,
//! so ranges of markets are stepped read-only (`Reprice::stepped`) and the results written in
//! market and cell order on the calling thread (`Reprice::apply_step`).
//! A cell with agency stock quotes its shelf with the pass's shared conversion draft, so it is
//! stepped there as before; when any currency pair is in play every cell is, and so with
//! `Reprice::step_markets` 0 (tests compare against it). A cell whose good is not in trade takes
//! no step (era change L4).
use super::{Books, Reprice, Scratch, Stepped, SupplyDraft};
use crate::economy::markets::CellTitles;
use crate::economy::MarketStore;
use crate::probe::{Counter, Probe};
use std::ops::Range;

/// Markets one survey piece steps (`Reprice::step_markets` in release).
pub(crate) const STEP_MARKETS: usize = 64;

impl Reprice {
    /// Steps every cell of every due market, in market and cell order.
    pub(super) fn step_markets(&self, s: &Scratch<'_>, b: &mut Books) {
        let count = b.markets.market_count();
        let mut supply = SupplyDraft::default();
        if b.fx.has_foreign() || self.step_markets == 0 {
            b.fx.world.probe().count(Counter::PricingStepSerial, 1);
            for market in (0..count).filter(|&market| self.due(s, market)) {
                self.step_market(s, market, b, &mut supply);
            }
            return;
        }
        let surveyed = {
            let markets = &*b.markets;
            let titles = b.fx.all_titles();
            let probe = b.fx.world.probe();
            let mark = probe.timer();
            let parts = self
                .fork
                .map_ranges(probe, 0..count, self.step_markets, |range| {
                    self.survey_steps(s, markets, titles, probe, range)
                });
            probe.stop("pricing/step_market/survey_wall", mark);
            parts
        };
        let mut next = surveyed.into_iter().flatten();
        for market in (0..count).filter(|&market| self.due(s, market)) {
            let level = usize::from(s.level[market]);
            let start = b.markets.market_cell_start[market] as usize;
            let end = start + b.markets.market_cell_count[market] as usize;
            for c in start..end {
                self.finish_cell(s, (market, c, level), b, &mut supply, &mut next);
            }
        }
        assert!(
            next.next().is_none(),
            "a surveyed step lies outside the due markets"
        );
    }

    /// Applies the next surveyed step, or steps the cell here when it was left for the calling
    /// thread. A cell that rests was not surveyed.
    fn finish_cell(
        &self,
        s: &Scratch<'_>,
        (market, c, level): (usize, usize, usize),
        b: &mut Books,
        supply: &mut SupplyDraft,
        surveyed: &mut impl Iterator<Item = Option<Stepped>>,
    ) {
        if b.markets.rests(c) {
            return b.markets.end_rest(c);
        }
        let stepped = surveyed.next().expect("every due cell was surveyed");
        let Some(stepped) = stepped else {
            return self.step_cell(s, market, c, level, b, supply);
        };
        #[cfg(feature = "testing")]
        {
            let titles = b.fx.titles(b.markets, c);
            let live = self.stepped(s, market, c, level, b.markets, i64::from(titles.open));
            assert_eq!(stepped, live, "surveyed price step differs from the cell's");
        }
        self.apply_step(c, b, stepped);
    }

    fn survey_cell(
        &self,
        s: &Scratch<'_>,
        markets: &MarketStore,
        (market, c, level): (usize, usize, usize),
        kept: &CellTitles,
    ) -> Option<Stepped> {
        if kept.agency {
            return None;
        }
        let available = i64::from(kept.open);
        Some(self.stepped(s, market, c, level, markets, available))
    }

    /// The steps of the due markets in `range`, in cell order; `None` for a cell with agency
    /// stock, stepped on the calling thread.
    fn survey_steps(
        &self,
        s: &Scratch<'_>,
        markets: &MarketStore,
        titles: &[CellTitles],
        probe: &Probe,
        range: Range<usize>,
    ) -> Vec<Option<Stepped>> {
        let mut out = Vec::new();
        let mut surveyed = 0u64;
        for market in range.filter(|&market| self.due(s, market)) {
            let level = usize::from(s.level[market]);
            let start = markets.market_cell_start[market] as usize;
            let end = start + markets.market_cell_count[market] as usize;
            let cells = titles.iter().enumerate().take(end).skip(start);
            for (c, kept) in cells.filter(|&(c, _)| !markets.rests(c)) {
                surveyed += u64::from(!kept.agency);
                out.push(self.survey_cell(s, markets, (market, c, level), kept));
            }
        }
        probe.count(Counter::PricingStepCells, surveyed);
        probe.count(Counter::PricingStepSurveyed, surveyed);
        out
    }
}

#[cfg(test)]
#[path = "step_survey_tests.rs"]
mod tests;
