//! What the markets know of the eras: the goods in trade and what they usually cost.
use super::MarketStore;
use crate::agents::eras::TradeState;
use crate::economy::usual_prices::usual_price;
use fes_core::GoodId;
use fes_data::defs::{GoodDef, RecipeLine};

impl MarketStore {
    /// Takes over which goods are in trade and what they usually cost; what does not change keeps
    /// its demand.
    pub(crate) fn apply_eras(&mut self, trade: &TradeState) {
        for good in 0..self.good_in_trade.len() {
            let base = GoodId(good as i32).base_index() as usize;
            self.good_usual_price[good] =
                usual_price(self.good_base_price[good], trade.figure[base]);
            let open = trade.in_trade[base];
            if self.good_in_trade[good] != open {
                self.good_in_trade[good] = open;
                self.good_base_demand[good] = self.good_full_demand[good] * i32::from(open);
            }
        }
    }

    /// What the goods of `lines` usually cost.
    pub(crate) fn usual_worth(&self, lines: &[RecipeLine]) -> i64 {
        let worth = |line: &RecipeLine| {
            i64::from(line.quantity) * i64::from(self.good_usual_price[line.good.0 as usize])
        };
        lines.iter().map(worth).sum()
    }

    /// Whether the cell's good is not in trade: nobody asks for it and its price stands still.
    pub(crate) fn rests(&self, cell: usize) -> bool {
        self.good_in_trade[self.cell_good[cell] as usize] == 0
    }

    /// The end of a resting cell's week: what workshops looked for there in vain does not pile up
    /// until its good comes into trade.
    pub(crate) fn end_rest(&mut self, cell: usize) {
        self.input_bid[cell] = 0;
    }

    /// Forgets what was laid down and sold in the cells that rest, so that the first week of trade
    /// counts its own alone. For after the week's look at the doors, which reads the marks.
    pub(crate) fn clear_rest_marks(&mut self) {
        for cell in 0..self.cell_count() {
            if self.rests(cell) {
                self.deposited_owned[cell] = 0;
                self.sold_owned[cell] = 0;
            }
        }
    }

    /// Whether the cell holds units or was given some since its last clearing: for a cell that
    /// rests, since the last look at the doors.
    pub(crate) fn was_supplied(&self, cell: usize) -> bool {
        self.stock[cell] > 0 || self.shelf_units(cell) > 0 || self.deposited_owned[cell] > 0
    }

    /// What is asked of the good now, by the need the data give it. Goods made to order have one
    /// too, though no market sees it (`good_base_demand`).
    pub(crate) fn need_of(&self, good: &GoodDef) -> i32 {
        good.base_demand * i32::from(self.good_in_trade[good.id.0 as usize])
    }
}
