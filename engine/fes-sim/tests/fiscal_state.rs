//! Package C1b: the fiscal state, the two accounts, receipts and `E`, the room and the pledge.
use crate::common::fiscal::*;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_sim::agents::finance::MoneyTotals;
use fes_sim::economy::fiscal::{
    is_tax_outflow, receipt_class, week_net_tax, Fiscal, FiscalYear, ReceiptClass,
};
use fes_sim::economy::fiscal_math::expected_receipts;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;

fn load(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
}

fn nation_total(sim: &mut Simulation, nation: usize) -> i64 {
    let ctx = sim.context_mut();
    let mut totals = MoneyTotals::new(0, 0);
    std::mem::swap(&mut totals, ctx.services.get_mut::<MoneyTotals>());
    let nodes = ctx.services.get::<NodeTable>();
    totals.recompute(&ctx.world, nodes, ctx.services.get::<NodeBanks>());
    let total = totals.nation_total(nation);
    *ctx.services.get_mut::<MoneyTotals>() = totals;
    total
}

/// Moves 70 of nation 0's wallet into its fund and 30 into its crown purse.
fn fill_both(sim: &mut Simulation) {
    let world = &mut sim.context_mut().world;
    let kind = TransferKind::InternalFunding;
    assert_eq!(
        transfer(world, wallet(0), Account::DebtFund(0), 70, kind),
        70
    );
    assert_eq!(
        transfer(world, wallet(0), Account::CrownPurse(0), 30, kind),
        30
    );
}

#[test]
fn the_fund_and_the_purse_start_empty() {
    let sim = build_sample(&[]);
    let f = fiscal(&sim);
    assert!(f.nation_count() > 0);
    assert_eq!(f, &Fiscal::new(f.nation_count()));
    assert!(f.fund.iter().chain(&f.crown).all(|&coins| coins == 0));
    assert!(f.expected.iter().chain(&f.arrears).all(|&v| v == 0));
    assert!(f.published.iter().all(|p| p.year == -1));
}

#[test]
fn coins_in_the_fund_and_the_purse_are_counted() {
    let mut sim = build_sample(&[]);
    assert!(wallet_of(&sim, 0) >= 100, "the wallet opens with coins");
    let total = nation_total(&mut sim, 0);
    fill_both(&mut sim);
    assert_conserved(&sim, "after the two moves");
    let held = |account: Account| -> i64 {
        let all = Account::balances(sim.world());
        all.filter(|&(a, _)| a == account).map(|(_, c)| c).sum()
    };
    assert_eq!(held(Account::DebtFund(0)), 70);
    assert_eq!(held(Account::CrownPurse(0)), 30);
    assert_eq!((fund_of(&sim, 0), crown_of(&sim, 0)), (70, 30));
    assert_eq!(nation_total(&mut sim, 0), total);
}

#[test]
fn the_fund_is_not_spendable() {
    let mut sim = build_sample(&[]);
    let excess = excess_of(&sim, 0);
    fill_both(&mut sim);
    assert_eq!(Account::DebtFund(0).spendable(sim.world()), None);
    assert_eq!(Account::CrownPurse(0).spendable(sim.world()), None);
    assert_eq!(excess_of(&sim, 0), excess - 100);
}

/// Every column of nation 0 set to a distinct value in range.
fn distinct(f: &mut Fiscal) {
    f.fund[0] = 11;
    f.crown[0] = 12;
    f.expected[0] = 13;
    f.receipts_year[0] = -14;
    f.last_receipts[0] = 15;
    f.pending[0] = -16;
    f.remainder[0] = 999;
    f.arrears[0] = 0;
    f.paid_from_fund[0] = 18;
    f.paid_from_excess[0] = 19;
    f.paid_under_target[0] = 20;
    f.crown_received[0] = 21;
    f.crown_granted[0] = 22;
    f.crown_spent[0] = 23;
    f.published[0] = FiscalYear {
        year: 3,
        expected: 31,
        receipts: -32,
        service_due: 33,
        pledge_cap: 34,
        fund: 35,
        tax_cover: Some(36),
        room: 37,
        debt_ratio: 38,
        arrears: 39,
        weeks_behind: 40,
        paid_from_fund: 41,
        paid_from_excess: 42,
        paid_under_target: 43,
        crown_received: 44,
        crown_granted: 45,
        crown_spent: 46,
    };
}

