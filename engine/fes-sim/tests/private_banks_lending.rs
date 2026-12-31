//! Who lends, at what rate, to whom (Plan 4a Task 3).
use crate::common;

use common::banks::{found_player_company, player_at_branch, without_bank_types};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::bank_npc::lend;
use fes_sim::agents::finance::event_kind::CREDIT_CRUNCH;
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::private_banks::deposits::deposit;
use fes_sim::agents::private_banks::lender::{
    book_loss, choose_lender, column, lendable, lenders_of, pay_out_loan, take_repayment, LenderId,
    Owed,
};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{
    BankState, FacilityTable, FinanceState, GroupTable, LandState, LoanTable, NpcLoanTable,
    PlayerState,
};
use fes_sim::commands::bank::{RepayLoan, TakeLoan};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, RejectCode, Simulation};

const NATION: usize = 1;

fn refs(sim: &Simulation) -> Refs<'_> {
    let services = &sim.context().services;
    Refs {
        db: &services.database,
        nodes: services.get::<NodeTable>(),
        banks: services.get::<NodeBanks>(),
    }
}

fn lenders(sim: &Simulation) -> [LenderId; 3] {
    lenders_of(sim.world().get::<PrivateBanks>(), NATION as i32)
}

/// Gives each lender of the nation a loan rate, in permille a year.
fn set_rates(sim: &mut Simulation, rates: [i64; 3]) {
    for (lender, rate) in lenders(sim).into_iter().zip(rates) {
        let at = column(sim.world(), lender);
        let finance = sim.context_mut().world.get_mut::<FinanceState>();
        finance.lender_rate[at] = Fx::from_permille(rate).raw();
    }
}

fn set_capital(sim: &mut Simulation, lender: LenderId, coins: i64) {
    let group = lender.group().expect("a private bank") as usize;
    let cash = sim.world().get::<GroupTable>().cash[group];
    sim.context_mut().world.get_mut::<GroupTable>().cash[group] = coins;
    issue(sim, coins - cash);
}

/// Counts coins a test put into the nation as issued.
fn issue(sim: &mut Simulation, coins: i64) {
    let r = refs(sim);
    let continent = r.nodes.continent[r.banks.nation_node(r.nodes, NATION as i32) as usize];
    let world = &mut sim.context_mut().world;
    common::credibility::add_supply(world, continent as usize, coins);
}

/// Sets what the national bank holds over the state's target; the books no longer balance.
fn set_excess(sim: &mut Simulation, excess: i64) {
    let r = refs(sim);
    let now = state_excess(sim.world(), r.nodes, r.banks, &r.db.config, NATION as i32);
    sim.context_mut().world.get_mut::<BankState>().reserve[NATION] += excess - now;
}

/// A facility of the nation, and its node.
fn facility(sim: &Simulation) -> (i32, i32) {
    let r = refs(sim);
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count())
        .map(|f| (f as i32, facilities.node[f]))
        .find(|&(_, node)| r.banks.nation_of(r.nodes, node) == NATION as i32)
        .expect("a facility in the nation")
}

fn npc_loan(sim: &mut Simulation, borrower: i32, amount: i64) -> i64 {
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    lend(&mut ctx.world, r, borrower, NATION as i32, amount)
}

fn chosen(sim: &Simulation, amount: i64, allow_national: bool) -> Option<LenderId> {
    let node = facility(sim).1;
    choose_lender(sim.world(), refs(sim), node, amount, allow_national, None)
}

fn code(sim: &Simulation, command: &dyn Command) -> Option<RejectCode> {
    command.validate(sim.context()).reject().map(|r| r.code)
}

/// The player, without a company, at a branch of the nation, with land to pledge.
fn landowner(sim: &mut Simulation) {
    player_at_branch(sim, NATION);
    let node = sim.world().get::<PlayerState>().node;
    sim.context_mut().world.get_mut::<LandState>().player_plots[node as usize] = 20;
}

