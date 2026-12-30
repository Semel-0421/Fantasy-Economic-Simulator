//! What the private banks sell from their own capital (Plan 4a Task 4): advances on bills and price
//! cover for merchants. The national bank sells neither.
use crate::consignment_bills::scene;
use crate::price_risk::{Road, UNITS, WILD};

use fes_sim::agents::credit::issue_bill;
use fes_sim::agents::merchants::traits::AGGRESSIVE;
use fes_sim::agents::private_banks::lender::cover_seller;
use fes_sim::agents::{AgentTable, BankState, BillRoom, CustodyTable, PrivateBanks};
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

/// A bold merchant covers its load in a wild market; before it arrives the price falls.
#[test]
fn cover_premium_and_claim_use_bank_capital() {
    let mut road = Road::from_place(None, AGGRESSIVE, WILD, &[]);
    let own = Account::Merchant(road.merchant as i32);
    road.go();
    let agents = road.sim.world().get::<AgentTable>();
    let (floor, seller) = (
        agents.hedge_floor[road.merchant],
        agents.hedge_bank[road.merchant],
    );
    assert!(floor > 0, "the load is covered");
    assert!(road.sim.world().get::<PrivateBanks>().nation_of(seller) >= 0);
    let bank = Account::Group(seller);
    let paid = |road: &Road, kind| {
        let records = road.sim.world().journal.records().iter();
        let of_row = records.filter(|r| r.kind == kind && [r.payer, r.payee].contains(&own));
        let of_row = of_row.map(|r| (r.payer, r.payee, r.amount));
        of_row.collect::<Vec<_>>()
    };
    let [(payer, payee, premium)] = paid(&road, TransferKind::Premium)[..] else {
        panic!("one premium");
    };
    assert_eq!((payer, payee), (own, bank));
    assert!(premium > 0);

    let price = floor / UNITS / 2;
    let reserve = road.sim.world().get::<BankState>().reserve.clone();
    let vault = road.sim.world().get::<CustodyTable>().vault.clone();
    let covered = road.weeks_to_the_sale(price as i32, bank);
    let [(payer, payee, claim)] = paid(&road, TransferKind::Claim)[..] else {
        panic!("one claim");
    };
    assert_eq!((payer, payee), (bank, own));
    assert!((1..=floor).contains(&claim), "{claim} of {floor}");
    assert_eq!(covered - bank.spendable(road.sim.world()).unwrap(), claim);
    assert_eq!(road.sim.world().get::<BankState>().reserve, reserve);
    assert_eq!(road.sim.world().get::<CustodyTable>().vault, vault);
}

#[test]
fn merchant_takes_cover_from_the_bank_with_room() {
    assert_eq!(cover_seller([7, 4], [10, 10]), Some(4));
    assert_eq!(cover_seller([7, 4], [10, 0]), Some(7));
    assert_eq!(cover_seller([4, 7], [0, 10]), Some(7));
    assert_eq!(cover_seller([4, 7], [0, 0]), None);
}
