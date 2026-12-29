//! The holder's units that may fill a request: its own, bought where the good was not on order.
use super::{uncommitted_owned, CargoLot, CargoTable};

fn fills(holder: i32, lot: &CargoLot) -> bool {
    !lot.on_order && uncommitted_owned(holder, *lot)
}

impl CargoTable {
    /// The holder's own units that fill no request.
    pub fn on_order_quantity(&self, holder: i32, good: i32) -> i32 {
        let lots = self.basis.0.get(&(holder, good)).into_iter().flatten();
        let marked = lots.filter(|lot| lot.on_order && uncommitted_owned(holder, **lot));
        marked.map(|lot| lot.units).sum()
    }

    pub fn filling_quantity(&self, holder: i32, good: i32) -> i32 {
        self.owned_quantity(holder, good) - self.on_order_quantity(holder, good)
    }

    /// `take_with_basis` of units that may fill a request.
    pub(crate) fn take_filling(&mut self, holder: i32, good: i32, units: i32) -> Vec<CargoLot> {
        assert!((0..=self.filling_quantity(holder, good)).contains(&units));
        let lots = self
            .basis
            .take_where((holder, good), units, |lot| fills(holder, lot));
        self.drop_taken(holder, good, &lots);
        lots
    }
}
