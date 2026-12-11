use super::MarketStore;
use crate::stats::Account;

impl MarketStore {
    /// An outgoing facility can leave its merchandise with its group once prior commitments end.
    pub(crate) fn can_transfer_facility_title(&self, facility: i32) -> bool {
        let seller = Account::Facility(facility);
        !self.has_storage_debt(seller)
            && !self.lots.cells.iter().any(|(&cell, lots)| {
                lots.entries
                    .iter()
                    .any(|lot| lot.owner == seller && self.lots.held_units(cell, lot.sequence) > 0)
            })
    }

    /// Keep arrival order, intake value and custody when the business changes ownership.
    pub(crate) fn transfer_facility_title(&mut self, facility: i32, previous_group: i32) {
        let seller = Account::Facility(facility);
        assert!(previous_group >= 0 && self.can_transfer_facility_title(facility));
        for lots in self.lots.cells.values_mut() {
            for lot in lots.entries.iter_mut().filter(|lot| lot.owner == seller) {
                lot.owner = Account::Group(previous_group);
            }
        }
        let debts = self.remove_market_fee_account(seller);
        debug_assert!(debts.is_empty());
    }
}
