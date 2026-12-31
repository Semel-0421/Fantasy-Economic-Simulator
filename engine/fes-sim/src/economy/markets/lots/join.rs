//! One lot for what an owner delivers to a shelf in a quarter, and one more for the player's goods
//! that were bought on order. Arrival counts by quarter: inside one the deliveries of an owner sell
//! in the place of the first, between quarters the order of arrival stays (wholesaler design,
//! section 2).
use super::{InventoryBasis, LotBook, LotMark, MarketStore, StoredLot};
use crate::agents::merchants::exits::estate::estate_groups;
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::SimContext;
use crate::stats::Account;
use fes_core::io::DotNetWriter;

/// Joins the week's deliveries to those before them in the quarter. Runs once the week is over:
/// within it an open purchase, a hire or a round of bids can name a lot by its arrival.
pub(crate) fn join_deliveries(ctx: &mut SimContext) {
    let estates = estate_groups(&ctx.world);
    let of_estate = |owner| matches!(owner, Account::Group(group) if estates.contains(&group));
    let quarter_ends = (ctx.turn() + 1) % WEEKS_PER_QUARTER == 0;
    if let Some(markets) = ctx.world.try_get_mut::<MarketStore>() {
        markets.lots.join_quarter(of_estate);
        if quarter_ends {
            markets.lots.open_quarter();
        }
    }
}

impl StoredLot {
    /// A lot without an intake price pays no storage and is no collateral, marked goods fill no
    /// request, and a seal names its maker: each joins only its like.
    fn terms(&self) -> (Account, bool, Option<i32>, bool, Option<LotMark>) {
        let priced = self.intake_price > 0;
        let currency = self.basis_currency.get();
        (self.owner, priced, currency, self.on_order, self.mark.get())
    }

    /// The mean intake price of two lots by their units, to the nearest coin.
    fn mean_price(&self, later: &StoredLot) -> i32 {
        let value = |lot: &StoredLot| i64::from(lot.intake_price) * i64::from(lot.units);
        let units = i64::from(self.units) + i64::from(later.units);
        let mean = (value(self) + value(later) + units / 2) / units;
        i32::try_from(mean).expect("a mean lies between its two prices")
    }

    /// Takes in a later lot of equal terms with its whole cost, at the mean of their intake prices;
    /// false, with nothing changed, when the terms or the kinds of cost differ.
    fn take_in(&mut self, later: &StoredLot) -> bool {
        if self.terms() != later.terms() {
            return false;
        }
        let units = self.units.checked_add(later.units);
        let basis = InventoryBasis::rejoined(self.basis, later.basis);
        let Some((units, basis)) = units.zip(basis) else {
            return false;
        };
        self.intake_price = self.mean_price(later);
        (self.units, self.basis) = (units, basis);
        true
    }
}

/// Leaves one lot for each kind of cost among the lots of equal terms at `places`; the others
/// are empty.
fn join_run(entries: &mut [StoredLot], places: &[usize]) {
    let mut open: Vec<usize> = Vec::new();
    for &at in places {
        let (earlier, later) = entries.split_at_mut(at);
        let lot = &mut later[0];
        if open.iter().any(|&place| earlier[place].take_in(lot)) {
            lot.units = 0;
        } else {
            open.push(at);
        }
    }
}

impl LotBook {
    pub(in crate::economy::markets) fn write_quarter(&self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u64(self.quarter_start).unwrap();
    }

    /// Lots from here on belong to a new quarter; those before it join no more.
    fn open_quarter(&mut self) {
        self.quarter_start = self.next_sequence;
    }

    /// Each lot of the quarter joins the first one of its owner and terms. A lot that is held,
    /// or whose owner `kept_apart` names, keeps its own entry.
    pub(super) fn join_quarter(&mut self, kept_apart: impl Fn(Account) -> bool) {
        let mut cells = std::mem::take(&mut self.cells);
        for (&cell, lots) in &mut cells {
            let entries = &mut lots.entries;
            let first = entries.partition_point(|lot| lot.sequence < self.quarter_start);
            let mut places: Vec<_> = (first..entries.len()).collect();
            // Stable: the lots of equal terms stay in the order of arrival.
            places.sort_by_key(|&at| entries[at].terms());
            let alike = |a: &usize, b: &usize| entries[*a].terms() == entries[*b].terms();
            let runs = places.chunk_by(alike).filter(|run| run.len() > 1);
            let runs: Vec<&[usize]> = runs.collect();
            if runs.is_empty() {
                continue;
            }
            let custody = self.custody.get(&cell);
            let holds = self.cell_holds(cell);
            let joins = |lot: &StoredLot| {
                !kept_apart(lot.owner)
                    && !holds.names(lot.sequence)
                    && !self.receipts.contains_key(&lot.sequence)
                    && custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
            };
            for run in runs {
                let free = run.iter().copied().filter(|&at| joins(&entries[at]));
                let free: Vec<_> = free.collect();
                join_run(entries, &free);
            }
            entries.retain(|lot| lot.units > 0);
        }
        self.cells = cells;
    }
}

#[cfg(test)]
#[path = "join_tests.rs"]
mod tests;
