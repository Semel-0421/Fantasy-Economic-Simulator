//! H1: the weekly mean and variance of every market cell's log price change.
use super::moments::{ln, product, step, valid_moments};
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::world::NodeTable;
use fes_core::{Fx, WorldLevel};

/// Weeks of observation before a figure is given (spec section 13).
const MIN_WEEKS: u8 = WEEKS_PER_QUARTER as u8;
const MAX_WEEKS: u8 = WEEKS_PER_YEAR as u8;

/// Q32 per market cell, by cell index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceMoments {
    pub mean: Vec<i64>,
    pub var: Vec<i64>,
    /// Weeks observed, at most 52.
    pub weeks: Vec<u8>,
}

impl PriceMoments {
    /// Reads the cells of the levels that repriced this week, each over its level's period.
    pub(crate) fn observe_week(
        &mut self,
        nodes: &NodeTable,
        markets: &MarketStore,
        due: [bool; WorldLevel::COUNT],
        periods: [u32; WorldLevel::COUNT],
        lambda_week: Fx,
    ) {
        let cells = markets.cell_count();
        self.mean.resize(cells, 0);
        self.var.resize(cells, 0);
        self.weeks.resize(cells, 0);
        let kept = periods.map(|period| lambda_week.powi(period as i32));
        for market in 0..markets.market_count() {
            let level = nodes.level[market] as usize;
            if !due[level] {
                continue;
            }
            let first = markets.market_cell_start[market] as usize;
            for cell in first..first + markets.market_cell_count[market] as usize {
                let prices = (markets.prev_price[cell], markets.price[cell]);
                self.observe(cell, prices, i64::from(periods[level]), kept[level]);
            }
        }
    }

    /// A cell without a price is left as it is. The change of one week is the period's change over
    /// its weeks, cut toward zero to a Q32 step, the first observation's too.
    fn observe(&mut self, cell: usize, (before, now): (i32, i32), period: i64, kept: Fx) {
        if before <= 0 || now <= 0 {
            return;
        }
        let change = if before == now {
            0
        } else {
            ln(Fx::from_int(now.into())) - ln(Fx::from_int(before.into()))
        };
        let (mean, var) = (&mut self.mean[cell], &mut self.var[cell]);
        if self.weeks[cell] == 0 {
            (*mean, *var) = (change / period, 0);
        } else {
            *mean = step(*mean, change / period, kept);
            let off = change - period * *mean;
            *var = step(*var, product(off, off) / period, kept);
        }
        let weeks = i64::from(self.weeks[cell]) + period;
        self.weeks[cell] = weeks.min(i64::from(MAX_WEEKS)) as u8;
    }

    /// The weekly mean and variance in Q32, once a quarter has been observed.
    pub fn of(&self, cell: usize) -> Option<(i64, i64)> {
        (*self.weeks.get(cell)? >= MIN_WEEKS).then(|| (self.mean[cell], self.var[cell]))
    }

    pub(crate) fn valid_for(&self, cells: usize) -> bool {
        let count = self.mean.len();
        (count == 0 || count == cells)
            && self.var.len() == count
            && self.weeks.len() == count
            && valid_moments(&self.mean, &[], &[])
            // A changed cadence can carry it past the square of a logarithm; `step` holds any.
            && self.var.iter().all(|&var| var >= 0)
            && (0..count).all(|cell| match self.weeks[cell] {
                0 => (self.mean[cell], self.var[cell]) == (0, 0),
                weeks => weeks <= MAX_WEEKS,
            })
    }
}
