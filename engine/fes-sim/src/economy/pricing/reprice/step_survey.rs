//! The price steps of every due market, worked out on several threads. A cell's step reads that
//! cell alone (its sales, deposits, demand, price and titled stock) and changes that cell alone,
//! so ranges of markets are stepped read-only (`Reprice::stepped`) and the results written in
//! market and cell order on the calling thread (`Reprice::apply_step`), each spoilage with them.
//! A cell with agency stock quotes its shelf with the pass's shared conversion draft, so it is
//! stepped there as before; when any currency pair is in play every cell is, and so with
//! `Reprice::step_markets` 0 (tests compare against it).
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
            for market in 0..count {
                if self.due(s, market) {
                    self.step_market(s, market, b, &mut supply);
                }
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
        for market in 0..count {
            if !self.due(s, market) {
                continue;
            }
            let level = usize::from(s.level[market]);
            let start = b.markets.market_cell_start[market] as usize;
            let end = start + b.markets.market_cell_count[market] as usize;
            for c in start..end {
                match next.next().expect("every due cell was surveyed") {
                    Some(stepped) => {
                        #[cfg(feature = "testing")]
                        {
                            let titles = b.fx.titles(b.markets, c);
                            let live = self.stepped(
                                s,
                                market,
                                c,
                                level,
                                b.markets,
                                i64::from(titles.owned),
                                titles.physical,
                            );
                            assert_eq!(
                                stepped, live,
                                "surveyed price step differs from the cell's"
                            );
                        }
                        self.apply_step(market, c, b, stepped);
                    }
                    None => self.step_cell(s, market, c, level, b, &mut supply),
                }
            }
        }
        assert!(
            next.next().is_none(),
            "a surveyed step lies outside the due markets"
        );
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
        for market in range {
            if !self.due(s, market) {
                continue;
            }
            let level = usize::from(s.level[market]);
            let start = markets.market_cell_start[market] as usize;
            let end = start + markets.market_cell_count[market] as usize;
            for (c, kept) in titles.iter().enumerate().take(end).skip(start) {
                if kept.agency {
                    out.push(None);
                    continue;
                }
                surveyed += 1;
                let available = i64::from(kept.owned);
                let stepped = self.stepped(s, market, c, level, markets, available, kept.physical);
                out.push(Some(stepped));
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
