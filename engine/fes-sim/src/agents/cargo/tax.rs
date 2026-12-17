//! Company-tax access to lot bases and title transfer at final company closure.
use super::CargoTable;
use crate::economy::markets::InventoryBasis;
use crate::stats::Account;
use crate::world::{EditLog, SettlementEdits};

/// A lot by its holder and good row and its position there.
type LotPlace = ((i32, i32), usize);
pub(super) type BasisLog = EditLog<LotPlace, InventoryBasis>;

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
    pub(crate) fn company_stock_encumbered(&self, company: i32, destinations: &[i32]) -> bool {
        let seller = Account::Group(company);
        self.basis.0.iter().any(|(&(holder, _), lots)| {
            let travelling = matches!(
                implicit_owner(holder),
                Some(Account::Merchant(row))
                    if destinations.get(row as usize).is_some_and(|&at| at >= 0)
            );
            lots.iter().any(|lot| {
                lot.title() == Some(seller) && (travelling || lot.contract_id().is_some())
            })
        })
    }

    /// Keep stock at its current holder, with the same lot order and acquisition basis.
    pub(crate) fn transfer_company_stock(
        &mut self,
        company: i32,
        row: i32,
        implicit_currency: Option<i32>,
    ) {
        let seller = Account::Group(company);
        let recipient = Account::Merchant(row);
        let stock = self
            .basis
            .0
            .values_mut()
            .flatten()
            .filter(|lot| lot.title() == Some(seller));
        for lot in stock {
            assert!(lot.contract_id().is_none());
            lot.title = Some((recipient, None));
            if lot.basis.is_some() {
                lot.basis_currency = lot.basis_currency.or(implicit_currency);
            }
        }
    }

    /// Whether a lot of a legal owner `owns` accepts has a recorded basis.
    pub(crate) fn holds_basis(&self, owns: impl Fn(Account) -> bool) -> bool {
        self.basis.0.iter().any(|(&(holder, _), lots)| {
            lots.iter()
                .any(|lot| lot.basis.is_some() && legal_owner(holder, lot).is_some_and(&owns))
        })
    }

    /// Visit every recorded lot basis with its legal owner and basis currency.
    pub(crate) fn for_each_basis(
        &mut self,
        mut visit: impl FnMut(Account, Option<i32>, &mut InventoryBasis),
    ) {
        let log = &mut self.basis_log;
        for (&key, lots) in &mut self.basis.0 {
            for (position, lot) in lots.iter_mut().enumerate() {
                let owner = legal_owner(key.0, lot);
                if let (Some(owner), Some(basis)) = (owner, &mut lot.basis) {
                    let currency = lot.basis_currency;
                    log.edit((key, position), basis, |basis| {
                        visit(owner, currency, basis)
                    });
                }
            }
        }
    }
}

fn legal_owner(holder: i32, lot: &super::CargoLot) -> Option<Account> {
    let titled = lot.title.map(|(owner, _)| owner);
    titled.or_else(|| implicit_owner(holder))
}

impl SettlementEdits for CargoTable {
    type Place = LotPlace;
    type Value = InventoryBasis;

    fn edit_log(&self) -> &BasisLog {
        &self.basis_log
    }

    fn edit_log_mut(&mut self) -> &mut BasisLog {
        &mut self.basis_log
    }

    fn edited_mut(&mut self, (row, position): LotPlace) -> &mut InventoryBasis {
        let lot = &mut self.basis.0.get_mut(&row).expect("a row with lots")[position];
        lot.basis.as_mut().expect("a lot with a basis")
    }
}
