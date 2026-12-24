//! A pledge is a lien, not a lock (lead's order 5, 2026-12-22): a buyer of the shelf takes pledged
//! units at the shelf price, the proceeds pay the bill first and the rest stays with the owner.
use crate::common;
use crate::consignment_bills::{scene_with, Scene};

use fes_sim::agents::credit::issue_bill;
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::{BillRoom, FacilityTable, GroupTable};
use fes_sim::economy::{clear_market_order, MarketOrder, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{Simulation, System};

/// The scene's shelf emptied but for the borrower's ten units at `price`, `pledged` of them behind
/// a bill of `face` coins that the bank can just advance, the borrower's cash 0 and the buyer rich.
fn pledged_shelf(price: i32, pledged: i32, face: i64, recourse: bool) -> (Scene, u64) {
    let mut s = scene_with(&[], price);
    let ctx = s.sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    for lot in markets.quote_owned(s.cell, Account::Genesis, i32::MAX) {
        if lot.owner != s.borrower {
            markets.withdraw_owned(s.cell, lot.owner, lot.units);
        }
    }
    let Account::Group(bank) = s.bank else {
        unreachable!()
    };
    ctx.world.get_mut::<BillRoom>().room.fill(100_000);
    ctx.world.get_mut::<GroupTable>().cash[bank as usize] = 9_800;
    let id = issue_bill(ctx, s.cell, s.borrower, s.bank, pledged, face, recourse).expect("a bill");
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    ctx.world.get_mut::<FacilityTable>().cash[f as usize] = 0;
    ctx.world.get_mut::<GroupTable>().cash[s.buyer as usize] = 100_000;
    ctx.world.journal.clear();
    (s, id)
}

fn buy(sim: &mut Simulation, buyer: i32, cell: usize, units: i32) -> i64 {
    let ctx = sim.context_mut();
    let order = MarketOrder {
        buyer: Account::Group(buyer),
        cell,
        units,
        limit: i32::MAX,
    };
    let quote = clear_market_order(ctx, order).expect("a sale");
    assert_eq!(quote.unfilled, 0);
    quote.gross
}

fn owner_cash(s: &Scene) -> i64 {
    s.borrower.spendable(s.sim.world()).unwrap()
}

fn balance(s: &Scene) -> Option<i64> {
    let bills = &s.sim.world().get::<BillRoom>().secured;
    bills.first().map(|bill| bill.balance)
}

fn paid_to(s: &Scene, payee: Account) -> i64 {
    let legs = s.sim.world().journal.records().iter();
    legs.filter(|r| r.payer == s.borrower && r.payee == payee)
        .filter(|r| matches!(r.kind, TransferKind::Repay | TransferKind::Interest))
        .map(|r| r.amount)
        .sum()
}

#[test]
fn a_sale_of_pledged_units_pays_the_bill_to_the_coin() {
    let (mut s, id) = pledged_shelf(2_000, 10, 10_000, true);
    assert_eq!(buy(&mut s.sim, s.buyer, s.cell, 3), 6_000);
    assert_eq!(
        (paid_to(&s, s.bank), owner_cash(&s), balance(&s)),
        (6_000, 0, Some(4_000))
    );
    let markets = s.sim.world().get::<MarketStore>();
    assert_eq!(markets.pledged_units(id), 7);
    assert_eq!(markets.owned_by(s.cell, s.borrower), 0);
}

#[test]
fn a_sale_larger_than_the_balance_leaves_the_rest_with_the_owner() {
    let (mut s, id) = pledged_shelf(2_000, 10, 10_000, true);
    let before = s.bank.spendable(s.sim.world()).unwrap();
    assert_eq!(buy(&mut s.sim, s.buyer, s.cell, 8), 16_000);
    assert_eq!(s.bank.spendable(s.sim.world()).unwrap(), before + 10_000);
    assert_eq!((owner_cash(&s), balance(&s)), (6_000, None));
    let markets = s.sim.world().get::<MarketStore>();
    assert_eq!(markets.pledged_units(id), 0);
    assert_eq!(markets.owned_by(s.cell, s.borrower), 2, "the pledge is off");
}

#[test]
fn free_units_of_a_lot_go_first_and_leave_the_cover_whole() {
    let (mut s, id) = pledged_shelf(2_000, 6, 6_000, true);
    buy(&mut s.sim, s.buyer, s.cell, 4);
    assert_eq!((owner_cash(&s), balance(&s)), (8_000, Some(6_000)));
    assert_eq!(s.sim.world().get::<MarketStore>().pledged_units(id), 6);
    buy(&mut s.sim, s.buyer, s.cell, 1);
    assert_eq!((owner_cash(&s), balance(&s)), (8_000, Some(4_000)));
    assert_eq!(s.sim.world().get::<MarketStore>().pledged_units(id), 5);
}

#[test]
fn a_seller_in_debt_still_pays_the_bill_out_of_the_sale() {
    let (mut s, _) = pledged_shelf(2_000, 10, 10_000, true);
    let Account::Facility(f) = s.borrower else {
        unreachable!()
    };
    let facilities = s.sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.cash[f as usize] = -50_000;
    buy(&mut s.sim, s.buyer, s.cell, 10);
    assert_eq!((paid_to(&s, s.bank), balance(&s)), (10_000, None));
    let facilities = s.sim.world().get::<FacilityTable>();
    assert_eq!(facilities.cash[f as usize], -40_000);
}

#[test]
fn a_bill_without_recourse_loses_only_what_the_sales_left_open() {
    let (mut s, _) = pledged_shelf(2_000, 10, 10_000, false);
    s.sim.context_mut().world.get_mut::<MarketStore>().price[s.cell] = 700;
    buy(&mut s.sim, s.buyer, s.cell, 10);
    assert_eq!((owner_cash(&s), balance(&s)), (0, Some(3_000)));
    let ctx = s.sim.context_mut();
    let turn = ctx.turn();
    ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
    CreditSystem::default().execute(ctx).unwrap();
    assert_eq!(balance(&s), None);
    let lost = s.sim.world().journal.accruals().iter();
    let lost: i64 = lost
        .filter(|a| a.kind == TransferKind::WriteOff && a.payee == s.borrower)
        .map(|a| a.amount)
        .sum();
    assert_eq!(lost, 3_000);
}

#[test]
fn a_half_sold_pledge_goes_on_the_same_after_a_reload() {
    let (mut s, id) = pledged_shelf(2_000, 10, 10_000, true);
    buy(&mut s.sim, s.buyer, s.cell, 3);
    let services = &s.sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &s.sim.save(),
    )
    .expect("a half-sold pledge loads");
    let markets = loaded.world().get::<MarketStore>();
    assert_eq!(markets, s.sim.world().get::<MarketStore>());
    assert_eq!(markets.pledged_units(id), 7);
    for sim in [&mut s.sim, &mut loaded] {
        buy(sim, s.buyer, s.cell, 1);
        assert_eq!(sim.world().get::<BillRoom>().secured[0].balance, 2_000);
    }
    assert_eq!(s.sim.save(), loaded.save());
}

