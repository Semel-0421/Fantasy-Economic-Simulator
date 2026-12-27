//! Bill guarantees and the reserve behind them (Plan 4a Task 6).
use crate::common;
use crate::consignment_bills::{scene_with, Scene};
use crate::private_banks_founding::refused;
use crate::private_banks_products::national_wallet_discounts_no_bill;

use common::banks::assert_full_reserve;
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_sim::agents::credit::{draw_bill, issue_bill, BillTerms, SecuredBill};
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::private_banks::guarantee::fee;
use fes_sim::agents::{BillRoom, FacilityTable, GroupTable, PrivateBanks};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::WorldState;
use fes_sim::System;

/// The bill scene with goods worth 300,000, a rich postal bank to hold the bills and the trade bank.
struct Guarantee {
    s: Scene,
    trade: i32,
}

fn guarantee(capital: i64) -> Guarantee {
    let mut s = scene_with(&[], 30_000);
    let Account::Group(postal) = s.bank else {
        unreachable!()
    };
    let world = &mut s.sim.context_mut().world;
    let banks = world.get::<PrivateBanks>();
    let nation = banks.nation_of(postal) as usize;
    let trade = banks.trade[nation];
    world.get_mut::<BillRoom>().room[nation] = 10_000_000;
    let groups = world.get_mut::<GroupTable>();
    groups.cash[postal as usize] = 10_000_000;
    groups.cash[trade as usize] = capital;
    Guarantee { s, trade }
}

impl Guarantee {
    fn draw(&mut self, face: i64, guarantor: i32) -> Option<u64> {
        let terms = BillTerms {
            units: 10,
            face,
            recourse: true,
            guarantor,
            payable_at: -1,
        };
        let s = &mut self.s;
        draw_bill(s.sim.context_mut(), s.cell, s.borrower, s.bank, terms)
    }

    fn coins(&self, account: Account) -> i64 {
        account.spendable(self.s.sim.world()).expect("an account")
    }

    /// The trade bank's free capital and its reserve.
    fn trade_coins(&self) -> (i64, i64) {
        let capital = self.coins(Account::Group(self.trade));
        (capital, self.coins(Account::BankGuarantee(self.trade)))
    }

    fn set_issuer_cash(&mut self, coins: i64) {
        let Account::Facility(f) = self.s.borrower else {
            unreachable!()
        };
        let world = &mut self.s.sim.context_mut().world;
        world.get_mut::<FacilityTable>().cash[f as usize] = coins;
    }

    /// The bill falls due and the credit system runs.
    fn fall_due(&mut self) {
        let ctx = self.s.sim.context_mut();
        let turn = ctx.turn();
        ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
        CreditSystem::default().execute(ctx).unwrap();
        assert_full_reserve(&self.s.sim, "the bill fell due");
    }

    fn bill(&self, id: u64) -> Option<SecuredBill> {
        let bills = &self.s.sim.world().get::<BillRoom>().secured;
        bills.iter().find(|bill| bill.id == id).copied()
    }
}

#[test]
fn guarantee_moves_the_full_face_into_the_reserve() {
    let mut g = guarantee(500_000);
    let trade = g.trade;
    let id = g.draw(150_000, trade).expect("a guaranteed bill");
    assert_eq!(g.bill(id).unwrap().guarantor, trade);
    // The goods are worth twice the face: 10 per mille.
    assert_eq!(g.trade_coins(), (500_000 - 150_000 + 1_500, 150_000));
    let discount = Fx::from_permille(20).mul_int(150_000);
    assert_eq!(g.coins(g.s.borrower), 150_000 - discount - 1_500);
    assert_full_reserve(&g.s.sim, "a guarantee");
    assert_saved_and_loaded(&g.s.sim);
}

/// Also checks `private_banks_products::national_wallet_discounts_no_bill`, which needs the same
/// two years of bills.
#[test]
fn reserve_is_never_below_guaranteed_face() {
    // A world whose first large bill comes well within the two years.
    let mut sim = common::build(&common::sample_config(&["credit.bill_producers,1"]), 4);
    let (mut guaranteed, mut drawn) = (0, false);
    for turn in 0..104 {
        sim.step().expect("step");
        assert_full_reserve(&sim, &format!("turn {turn}"));
        let room = sim.world().get::<BillRoom>();
        assert!(room.reserve.iter().all(|&coins| coins >= 0), "turn {turn}");
        guaranteed += room.reserve.iter().sum::<i64>();
        drawn |= national_wallet_discounts_no_bill(room, turn);
    }
    assert!(guaranteed > 0, "bills were guaranteed");
    assert!(drawn, "national_wallet_discounts_no_bill: bills were drawn");
    assert_conserved(&sim, "104 turns of guarantees");
    assert_saved_and_loaded(&sim);
}

