use super::{LotFill, MarketStore};
use crate::stats::Account;

impl MarketStore {
    /// An outgoing facility can leave its merchandise with its group once prior commitments end.
    pub(crate) fn can_transfer_facility_title(&self, facility: i32) -> bool {
        self.can_transfer_lot_title(Account::Facility(facility), false)
    }

    /// Company stock remains bound to any reservation, pledge, storage debt or agency.
    pub(crate) fn can_transfer_company_stock(&self, company: i32) -> bool {
        self.can_transfer_lot_title(Account::Group(company), true)
    }

    fn can_transfer_lot_title(&self, seller: Account, check_agency: bool) -> bool {
        !self.has_storage_debt(seller)
            && !self.titled_lots().any(|(cell, lot)| {
                lot.owner == seller
                    && (self.is_committed(cell, &lot) || check_agency && lot.agency.is_some())
            })
    }

    /// A reservation or a pledge still names units of the lot.
    pub(crate) fn is_committed(&self, cell: usize, lot: &LotFill) -> bool {
        self.lots.held_units(cell, lot.sequence) > 0
    }

    /// Keep arrival order, intake value and custody when the business changes ownership.
    pub(crate) fn transfer_facility_title(&mut self, facility: i32, previous_group: i32) {
        let seller = Account::Facility(facility);
        assert!(previous_group >= 0 && self.can_transfer_facility_title(facility));
        self.transfer_lot_title(seller, Account::Group(previous_group), None);
    }

    /// Leave each lot in shelf order and preserve its acquisition currency across account changes.
    pub(crate) fn transfer_company_stock(
        &mut self,
        company: i32,
        row: i32,
        implicit_currency: Option<i32>,
    ) {
        assert!(row >= 0 && self.can_transfer_company_stock(company));
        self.transfer_lot_title(
            Account::Group(company),
            Account::Merchant(row),
            implicit_currency,
        );
    }

    fn transfer_lot_title(
        &mut self,
        seller: Account,
        recipient: Account,
        implicit_currency: Option<i32>,
    ) {
        let stock = self
            .lots
            .cells
            .values_mut()
            .flat_map(|lots| &mut lots.entries)
            .filter(|lot| lot.owner == seller);
        for lot in stock {
            lot.owner = recipient;
            if lot.basis.is_some() {
                lot.basis_currency = lot.basis_currency.or(implicit_currency);
            }
        }
        let debts = self.remove_market_fee_account(seller);
        debug_assert!(debts.is_empty());
    }
}
