//! Bill guarantees and the reserve behind them (Plan 4a Task 6, rules G1 to G6): the trade bank sets
//! the full face of a bill aside, so that its holder is paid on the day whatever the issuer does.
use crate::agents::credit::{pay_bill, SecuredBill};
use crate::agents::BillRoom;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_data::SimulationConfig;

/// Past defaults that bring the fee to its highest.
const DEFAULTS_AT_MOST: i32 = 4;

/// What the trade bank asks for guaranteeing `face`: more with the issuer's past `defaults`, less
/// when the goods behind the bill are worth twice its face.
pub fn fee(config: &SimulationConfig, defaults: i32, cover: i64, face: i64) -> i64 {
    let lowest = config.bills_guarantee_fee_min_permille;
    let range = config.bills_guarantee_fee_max_permille - lowest;
    let risk = range * defaults.min(DEFAULTS_AT_MOST) / DEFAULTS_AT_MOST;
    let relief = if cover / 2 >= face { range / 2 } else { 0 };
    let permille = lowest + (risk - relief).max(0);
    face * i64::from(permille) / 1000
}

/// Moves `face` of the bank's capital, which it must have, into its reserve and takes the fee.
pub(crate) fn set_aside(world: &mut WorldState, bank: i32, issuer: Account, face: i64, fee: i64) {
    let (capital, reserve) = (Account::Group(bank), Account::BankGuarantee(bank));
    let moved = transfer(world, capital, reserve, face, TransferKind::Transfer);
    assert_eq!(moved, face, "the bank has the coins");
    let paid = transfer(world, issuer, capital, fee, TransferKind::Fee);
    assert_eq!(paid, fee, "the issuer has the fee");
}

/// Gives `amount` of what was set aside for `bill` back to its guarantor.
pub(crate) fn release(world: &mut WorldState, bill: SecuredBill, amount: i64) {
    if bill.guarantor >= 0 {
        let reserve = Account::BankGuarantee(bill.guarantor);
        let capital = Account::Group(bill.guarantor);
        let moved = transfer(world, reserve, capital, amount, TransferKind::Transfer);
        assert_eq!(moved, amount, "the reserve covers the bill");
    }
}

/// On the due date of a guaranteed bill: the bank pays its holder what the issuer did not, out of
/// the reserve, and takes the bill over with its recourse and collateral.
pub(crate) fn settle(world: &mut WorldState, row: usize) {
    let bill = world.get::<BillRoom>().secured[row];
    if bill.guarantor < 0 {
        return;
    }
    let reserve = Account::BankGuarantee(bill.guarantor);
    let paid = pay_bill(world, reserve, bill, bill.balance);
    assert_eq!(paid, bill.balance, "the reserve covers the bill");
    release(world, bill, bill.face - bill.balance);
    let bill = &mut world.get_mut::<BillRoom>().secured[row];
    bill.lender = Account::Group(bill.guarantor);
    bill.guarantor = -1;
    // The post has done its part: it collected for the holder who has now been paid.
    bill.payable_at = -1;
}
