//! The claim a secured bill has on the sale of its pledged goods: whoever buys them, the seller's
//! proceeds pay the bill first and the rest stays with the seller.
use super::secured::{close_bill, move_capital, principal_due, SecuredBill};
use super::BillRoom;
use crate::agents::merchants::exits::estate::{estate_groups, note_receipt, Receipt};
use crate::economy::markets::{LotBook, LotFill};
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::{pay_from_proceeds, Account, Journal, Record, TransferKind};
use crate::world::WorldState;
use std::collections::BTreeSet;

/// What a sale paid on one bill.
#[derive(Clone, Copy, Debug)]
struct Payment {
    bill: u64,
    borrower: Account,
    principal: i64,
    paid: i64,
}

/// A sold lot whose seller has just been credited with `net` of its price `value`.
#[derive(Clone, Copy, Debug)]
pub struct PaidLot {
    pub cell: usize,
    pub sequence: u64,
    pub units: i32,
    pub value: i64,
    pub net: i64,
}

impl PaidLot {
    /// `fill`, sold for `value` without charges.
    pub(crate) fn whole(cell: usize, fill: &LotFill, value: i64) -> Self {
        Self {
            cell,
            sequence: fill.sequence,
            units: fill.units,
            value,
            net: value,
        }
    }
}

/// The open bills, lent to a job that pays sellers, with what those sales paid on them.
#[derive(Debug, Default)]
pub struct Liens {
    bills: Vec<SecuredBill>,
    payments: Vec<Payment>,
    /// The estates of bankrupt merchants, and what the job's sales brought them.
    estates: BTreeSet<i32>,
    receipts: Vec<(i32, Receipt)>,
}

impl Liens {
    pub fn take(world: &mut WorldState) -> Self {
        world.probe().count(Counter::LiensTaken, 1);
        let bills = world
            .try_get_mut::<BillRoom>()
            .map_or_else(Vec::new, |room| std::mem::take(&mut room.secured));
        Self {
            bills,
            estates: estate_groups(world),
            ..Self::default()
        }
    }

    /// Gives the bills back, books what was paid on them and closes those paid in full.
    pub fn restore(self, world: &mut WorldState) {
        for (estate, receipt) in self.receipts {
            note_receipt(world, Account::Group(estate), receipt);
        }
        let Some(room) = world.try_get_mut::<BillRoom>() else {
            return;
        };
        room.secured = self.bills;
        room.paid_by_sales += self.payments.iter().map(|p| p.paid).sum::<i64>();
        for payment in &self.payments {
            move_capital(world, payment.borrower, -payment.principal);
        }
        for payment in self.payments {
            let bills = &world.get::<BillRoom>().secured;
            let paid_off = |bill: &SecuredBill| bill.id == payment.bill && bill.balance == 0;
            if let Some(row) = bills.iter().position(paid_off) {
                close_bill(world, row);
            }
        }
    }

    /// Keeps what an estate received for a lot, which its creditors are paid from.
    pub(crate) fn note(&mut self, seller: Account, lot: PaidLot) {
        if let Account::Group(group) = seller {
            if self.estates.contains(&group) {
                self.receipts.push((group, lot.into()));
            }
        }
    }

    /// Pays up to `cover` on a bill: the legs to its lender. Never more than its balance.
    pub(super) fn pay(&mut self, id: u64, cover: i64) -> [(Account, i64, TransferKind); 2] {
        let bill = self.bills.iter_mut().find(|bill| bill.id == id);
        let bill = bill.expect("a pledge has its bill");
        let paid = cover.min(bill.balance);
        let principal = principal_due(*bill, paid);
        bill.balance -= paid;
        if paid > 0 {
            self.payments.push(Payment {
                bill: id,
                borrower: bill.borrower,
                principal,
                paid,
            });
        }
        [
            (bill.lender, principal, TransferKind::Repay),
            (bill.lender, paid - principal, TransferKind::Interest),
        ]
    }

    /// The legs a paid lot owes the bills behind its pledged units. Each bill claims the price of
    /// its own units; charges fall on the free units of the lot first.
    fn legs(&mut self, lots: &mut LotBook, lot: PaidLot) -> Vec<(Account, i64, TransferKind)> {
        let mut left = lot.net;
        let mut legs = Vec::new();
        for (id, units) in lots.claim_liens(lot.cell, lot.sequence, lot.units) {
            let price = i128::from(lot.value) * i128::from(units) / i128::from(lot.units);
            let paid = self.pay(id, left.min(price as i64));
            left -= paid.iter().map(|leg| leg.1).sum::<i64>();
            legs.extend(paid.into_iter().filter(|leg| leg.1 > 0));
        }
        legs
    }

    /// `settle_liens` for a job that holds the seller's and the groups' cash columns.
    pub(crate) fn settle(
        &mut self,
        lots: &mut LotBook,
        lot: PaidLot,
        journal: &mut Journal,
        (seller, turn): (Account, i32),
        (seller_cash, group_cash): (&mut i64, &mut [i64]),
    ) {
        let legs = self.legs(lots, lot);
        if legs.is_empty() {
            return;
        }
        // Only the proceeds pay: a seller in debt does not keep them from the bill.
        let mut proceeds = lot.net;
        *seller_cash -= lot.net;
        for (payee, amount, kind) in legs {
            let Account::Group(lender) = payee else {
                unreachable!("a group holds every secured bill")
            };
            let entry = Record {
                payer: seller,
                payee,
                amount,
                kind,
                turn,
            };
            let cash = &mut group_cash[lender as usize];
            let paid = journal.transfer_buffered(entry, &mut proceeds, cash);
            assert_eq!(paid, amount, "the proceeds cover the bill's part");
        }
        *seller_cash += proceeds;
    }
}

/// Pays the bills on a sold lot out of the proceeds its seller has just received.
pub(crate) fn settle_liens(world: &mut WorldState, seller: Account, lot: PaidLot) {
    note_receipt(world, seller, lot.into());
    let lots = &world.get::<MarketStore>().lots;
    if !lots.has_unpaid_lien(lot.cell, lot.sequence) {
        return;
    }
    let mut liens = Liens::take(world);
    let legs = liens.legs(&mut world.get_mut::<MarketStore>().lots, lot);
    pay_from_proceeds(world, seller, lot.net, &legs);
    liens.restore(world);
}

#[cfg(test)]
#[path = "liens_tests.rs"]
mod liens_tests;