#[test]
fn npc_borrows_from_the_cheapest_lender_with_money() {
    let mut sim = build_sample(&["bank.npc_max_reserve_share_permille,1000"]);
    let [postal, trade, national] = lenders(&sim);
    set_excess(&mut sim, 10_000);
    set_rates(&mut sim, [90, 60, 120]);
    let f = facility(&sim).0;
    assert_eq!(npc_loan(&mut sim, f, 500), 500);
    let loans = sim.world().get::<NpcLoanTable>();
    let row = loans.find(f).expect("a loan");
    assert_eq!(loans.lender[row], trade.0);
    assert_eq!(loans.capital_part[row], loans.balance[row]);
    let term = i64::from(refs(&sim).db.config.npc_loan_term_weeks);
    assert_eq!(loans.interest[row], 500 * 60 / 1000 * term / 52);

    set_capital(&mut sim, trade, 499);
    assert_eq!(chosen(&sim, 500, true), Some(postal));
    set_capital(&mut sim, postal, 499);
    assert_eq!(chosen(&sim, 500, true), Some(national));
    assert_saved_and_loaded(&sim);
}

#[test]
fn tie_goes_private_before_national_then_lower_id() {
    let mut sim = build_sample(&[]);
    without_bank_types(&mut sim);
    let [postal, trade, national] = lenders(&sim);
    set_excess(&mut sim, 10_000);
    set_rates(&mut sim, [60, 60, 60]);
    assert_eq!(chosen(&sim, 100, true), Some(postal));
    set_capital(&mut sim, postal, 0);
    assert_eq!(chosen(&sim, 100, true), Some(trade));
    set_rates(&mut sim, [60, 60, 59]);
    assert_eq!(chosen(&sim, 100, true), Some(national));
    assert_eq!(chosen(&sim, 100, false), Some(trade));
}

#[test]
fn no_lender_has_money() {
    let mut sim = build_sample(&[]);
    let [postal, trade, _] = lenders(&sim);
    set_capital(&mut sim, postal, 0);
    set_capital(&mut sim, trade, 0);
    set_excess(&mut sim, -10);
    let f = facility(&sim).0;
    let rows = sim.world().get::<NpcLoanTable>().count();
    let reserve = sim.world().get::<BankState>().reserve.clone();
    assert_eq!(npc_loan(&mut sim, f, 500), 0);
    assert_eq!(chosen(&sim, 1, true), None);
    assert_eq!(sim.world().get::<NpcLoanTable>().count(), rows);
    assert_eq!(sim.world().get::<BankState>().reserve, reserve);
}

#[test]
fn policy_loan_stops_at_the_share_of_the_wallet_excess() {
    let mut sim = build_sample(&[
        "bank.policy_loan_share_permille,500",
        "bank.npc_max_reserve_share_permille,1000",
    ]);
    let [postal, trade, national] = lenders(&sim);
    set_capital(&mut sim, postal, 0);
    set_capital(&mut sim, trade, 0);
    set_excess(&mut sim, 1000);
    assert_eq!(lendable(sim.world(), refs(&sim), national, None), 500);
    let f = facility(&sim).0;
    assert_eq!(npc_loan(&mut sim, f, 2000), 500);
    assert_eq!(lendable(sim.world(), refs(&sim), national, None), 0);
    assert_eq!(npc_loan(&mut sim, f + 1, 2000), 0);
}