#[test]
fn guarantee_refused_when_free_capital_is_short() {
    let mut g = guarantee(199_999);
    let trade = g.trade;
    assert!(g.draw(200_000, trade).is_none());
    assert_eq!(g.trade_coins(), (199_999, 0));
    assert!(g.draw(199_999, trade).is_some());
}

#[test]
fn large_bill_needs_a_guarantee() {
    let mut g = guarantee(500_000);
    let trade = g.trade;
    assert!(g.draw(100_001, -1).is_none());
    assert!(g.draw(100_001, trade).is_some());
    let mut g = guarantee(500_000);
    assert!(g.draw(100_000, -1).is_some());
}

#[test]
fn fee_rises_with_past_defaults_and_falls_with_collateral() {
    let sim = build_sample(&[]);
    let config = &sim.context().services.database.config;
    assert_eq!(fee(config, 0, 2_000, 1_000), 10);
    assert_eq!(fee(config, 2, 1_999, 1_000), 30);
    assert_eq!(fee(config, 2, 2_000, 1_000), 10);
    assert_eq!(fee(config, 4, 0, 1_000), 50);
    assert_eq!(fee(config, 4, 2_000, 1_000), 30);
    assert_eq!(fee(config, 9, 0, 1_000), 50, "no more than the highest");
}

#[test]
fn paid_bill_returns_the_reserve_to_capital() {
    let mut g = guarantee(500_000);
    let trade = g.trade;
    let id = g.draw(150_000, trade).expect("a guaranteed bill");
    g.set_issuer_cash(150_000);
    let holder = g.coins(g.s.bank);
    g.fall_due();
    assert!(g.bill(id).is_none());
    assert_eq!(g.coins(g.s.bank), holder + 150_000);
    assert_eq!(g.trade_coins(), (500_000 + 1_500, 0));
}

#[test]
fn holder_paid_when_issuer_bankrupt_and_bank_under_floor() {
    let mut g = guarantee(500_000);
    let trade = g.trade;
    g.draw(150_000, trade).expect("a guaranteed bill");
    g.set_issuer_cash(0);
    let world = &mut g.s.sim.context_mut().world;
    world.get_mut::<GroupTable>().cash[trade as usize] = 0;
    let holder = g.coins(g.s.bank);
    g.fall_due();
    let paid = g.coins(g.s.bank) - holder;
    assert_eq!(paid, 150_000, "the full face on the day");
    assert_eq!(g.trade_coins(), (0, 0));
    let room = g.s.sim.world().get::<BillRoom>();
    assert_eq!(room.defaults_of(g.s.guild), 1);
}

#[test]
fn bank_takes_over_the_claim_with_recourse() {
    let mut g = guarantee(500_000);
    let trade = g.trade;
    let id = g.draw(150_000, trade).expect("a guaranteed bill");
    g.set_issuer_cash(40_000);
    g.fall_due();
    let bill = g.bill(id).expect("the claim is the bank's");
    assert_eq!((bill.lender, bill.guarantor), (Account::Group(trade), -1));
    assert_eq!((bill.balance, bill.recourse), (110_000, true));
    let pledged = g.s.sim.world().get::<MarketStore>().pledged_units(id);
    assert_eq!(pledged, 10);
    assert_eq!(g.trade_coins(), (500_000 + 1_500 - 110_000, 0));
    assert_saved_and_loaded(&g.s.sim);
    g.set_issuer_cash(110_000);
    g.fall_due();
    assert!(g.bill(id).is_none());
    assert_eq!(g.trade_coins(), (500_000 + 1_500, 0));
}

/// The next week of the credit system.
fn next_week(g: &mut Guarantee) {
    let ctx = g.s.sim.context_mut();
    ctx.clock_mut().advance();
    CreditSystem::default().execute(ctx).unwrap();
    assert_full_reserve(&g.s.sim, "a week later");
}

