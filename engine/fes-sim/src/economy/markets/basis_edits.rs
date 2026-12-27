//! Company-tax access to shelf lot bases. A closing settlement writes nothing else of the store,
//! so its undo is the bases it replaced.
use super::{InventoryBasis, MarketStore};
use crate::stats::Account;
use crate::world::{EditLog, SettlementEdits};

pub(super) type BasisLog = EditLog<(usize, usize), InventoryBasis>;

impl MarketStore {
    /// Visit every shelf lot's basis with its owner and basis currency.
    pub(crate) fn for_each_basis(
        &mut self,
        mut visit: impl FnMut(Account, Option<i32>, &mut InventoryBasis),
    ) {
        let log = &mut self.basis_log;
        self.lots.for_each_basis(|place, owner, currency, basis| {
            log.edit(place, basis, |basis| visit(owner, currency, basis));
        });
    }

    /// The lots of `owner` go over to another group with it, at their book cost.
    pub(crate) fn hand_over(&mut self, owner: Account) {
        let hand_over = |holder, _: Option<i32>, basis: &mut InventoryBasis| {
            if holder == owner {
                *basis = basis.handed_over();
            }
        };
        match self.lots.kept_cells(owner).cloned() {
            Some(cells) => self.for_each_basis_in(&cells, hand_over),
            None => self.for_each_basis(hand_over),
        }
    }

    /// `for_each_basis` on the lots of `cells` only, in the same order.
    pub(crate) fn for_each_basis_in(
        &mut self,
        cells: &std::collections::BTreeSet<usize>,
        mut visit: impl FnMut(Account, Option<i32>, &mut InventoryBasis),
    ) {
        let log = &mut self.basis_log;
        self.lots
            .for_each_basis_in(cells, |place, owner, currency, basis| {
                log.edit(place, basis, |basis| visit(owner, currency, basis));
            });
    }
}

impl SettlementEdits for MarketStore {
    type Place = (usize, usize);
    type Value = InventoryBasis;

    fn edit_log(&self) -> &BasisLog {
        &self.basis_log
    }

    fn edit_log_mut(&mut self) -> &mut BasisLog {
        &mut self.basis_log
    }

    fn edited_mut(&mut self, place: (usize, usize)) -> &mut InventoryBasis {
        self.lots.basis_mut(place)
    }
}
