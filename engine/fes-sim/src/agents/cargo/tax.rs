//! Company-tax access to recorded lot bases (Plan 3 step 6, V48).
use super::CargoTable;
use crate::economy::markets::InventoryBasis;
use crate::stats::Account;

const HOLDER_ID_MASK: i32 = (1 << 28) - 1;

/// The owner of a holder's untitled goods: a warehouse's facility or a merchant row.
fn implicit_owner(holder: i32) -> Option<Account> {
    match holder >> 28 {
        1 => Some(Account::Facility(holder & HOLDER_ID_MASK)),
        2 => Some(Account::Merchant(holder & HOLDER_ID_MASK)),
        _ => None,
    }
}

impl CargoTable {
    /// Visit every recorded lot basis with its legal owner and basis currency.
    pub(crate) fn for_each_basis(
        &mut self,
        mut visit: impl FnMut(Account, Option<i32>, &mut InventoryBasis),
    ) {
        let lots = self
            .basis
            .0
            .iter_mut()
            .flat_map(|(&(holder, _), lots)| lots.iter_mut().map(move |lot| (holder, lot)));
        for (holder, lot) in lots {
            let owner = lot
                .title
                .map(|(owner, _)| owner)
                .or_else(|| implicit_owner(holder));
            if let (Some(owner), Some(basis)) = (owner, &mut lot.basis) {
                visit(owner, lot.basis_currency, basis);
            }
        }
    }
}
