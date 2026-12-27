//! The wallet split (Plan 4a Task 1): the state's own coins and the coins the national bank only
//! keeps for others are separate accounts, and the national bank serves companies alone.
use crate::common;

use common::banks::{assert_full_reserve, found_player_company, player_at_branch, set_deposit};
use common::credibility::{entrusting_group, give_claim};
use common::{assert_conserved, build_sample};
use fes_sim::agents::finance::event_kind::{CREDIT_CRUNCH, RATE_SPIKE};
use fes_sim::agents::finance_system::{FinanceSystem, FinancialEventStarted};
use fes_sim::agents::state_spending::StateSpendingSystem;
use fes_sim::agents::{BankState, PlayerState};
use fes_sim::commands::bank::{BankTransfer, RepayLoan, TakeLoan};
use fes_sim::economy::credibility::Credibility;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{Command, CommandResult, RejectCode, Simulation, System};

/// A nation of the continent whose coins the player starts with.
const NATION: usize = 1;

/// The player at a branch with a company and a deposit of 500 paid in from the purse.
fn depositor(config: &[&str]) -> Simulation {
    let mut sim = build_sample(config);
    player_at_branch(&mut sim, NATION);
    found_player_company(&mut sim);
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    assert!(player.coins.iter().any(|&coins| coins >= 500));
    run(&mut sim, &BankTransfer { amount: 500 });
    assert_eq!(deposit(&sim), 500);
    sim
}

fn run(sim: &mut Simulation, command: &dyn Command) {
    assert_eq!(command.validate(sim.context()), CommandResult::Ok);
    command.apply(sim.context_mut());
}

fn deposit(sim: &Simulation) -> i64 {
    sim.world().get::<BankState>().player_deposit[NATION]
}

fn code(sim: &Simulation, command: &dyn Command) -> Option<RejectCode> {
    command
        .validate(sim.context())
        .reject()
        .map(|reason| reason.code)
}

#[test]
fn custody_coins_equal_deposit_every_turn() {
    // Plan 4c Task 1A: custody is the deposit and the group claims; a share set by hand moves them.
    let mut sim = depositor(&[]);
    sim.context_mut()
        .world
        .get_mut::<Credibility>()
        .custody_share
        .fill(500);
    for turn in 0..104 {
        sim.step().expect("step");
        assert_full_reserve(&sim, &format!("turn {turn}"));
        assert_conserved(&sim, &format!("turn {turn}"));
    }
}

#[test]
fn state_spending_cannot_touch_custody() {
    let mut sim = build_sample(&[
        "bank.state_reserve_target_permille,0",
        "bank.state_spending_permille,1000",
    ]);
    let bank = sim.context_mut().world.get_mut::<BankState>();
    bank.reserve[NATION] = 0;
    set_deposit(bank, NATION, 500);
    // Plan 4c Task 1A: a group's claim is kept as the deposit is.
    let g = entrusting_group(&sim, NATION);
    give_claim(&mut sim, g, NATION, 300);
    StateSpendingSystem.execute(sim.context_mut()).unwrap();
    let wallet = Account::BankReserve(NATION as i32);
    let custody = Account::NationalCustody(NATION as i32);
    // Package C1b: the debt service fund and the crown purse pay no wages either.
    let fund = Account::DebtFund(NATION as i32);
    let crown = Account::CrownPurse(NATION as i32);
    let wages = sim.world().journal.records().iter().filter(|entry| {
        entry.kind == TransferKind::Wage && [wallet, custody, fund, crown].contains(&entry.payer)
    });
    assert_eq!(wages.count(), 0);
    assert_eq!(sim.world().get::<BankState>().national_custody[NATION], 800);
    assert_full_reserve(&sim, "after the state's wages");
}

#[test]
fn withdrawal_never_refused_for_lack_of_bank_coins() {
    let mut sim = depositor(&[]);
    sim.context_mut().world.get_mut::<BankState>().reserve[NATION] = 0;
    let purse = |sim: &Simulation| sim.world().get::<PlayerState>().coins.iter().sum::<i64>();
    let before = purse(&sim);
    run(&mut sim, &BankTransfer { amount: -500 });
    assert_eq!((purse(&sim), deposit(&sim)), (before + 500, 0));
    assert_full_reserve(&sim, "after the withdrawal");
}

#[test]
fn deposit_earns_nothing() {
    let mut sim = depositor(&[]);
    for _ in 0..52 {
        sim.step().expect("step");
    }
    assert_eq!(deposit(&sim), 500);
}

#[test]
fn national_bank_refuses_player_without_company() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    set_deposit(sim.context_mut().world.get_mut::<BankState>(), NATION, 500);
    let (lender, amount) = (NATION as i32, 100);
    let refused: [&dyn Command; 4] = [
        &BankTransfer { amount },
        &BankTransfer { amount: -amount },
        &TakeLoan { lender, amount },
        &RepayLoan { lender, amount },
    ];
    for command in refused {
        assert_eq!(code(&sim, command), Some(RejectCode::NeedsCompany));
    }
}

#[test]
fn national_bank_accepts_player_company() {
    let sim = depositor(&[]);
    assert_full_reserve(&sim, "after the deposit");
    let lender = NATION as i32;
    let repay = code(&sim, &RepayLoan { lender, amount: 1 });
    assert_eq!(repay, Some(RejectCode::Other), "only the loan is missing");
}

#[test]
fn bank_run_never_starts() {
    let mut sim = build_sample(&["finance.event_chance_permille,1000"]);
    for quarter in 0..40 {
        sim.context_mut().clock_mut().turn = quarter * 13 + 12;
        FinanceSystem.execute(sim.context_mut()).unwrap();
        sim.context_mut().dispatch_events().unwrap();
    }
    let events = sim.context().events.turn_log().iter();
    let kinds: Vec<u8> = events
        .filter_map(|e| (**e).as_any().downcast_ref::<FinancialEventStarted>())
        .map(|e| e.kind)
        .collect();
    assert!(kinds.contains(&CREDIT_CRUNCH) && kinds.contains(&RATE_SPIKE));
    assert!(kinds
        .iter()
        .all(|kind| [CREDIT_CRUNCH, RATE_SPIKE].contains(kind)));
}

#[test]
fn a_save_whose_custody_is_not_the_deposit_is_refused() {
    let mut sim = depositor(&[]);
    let load = |sim: &Simulation| {
        let services = &sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &sim.save())
    };
    let loaded = load(&sim).expect("a full reserve loads");
    assert_eq!(deposit(&loaded), 500);
    assert_full_reserve(&loaded, "after loading");
    let bank = sim.context_mut().world.get_mut::<BankState>();
    bank.national_custody[NATION] = 499;
    assert!(load(&sim).is_err());
    set_deposit(sim.context_mut().world.get_mut::<BankState>(), NATION, -10);
    assert!(load(&sim).is_err());
    // Plan 4c Task 1A: custody that is not the deposit and the group claims is refused too.
    let bank = sim.context_mut().world.get_mut::<BankState>();
    (bank.player_deposit[NATION], bank.national_custody[NATION]) = (500, 500);
    let g = entrusting_group(&sim, NATION);
    give_claim(&mut sim, g, NATION, 300);
    assert_full_reserve(
        &load(&sim).expect("custody of deposit and claims loads"),
        "claims",
    );
    sim.context_mut().world.get_mut::<BankState>().group_custody[g] = 299;
    assert!(load(&sim).is_err());
}
