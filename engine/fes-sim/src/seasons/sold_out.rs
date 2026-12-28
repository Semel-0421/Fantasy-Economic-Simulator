//! How long a staple is missing where it is wanted: the measure of the acceptance run.
use crate::agents::columns::{read_col, write_col};
use crate::economy::MarketStore;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// The longest run of weeks sold out.
pub fn longest_sold_out(weeks: &[bool]) -> usize {
    weeks
        .split(|&out| !out)
        .map(<[bool]>::len)
        .max()
        .unwrap_or(0)
}

/// Per market cell, what was wanted this week and not had. A dealer sees in it whether its market
/// went short (`agents::trade_books`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeekDemand {
    /// Needs of the input lines short in reach, whether or not their facility could pay.
    pub bid: Vec<i64>,
    /// Units households wished to buy and found on no shelf in reach.
    pub unmet: Vec<i64>,
}

impl WeekDemand {
    pub fn new(cells: usize) -> Self {
        Self {
            bid: vec![0; cells],
            unmet: vec![0; cells],
        }
    }

    /// Replaces last week's bids by this week's needs per cell.
    pub(crate) fn set_bids(&mut self, needs: &[(i32, i64)]) {
        self.bid.fill(0);
        for &(cell, need) in needs {
            self.bid[cell as usize] += need;
        }
    }

    pub fn wanted(&self, cell: usize) -> bool {
        self.bid[cell] > 0 || self.unmet[cell] > 0
    }

    /// Whether `cells`, a market's grades of one good, hold nothing while one of them is wanted.
    pub fn sold_out(&self, markets: &MarketStore, cells: &[usize]) -> bool {
        cells.iter().all(|&c| markets.shelf_units(c) == 0) && cells.iter().any(|&c| self.wanted(c))
    }
}

impl Component for WeekDemand {
    fn key(&self) -> &'static str {
        "economy.week_demand"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.bid);
        write_col(w, &self.unmet);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.bid)?;
        read_col(r, &mut self.unmet)?;
        let mut units = self.bid.iter().chain(&self.unmet);
        units
            .all(|&units| units >= 0)
            .then_some(())
            .ok_or(IoError::InvalidLength)
    }
}
