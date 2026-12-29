//! What the private banks sell from their own capital (Plan 4a Task 4): advances on bills and price
//! cover for merchants. The national bank sells neither.
use crate::common;
use crate::consignment_bills::scene;

use common::{assert_conserved, build_sample};
use fes_sim::agents::credit::issue_bill;
use fes_sim::agents::private_banks::lender::cover_seller;
use fes_sim::agents::{BankState, BillRoom, CustodyTable, PrivateBanks};
use fes_sim::stats::{Account, TransferKind};

/// The national wallet discounts no bill: every secured bill has a bank group as lender. Runs each
/// turn inside `private_banks_guarantee::reserve_is_never_below_guaranteed_face`, which steps the
/// same two years of bills. Returns whether any bill was drawn.
pub(crate) fn national_wallet_discounts_no_bill(room: &BillRoom, turn: i32) -> bool {
    let lenders = room.secured.iter().map(|bill| bill.lender);
    let mut national = lenders.filter(|lender| !matches!(lender, Account::Group(_)));
    assert_eq!(
        national.next(),
        None,
        "national_wallet_discounts_no_bill: turn {turn}"
    );
    !room.secured.is_empty()
}

#[test]
fn bill_advance_leaves_the_banks_capital() {
    let mut s = scene();
    let reserve = s.sim.world().get::<BankState>().reserve.clone();
    let vault = s.sim.world().get::<CustodyTable>().vault.clone();
    let ctx = s.sim.context_mut();
    issue_bill(ctx, s.cell, s.borrower, s.bank, 10, 100, true).expect("a bill");
    assert_eq!(s.bank.spendable(&ctx.world), Some(0), "98 coins before");
    assert_eq!(s.borrower.spendable(&ctx.world), Some(98));
    assert_eq!(ctx.world.get::<BankState>().reserve, reserve);
    assert_eq!(ctx.world.get::<CustodyTable>().vault, vault);
}

#[test]
fn cover_premium_and_claim_use_bank_capital() {
    let mut sim = build_sample(&[
        "lod.mode,1",
        "merchants.hedge_swing_factor,1000",
        "merchants.hedge_chance_max_permille,1000",
    ]);
    let (mut premiums, mut claims) = (0, 0);
    for _ in 0..104 {
        sim.step().expect("step");
        let world = sim.world();
        let banks = world.get::<PrivateBanks>();
        let of_bank = |account| matches!(account, Account::Group(g) if banks.nation_of(g) >= 0);
        for posting in world.journal.records() {
            match posting.kind {
                TransferKind::Premium => {
                    assert!(!matches!(posting.payee, Account::BankReserve(_)));
                    premiums += i64::from(of_bank(posting.payee));
                }
                TransferKind::Claim => {
                    assert!(!matches!(posting.payer, Account::BankReserve(_)));
                    claims += i64::from(of_bank(posting.payer));
                }
                _ => {}
            }
        }
    }
    assert!(premiums > 0 && claims > 0, "{premiums} and {claims}");
    assert_conserved(&sim, "104 turns of price cover");
}

#[test]
fn merchant_takes_cover_from_the_bank_with_room() {
    assert_eq!(cover_seller([7, 4], [10, 10]), Some(4));
    assert_eq!(cover_seller([7, 4], [10, 0]), Some(7));
    assert_eq!(cover_seller([4, 7], [0, 10]), Some(7));
    assert_eq!(cover_seller([4, 7], [0, 0]), None);
}