#[test]
fn fiscal_is_saved_and_loaded() {
    let mut sim = build_sample(&[]);
    distinct(fiscal_mut(&mut sim));
    let before = fiscal(&sim).clone();
    assert_saved_and_loaded(&sim);
    let loaded = load(&sim).expect("load");
    assert_eq!(loaded.world().get::<Fiscal>(), &before);
    assert_eq!(before.published[1].tax_cover, None);
}

#[test]
fn a_save_with_a_bad_fiscal_section_is_refused() {
    let spoil: [fn(&mut Fiscal); 9] = [
        |f| f.fund[0] = -1,
        |f| f.crown[0] = -1,
        |f| f.remainder[0] = 1000,
        |f| f.remainder[0] = -1,
        |f| f.arrears[0] = -1,
        |f| f.expected[0] = -1,
        |f| f.published[0].year = -2,
        |f| f.published[0].debt_ratio = 1001,
        |f| f.published[0].room = -1,
    ];
    for (i, spoil) in spoil.into_iter().enumerate() {
        let mut sim = build_sample(&[]);
        assert!(load(&sim).is_ok(), "the unspoiled save loads");
        spoil(fiscal_mut(&mut sim));
        assert!(load(&sim).is_err(), "spoil {i}");
    }
}

#[test]
fn the_new_accounts_round_trip_in_the_journal() {
    let mut sim = build_sample(&[]);
    fill_both(&mut sim);
    let loaded = load(&sim).expect("load");
    let payees: Vec<Account> = loaded
        .world()
        .journal
        .records()
        .iter()
        .map(|r| r.payee)
        .collect();
    assert!(payees.contains(&Account::DebtFund(0)));
    assert!(payees.contains(&Account::CrownPurse(0)));
    assert_eq!(loaded.world_hash(), sim.world_hash());
    assert_eq!((fund_of(&loaded, 0), crown_of(&loaded, 0)), (70, 30));
}

// Task 3: what counts as tax, the year's receipts and `E`.

fn kinds_classed(class: ReceiptClass, payer: Account) -> Vec<TransferKind> {
    let all = fes_sim::stats::transfer_kinds();
    assert!(all.len() >= 47, "the save table knows every kind");
    all.into_iter()
        .filter(|&k| receipt_class(k, payer) == class)
        .collect()
}

#[test]
fn every_kind_has_a_decided_class() {
    use TransferKind::*;
    let group = Account::Group(0);
    assert_eq!(
        kinds_classed(ReceiptClass::Tax, group),
        [
            Tax,
            Fee,
            ShipperToll,
            LobbyFee,
            CompanyTax,
            CompanyTaxDistribution,
            MiningRight
        ]
    );
    assert_eq!(
        kinds_classed(ReceiptClass::Crown, group),
        [Interest, Dividend]
    );
    assert_eq!(
        kinds_classed(ReceiptClass::Sale, group),
        [Purchase, MetalPurchase]
    );
    assert_eq!(
        receipt_class(Transfer, Account::CompanyTaxHold(0)),
        ReceiptClass::Tax
    );
    assert_eq!(receipt_class(Transfer, group), ReceiptClass::Return);
    assert!(is_tax_outflow(CompanyTaxRefund, group));
    assert!(is_tax_outflow(Transfer, Account::CompanyTaxHold(0)));
    assert!(!is_tax_outflow(Transfer, group));
}

#[test]
fn no_undecided_kind_reaches_a_wallet() {
    let mut sim = crate::common::build(&crate::common::sample_config(&[]), 1);
    for turn in 0..104 {
        sim.step().unwrap();
        let records = turn_records(&sim);
        if turn % 13 == 12 {
            assert!(!records.is_empty(), "turn {turn} has records");
        }
        for r in records {
            if matches!(r.payee, Account::BankReserve(_)) && r.payer != r.payee {
                let class = receipt_class(r.kind, r.payer);
                assert!(
                    class != ReceiptClass::Unexpected,
                    "{:?} from {:?}",
                    r.kind,
                    r.payer
                );
            }
        }
    }
}