/// Of the face of 10,000 the bank advanced 9,800; the discount of 200 coins is paid last.
#[test]
fn a_sale_pays_the_principal_before_the_discount() {
    let (mut s, _) = pledged_shelf(2_000, 10, 10_000, true);
    assert_eq!(s.sim.world().get::<BillRoom>().secured[0].advance, 9_800);
    buy(&mut s.sim, s.buyer, s.cell, 4);
    buy(&mut s.sim, s.buyer, s.cell, 1);
    let legs = s.sim.world().journal.records().iter();
    let paid: Vec<_> = legs
        .filter(|r| r.payer == s.borrower && r.payee == s.bank)
        .map(|r| (r.amount, r.kind))
        .collect();
    let (repay, discount) = (TransferKind::Repay, TransferKind::Interest);
    assert_eq!(paid, [(8_000, repay), (1_800, repay), (200, discount)]);
}

#[test]
fn weeks_with_an_open_lien_are_the_same_for_any_worker_count() {
    let run = |workers| {
        let (mut s, _) = pledged_shelf(2_000, 10, 10_000, true);
        s.sim.set_workers(workers);
        for _ in 0..3 {
            buy(&mut s.sim, s.buyer, s.cell, 1);
            assert!(balance(&s).is_some(), "the lien is open");
            s.sim.step().unwrap();
        }
        s.sim.save()
    };
    assert!(run(1) == run(4), "4 workers");
}

#[test]
fn a_mixed_run_of_weeks_keeps_every_coin() {
    let (mut s, _) = pledged_shelf(2_000, 6, 6_000, true);
    let gap = common::coin_gap(&s.sim);
    for turn in 0..3 {
        buy(&mut s.sim, s.buyer, s.cell, 3);
        s.sim.step().unwrap();
        assert_eq!(common::coin_gap(&s.sim), gap, "coins kept, turn {turn}");
    }
    assert_ne!(
        balance(&s),
        Some(6_000),
        "a sale of the weeks paid on the bill"
    );
}