#[test]
fn individual_player_cannot_take_a_policy_loan() {
    let mut sim = build_sample(&[]);
    landowner(&mut sim);
    common::banks::fund_national_bank(&mut sim, 1_000_000);
    let [postal, _, national] = lenders(&sim);
    let borrow = |lender: LenderId| TakeLoan {
        lender: lender.0,
        amount: 100,
    };
    let refused = code(&sim, &borrow(national));
    assert_eq!(refused, Some(RejectCode::NeedsCompany));

    let coins = |sim: &Simulation| sim.world().get::<PlayerState>().coins.iter().sum::<i64>();
    let before = coins(&sim);
    assert_eq!(code(&sim, &borrow(postal)), None);
    borrow(postal).apply(sim.context_mut());
    assert_eq!(coins(&sim), before + 100);
    assert_eq!(sim.world().get::<LoanTable>().lender, [postal.0]);

    found_player_company(&mut sim);
    // Change A (DEC-152): land is no collateral at the national bank, a deposit is.
    assert_eq!(code(&sim, &borrow(national)), Some(RejectCode::Other));
    let node = sim.world().get::<PlayerState>().node;
    let c = refs(&sim).nodes.continent[node as usize];
    let bank = postal.group().expect("a private bank");
    let world = &mut sim.context_mut().world;
    world.get_mut::<PlayerState>().coins[c as usize] += 1_000;
    common::credibility::add_supply(world, c as usize, 1_000);
    deposit(world, Account::Player(c), bank, 1_000);
    assert_eq!(code(&sim, &borrow(national)), None, "one loan per lender");
    borrow(national).apply(sim.context_mut());
    assert_eq!(sim.world().get::<LoanTable>().count(), 2);
    let balance = sim.world().get::<LoanTable>().balance[0];
    let repay = RepayLoan {
        lender: postal.0,
        amount: balance,
    };
    assert_eq!(code(&sim, &repay), None);
    repay.apply(sim.context_mut());
    assert_eq!(sim.world().get::<LoanTable>().lender, [national.0]);
    assert_conserved(&sim, "after the repayment");
    assert_saved_and_loaded(&sim);
}

#[test]
fn a_bank_of_another_nation_lends_nothing_here() {
    let mut sim = build_sample(&[]);
    landowner(&mut sim);
    let away = sim.world().get::<PrivateBanks>().trade[0];
    for lender in [LenderId::bank(away).0, 0, i32::MIN, i32::MAX] {
        let borrow = TakeLoan { lender, amount: 1 };
        assert_ne!(borrow.validate(sim.context()), CommandResult::Ok);
    }
}

#[test]
fn loan_coins_leave_the_lenders_capital() {
    let mut sim = build_sample(&["bank.npc_max_reserve_share_permille,1000"]);
    let [postal, ..] = lenders(&sim);
    set_rates(&mut sim, [10, 60, 60]);
    let bank = postal.group().expect("a private bank") as usize;
    let f = facility(&sim).0;
    let held = |sim: &Simulation| {
        let facilities = sim.world().get::<FacilityTable>();
        let groups = sim.world().get::<GroupTable>();
        (groups.cash[bank], facilities.cash[f as usize])
    };
    let before = held(&sim);
    assert_eq!(npc_loan(&mut sim, f, 400), 400);
    assert_eq!(held(&sim), (before.0 - 400, before.1 + 400));
    assert_conserved(&sim, "after the loan");
}

/// The player's instalments go from their deposit at the lending bank into its capital.
#[test]
fn instalments_come_from_the_deposit_at_the_lending_bank() {
    use fes_sim::commands::private_bank::PrivateBankTransfer;
    let mut sim = build_sample(&["bank.loan_term_weeks,10"]);
    landowner(&mut sim);
    let [_, trade, _] = lenders(&sim);
    let bank = trade.group().expect("a private bank");
    let borrow = TakeLoan {
        lender: trade.0,
        amount: 1000,
    };
    borrow.apply(sim.context_mut());
    let pay_in = PrivateBankTransfer { bank, amount: 900 };
    assert_eq!(pay_in.validate(sim.context()), CommandResult::Ok);
    pay_in.apply(sim.context_mut());
    sim.context_mut()
        .world
        .get_mut::<PlayerState>()
        .coins
        .fill(0);
    let weekly = sim.world().get::<LoanTable>().weekly_payment[0];
    let owed = sim.world().get::<LoanTable>().balance[0];
    sim.step().expect("step");
    assert_eq!(sim.world().get::<LoanTable>().balance[0], owed - weekly);
    common::banks::assert_full_reserve(&sim, "after the instalment");
    let interest: i64 = sim
        .world()
        .journal
        .records()
        .iter()
        .filter(|e| e.payer == Account::BankVault(bank) && e.kind == TransferKind::Interest)
        .map(|e| e.amount)
        .sum();
    assert!(interest > 0 && interest < weekly, "{interest} of {weekly}");
}