/// Twin worlds that differ only in the kind of what the test pays: same balances everywhere.
fn twins() -> (Simulation, Simulation) {
    let mut a = build_sample(&[]);
    let mut b = build_sample(&[]);
    for sim in [&mut a, &mut b] {
        fund_own_account(sim, 0, 1_000);
    }
    (a, b)
}

fn step_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().unwrap();
    }
}

#[test]
fn receipts_are_tax_net_of_refunds() {
    let (mut a, mut b) = twins();
    let own = own_account(&a, 0);
    let before = week_net_tax(&mut a.context_mut().world)[0];
    // The scripted world: 100 of tax, 40 of crown income, 30 of tax going back.
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut a, 0, 40, TransferKind::Dividend);
    let world = &mut a.context_mut().world;
    assert_eq!(
        transfer(world, wallet(0), own, 30, TransferKind::CompanyTaxRefund),
        30
    );
    assert_eq!(week_net_tax(world)[0], before + 70);
    // The twin moves the same coins under kinds that are no tax.
    pay_wallet(&mut b, 0, 140, TransferKind::InternalFunding);
    let world = &mut b.context_mut().world;
    assert_eq!(
        transfer(world, wallet(0), own, 30, TransferKind::Transfer),
        30
    );
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).receipts_year[0],
        fiscal(&b).receipts_year[0] + 70
    );
}

#[test]
fn two_weeks_of_one_quarter_are_each_counted_once() {
    let (mut a, mut b) = twins();
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut b, 0, 100, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).receipts_year[0],
        fiscal(&b).receipts_year[0] + 100
    );
    pay_tax(&mut a, 0, 60);
    pay_wallet(&mut b, 0, 60, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).receipts_year[0],
        fiscal(&b).receipts_year[0] + 160
    );
}

#[test]
fn the_week_that_closes_a_quarter_is_counted() {
    let (mut a, mut b) = twins();
    step_to(&mut a, 12);
    step_to(&mut b, 12);
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut b, 0, 100, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert!(fiscal(&b).receipts_year[0] > 0 && fiscal(&b).expected[0] > 0);
    assert_eq!(fiscal(&a).expected[0], fiscal(&b).expected[0] + 400);
    assert!(a.world().journal.records().iter().all(|r| r.turn != 12));

    step_to(&mut a, 51);
    step_to(&mut b, 51);
    let lead = fiscal(&a).receipts_year[0] - fiscal(&b).receipts_year[0];
    pay_tax(&mut a, 0, 100);
    pay_wallet(&mut b, 0, 100, TransferKind::InternalFunding);
    a.step().unwrap();
    b.step().unwrap();
    assert_eq!(
        fiscal(&a).last_receipts[0],
        fiscal(&b).last_receipts[0] + lead + 100
    );
    assert!(a.world().journal.records().iter().all(|r| r.turn != 51));
}

#[test]
fn e_follows_the_first_estimate_and_the_new_year() {
    let mut sim = build_sample(&[]);
    for turn in 0..12 {
        sim.step().unwrap();
        assert!(fiscal(&sim).expected.iter().all(|&e| e == 0), "turn {turn}");
    }
    sim.step().unwrap();
    let f = fiscal(&sim).clone();
    assert!(
        f.receipts_year.iter().any(|&r| r > 0),
        "some nation collected tax"
    );
    for n in 0..f.nation_count() {
        assert_eq!(f.expected[n], f.receipts_year[n].max(0) * 4, "nation {n}");
    }
    // E does not move inside a year.
    for turn in 13..51 {
        sim.step().unwrap();
        assert_eq!(fiscal(&sim).expected, f.expected, "turn {turn}");
    }
    // It is fixed again at the new year, from the receipts the close of week 51 kept.
    let before = fiscal(&sim).clone();
    sim.step().unwrap();
    let after = fiscal(&sim);
    for n in 0..after.nation_count() {
        let r = after.last_receipts[n];
        assert_eq!(
            after.expected[n],
            expected_receipts(before.expected[n], r, 500)
        );
        assert_eq!(after.receipts_year[n], 0);
    }
}
