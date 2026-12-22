//! Package C1b: the fiscal state, the two accounts, receipts and `E`, the room and the pledge.
use crate::common::fiscal::*;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_sim::agents::finance::MoneyTotals;
use fes_sim::economy::fiscal::{Fiscal, FiscalYear};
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