#[test]
fn write_off_reduces_the_lenders_book_capital_not_coins() {
    let mut sim = build_sample(&[]);
    let [postal, ..] = lenders(&sim);
    let bank = postal.group().expect("a private bank");
    let f = Account::Facility(facility(&sim).0);
    let ctx = sim.context_mut();
    let (world, config) = (&mut ctx.world, &ctx.services.database.config);
    let owed = pay_out_loan(world, config, postal, f, (300, 30), None);
    let paid = take_repayment(world, owed, f, 110);
    assert_eq!((paid.balance, paid.interest), (110, 10));
    let left = Owed {
        balance: 220,
        capital_part: 220,
        interest: 20,
        ..owed
    };
    let cash = world.get::<GroupTable>().cash.clone();
    book_loss(world, left, f);
    assert_eq!(world.get::<GroupTable>().cash, cash);
    let loss = world.journal.accruals().last().expect("an accrual");
    assert_eq!(loss.kind, TransferKind::WriteOff);
    assert_eq!(
        (loss.payer, loss.payee, loss.amount),
        (Account::Group(bank), f, 200)
    );
    assert_conserved(&sim, "after the write-off");
}

#[test]
fn split_interest_remainder() {
    let owed = Owed {
        lender: LenderId::national(0),
        borrower: 0,
        balance: 202,
        capital_part: 101,
        interest: 2,
    };
    let world = fes_sim::world::WorldState::default();
    let one = owed.part(&world, 1);
    assert_eq!((one.capital_part, one.interest), (1, 0));
    let half = owed.part(&world, 101);
    assert_eq!((half.capital_part, half.interest), (51, 1));
    assert_eq!(owed.part(&world, 202), owed);
}

#[test]
fn crunch_blocks_all_three_lenders() {
    let mut sim = build_sample(&[]);
    landowner(&mut sim);
    found_player_company(&mut sim);
    set_excess(&mut sim, 10_000);
    let f = facility(&sim).0;
    assert!(chosen(&sim, 100, true).is_some());
    let finance = sim.context_mut().world.get_mut::<FinanceState>();
    finance.event[NATION] = CREDIT_CRUNCH;
    assert_eq!(chosen(&sim, 100, true), None);
    assert_eq!(npc_loan(&mut sim, f, 100), 0);
    for lender in lenders(&sim) {
        let borrow = TakeLoan {
            lender: lender.0,
            amount: 100,
        };
        let refusal = borrow.validate(sim.context());
        let text = format!("{refusal:?}");
        assert!(text.contains("credit crunch"), "{text}");
    }
}

/// Each lender's rate follows its own money; the nation's figures are the sums of the three.
#[test]
fn rates_and_records_are_per_lender() {
    let mut sim = build_sample(&[
        "finance.event_chance_permille,0",
        "bank.npc_max_reserve_share_permille,0",
    ]);
    let [postal, trade, _] = lenders(&sim);
    set_capital(&mut sim, postal, 100);
    let (f, _) = facility(&sim);
    let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
    loans.add(f, postal.0, 900_000, 1);
    for _ in 0..13 {
        sim.step().expect("step");
    }
    let finance = sim.world().get::<FinanceState>();
    let rate = |lender| finance.lender_rate[column(sim.world(), lender)];
    let base = refs(&sim).db.config.loan_interest_per_year.raw();
    assert!(rate(postal) > base);
    assert_eq!(rate(trade), base);
    let record = finance.latest().expect("a record");
    let sum: i64 = lenders(&sim)
        .map(|lender| record.lender_lent[column(sim.world(), lender)])
        .iter()
        .sum();
    assert_eq!(record.nation_lent[NATION], sum);
    assert!(record.lender_lent[column(sim.world(), postal)] > 800_000);
}