/// Order W7: the discount over the term is the agreed interest of a bill, 2 % for 8 weeks here.
#[test]
fn a_bill_unpaid_at_its_date_grows_by_its_discount_for_the_guarantor_who_took_it_over() {
    let mut g = guarantee(500_000);
    let trade = g.trade;
    let id = g.draw(150_000, trade).expect("a guaranteed bill");
    let holder = g.coins(g.s.bank);
    g.set_issuer_cash(40_000);
    g.fall_due();
    assert_eq!(g.bill(id).unwrap().balance, 110_000, "nothing at its date");
    assert_eq!(g.coins(g.s.bank), holder + 150_000, "the holder has it all");
    let week = |owed: i64| Fx::from_permille(20).mul_int(owed) / 8;
    let mut owed = 110_000;
    for _ in 0..3 {
        next_week(&mut g);
        assert!(week(owed) > 0);
        owed += week(owed);
        assert_eq!(g.bill(id).unwrap().balance, owed);
    }
    assert_eq!(g.trade_coins(), (500_000 + 1_500 - 110_000, 0), "a claim");
    assert_saved_and_loaded(&g.s.sim);

    owed += week(owed);
    g.set_issuer_cash(owed + 7);
    g.s.sim.context_mut().world.journal.clear();
    next_week(&mut g);
    assert!(g.bill(id).is_none());
    assert_eq!(g.coins(g.s.borrower), 7);
    let gained = owed - 110_000;
    assert_eq!(g.trade_coins(), (500_000 + 1_500 + gained, 0));
    let paid = g.s.sim.world().journal.records().iter();
    let interest = paid.filter(|t| t.kind == TransferKind::Interest);
    let interest: i64 = interest.map(|t| t.amount).sum();
    let discount = Fx::from_permille(20).mul_int(150_000);
    assert_eq!(interest, discount + gained, "the discount and the growth");
}

#[test]
fn an_unguaranteed_bill_grows_from_the_week_after_its_date() {
    let mut g = guarantee(500_000);
    let id = g.draw(80_000, -1).expect("a bill");
    g.set_issuer_cash(0);
    for _ in 0..8 {
        assert_eq!(g.bill(id).unwrap().balance, 80_000);
        next_week(&mut g);
    }
    assert_eq!(g.s.sim.turn(), g.bill(id).unwrap().due);
    assert_eq!(g.bill(id).unwrap().balance, 80_000, "at its date");
    next_week(&mut g);
    assert_eq!(g.bill(id).unwrap().balance, 80_200);
}

#[test]
fn a_save_whose_reserve_or_defaults_are_wrong_is_refused() {
    let reserve = |coins: &'static [(usize, i64)]| {
        move |world: &mut WorldState| {
            let reserve = &mut world.get_mut::<BillRoom>().reserve;
            for &(from_end, amount) in coins {
                let at = reserve.len() - 1 - from_end;
                reserve[at] = amount;
            }
        }
    };
    assert!(!refused(reserve(&[])));
    assert!(
        refused(reserve(&[(0, -500), (1, 500)])),
        "slots of no nation"
    );
    assert!(refused(|world| world.get_mut::<BillRoom>().reserve[0] = 5));
    assert!(!refused(|world| world
        .get_mut::<BillRoom>()
        .note_default(0)));
    assert!(refused(|world| {
        world.get_mut::<BillRoom>().note_default(99_999);
    }));
}

#[test]
fn only_the_trade_bank_has_a_reserve_and_only_the_post_holds_orders() {
    let sim = build_sample(&[]);
    let [postal, trade] = sim.world().get::<PrivateBanks>().of_nation(0);
    let coins = |account: Account| account.spendable(sim.world());
    assert_eq!(coins(Account::BankGuarantee(trade)), Some(0));
    assert_eq!(coins(Account::BankGuarantee(postal)), None);
    assert_eq!(coins(Account::PostalTransit(postal)), Some(0));
    assert_eq!(coins(Account::PostalTransit(trade)), None);
}

#[test]
fn postal_bank_never_guarantees() {
    let mut g = guarantee(500_000);
    let Account::Group(postal) = g.s.bank else {
        unreachable!()
    };
    assert!(g.draw(50_000, postal).is_none());
    // Nor does a bank guarantee a bill that it holds itself.
    let trade = g.trade;
    g.s.bank = Account::Group(trade);
    assert!(g.draw(50_000, trade).is_none());
    let s = &mut g.s;
    let ctx = s.sim.context_mut();
    assert!(issue_bill(ctx, s.cell, s.borrower, s.bank, 10, 50_000, true).is_some());
}
