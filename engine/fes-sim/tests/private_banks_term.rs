//! Time deposits with maturity matching (Plan 4a Task 7).
use crate::common;

use common::bank_kit::*;
use common::banks::{assert_full_reserve, player_at_branch};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::bank_npc::lend;
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::private_banks::lender::{
    book_loss, column, lendable, lenders_of, pay_out_loan, take_repayment, LenderId, Owed,
};
use fes_sim::agents::private_banks::term::{
    advertised_rate, draw, eligible, mature, open_deposit, settle, split, TermBuckets, TermDeposits,
};
use fes_sim::agents::{BankState, FacilityTable, FinanceState, NpcLoanTable, PlayerState};
use fes_sim::commands::private_bank::OpenTermDeposit;
use fes_sim::economy::CurrencyState;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, CommandResult, Simulation};

fn deposit(sim: &mut Simulation, holder: Account, bank: i32, term: i32, amount: i64) {
    let paid = with(sim, |w, c| open_deposit(w, c, holder, bank, term, amount));
    assert_eq!(paid, amount);
}

/// The last bucket opened.
fn last_bucket(sim: &Simulation) -> usize {
    sim.world().get::<TermBuckets>().count() - 1
}

fn principals(sim: &Simulation, bucket: usize) -> Vec<i64> {
    let deposits = sim.world().get::<TermDeposits>();
    deposits
        .rows(bucket)
        .iter()
        .map(|&r| deposits.principal[r])
        .collect()
}

/// Takes a payment off NPC loan `row`.
fn reduce(sim: &mut Simulation, row: usize, paid: Owed) {
    let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
    loans.balance[row] -= paid.balance;
    loans.capital_part[row] -= paid.capital_part;
    loans.interest[row] -= paid.interest;
}

/// Only the postal bank lends: no capital at either bank, nothing over the state's target.
fn only_time_deposits(sim: &mut Simulation) {
    let [postal, trade] = banks(sim);
    set_capital(sim, postal, 0);
    set_capital(sim, trade, 0);
    let r = refs(sim);
    let excess = state_excess(sim.world(), r.nodes, r.banks, &r.db.config, NATION as i32);
    let c = continent(sim);
    let world = &mut sim.context_mut().world;
    world.get_mut::<BankState>().reserve[NATION] -= excess + 10;
    world.get_mut::<CurrencyState>().coin_supply[c] -= excess + 10;
}

/// Lends `amount` of the postal bank's money, interest `interest`, to a loan ending in `weeks`.
fn lend_postal(sim: &mut Simulation, borrower: Account, money: (i64, i64), weeks: i32) -> Owed {
    let postal = LenderId::bank(banks(sim)[0]);
    let week = Some(turn(sim) + weeks);
    with(sim, |w, c| {
        pay_out_loan(w, c, postal, borrower, money, week)
    })
}

#[test]
fn loan_uses_only_buckets_that_mature_after_it_ends() {
    let mut sim = build_sample(&["bank.term_safety_weeks,6"]);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 500)[0];
    deposit(&mut sim, saver, postal, 26, 500);
    let matures = turn(&sim) + 26;
    let config = &sim.context().services.database.config;
    // A loan ending four weeks before the deposit needs it two weeks longer.
    assert_eq!(eligible(sim.world(), config, postal, Some(matures - 4)), 0);
    assert_eq!(
        eligible(sim.world(), config, postal, Some(matures - 6)),
        500
    );
    assert_eq!(eligible(sim.world(), config, postal, None), 0);
    assert_full_reserve(&sim, "after the deposit");
    assert_conserved(&sim, "after the deposit");
}

#[test]
fn margin_draw_never_uses_term_money() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let saver = savers(&mut sim, 1, 1000)[0];
    deposit(&mut sim, saver, postal, 104, 500);
    deposit(&mut sim, saver, trade, 104, 500);
    set_capital(&mut sim, postal, 0);
    set_capital(&mut sim, trade, 0);
    let config = &sim.context().services.database.config;
    for bank in [postal, trade] {
        assert_eq!(eligible(sim.world(), config, bank, None), 0);
        assert_eq!(
            lendable(sim.world(), refs(&sim), LenderId::bank(bank), None),
            0
        );
    }
    // The margin draw itself is in `private_banks_margin.rs`.
}

#[test]
fn earliest_eligible_bucket_is_drawn_first() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 500)[0];
    deposit(&mut sim, saver, postal, 104, 300);
    let late = last_bucket(&sim) as i32;
    deposit(&mut sim, saver, postal, 52, 200);
    let early = last_bucket(&sim) as i32;
    let week = Some(turn(&sim) + 1);
    let drawn = with(&mut sim, |w, c| draw(w, c, postal, week, 350));
    assert_eq!(drawn, [(early, 200), (late, 150)]);
}

#[test]
fn repaid_coins_can_be_lent_again_within_the_window() {
    let mut sim = build_sample(&["bank.npc_max_reserve_share_permille,1000"]);
    only_time_deposits(&mut sim);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 1000)[0];
    deposit(&mut sim, saver, postal, 104, 1000);
    let (f, g) = (facility(&sim, 0), facility(&sim, 1));
    let lent = {
        let ctx = sim.context_mut();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        lend(&mut ctx.world, r, f, NATION as i32, 400)
    };
    assert_eq!(lent, 400);
    assert_full_reserve(&sim, "after the loan");
    let loans = sim.world().get::<NpcLoanTable>();
    let row = loans.find(f).expect("a loan");
    let owed = loans.owed(row);
    assert_eq!(owed.capital_part, 0, "all of it from time deposits");
    // The facility pays everything back; the coins reach the bucket when the bank settles.
    let account = Account::Facility(f);
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f as usize] += owed.balance;
    issue(&mut sim, owed.balance);
    let paid = with(&mut sim, |w, _| {
        take_repayment(w, owed, account, owed.balance)
    });
    reduce(&mut sim, row, paid);
    with(&mut sim, settle);
    assert_full_reserve(&sim, "after the repayment");
    let week = Some(turn(&sim) + refs(&sim).db.config.npc_loan_term_weeks);
    let config = &sim.context().services.database.config;
    assert_eq!(eligible(sim.world(), config, postal, week), 1000);
    let lent = {
        let ctx = sim.context_mut();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        lend(&mut ctx.world, r, g, NATION as i32, 1000)
    };
    assert_eq!(lent, 1000);
    assert_full_reserve(&sim, "after the second loan");
    assert_conserved(&sim, "after the second loan");
    assert_saved_and_loaded(&sim);
}

#[test]
fn maturity_pays_everything_due_on_the_date() {
    let mut sim = build_sample(&["bank.term_margin_permille,200"]);
    let [postal, _] = banks(&sim);
    let savers = savers(&mut sim, 2, 1000);
    deposit(&mut sim, savers[0], postal, 52, 600);
    deposit(&mut sim, savers[1], postal, 52, 400);
    let before = [cash(&sim, savers[0]), cash(&sim, savers[1])];
    let capital = cash(&sim, Account::Group(postal));
    let borrower = Account::Facility(facility(&sim, 0));
    let owed = lend_postal(&mut sim, borrower, (1000, 100), 26);
    assert_eq!(owed.capital_part, 0);
    let paid = with(&mut sim, |w, _| {
        take_repayment(w, owed, borrower, owed.balance)
    });
    assert_eq!(paid.balance, 1100);
    // The loan is gone; the bank settles what came in.
    let postal_id = LenderId::bank(postal).0;
    let loans = sim.world().get::<NpcLoanTable>();
    assert!(loans.lender.iter().all(|&l| l != postal_id));
    with(&mut sim, settle);
    assert_eq!(
        cash(&sim, Account::Group(postal)),
        capital + 20,
        "the margin"
    );
    let matures = turn(&sim) + 52;
    with(&mut sim, |w, _| mature(w, matures - 1));
    assert_eq!([cash(&sim, savers[0]), cash(&sim, savers[1])], before);
    with(&mut sim, |w, _| mature(w, matures));
    assert_eq!(
        [cash(&sim, savers[0]), cash(&sim, savers[1])],
        [before[0] + 600 + 48, before[1] + 400 + 32]
    );
    assert_eq!(sim.world().get::<TermBuckets>().count(), 0);
    assert_full_reserve(&sim, "after maturity");
    assert_conserved(&sim, "after maturity");
}

#[test]
fn depositors_bear_the_loss_pro_rata() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let savers = savers(&mut sim, 2, 1000);
    deposit(&mut sim, savers[0], postal, 52, 600);
    deposit(&mut sim, savers[1], postal, 52, 400);
    let bucket = last_bucket(&sim);
    let borrower = Account::Facility(facility(&sim, 0));
    let owed = lend_postal(&mut sim, borrower, (1000, 0), 26);
    let capital = cash(&sim, Account::Group(postal));
    let lost = Owed {
        balance: 100,
        capital_part: 0,
        interest: 0,
        ..owed
    };
    with(&mut sim, |w, _| book_loss(w, lost, borrower));
    assert_eq!(principals(&sim, bucket), [540, 360]);
    assert_eq!(cash(&sim, Account::Group(postal)), capital, "no coin moves");
    let accrual = *sim.world().journal.accruals().last().expect("an accrual");
    assert_eq!(accrual.kind, TransferKind::WriteOff);
    assert_eq!(
        (accrual.payer, accrual.amount),
        (Account::BankTerm(postal), 100)
    );
    assert_full_reserve(&sim, "after the loss");
}

#[test]
fn term_loss_remainder_goes_to_largest_holder() {
    assert_eq!(split(1, &[3, 2, 2]), [1, 0, 0]);
    assert_eq!(split(7, &[3, 2, 2]), [3, 2, 2]);
    assert_eq!(split(2, &[1, 1, 1]), [1, 1, 0]);
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let savers = savers(&mut sim, 3, 10);
    for (&saver, amount) in savers.iter().zip([3, 2, 2]) {
        deposit(&mut sim, saver, postal, 52, amount);
    }
    let bucket = last_bucket(&sim);
    let borrower = Account::Facility(facility(&sim, 0));
    let owed = lend_postal(&mut sim, borrower, (7, 0), 26);
    let loss = |balance| Owed {
        balance,
        capital_part: 0,
        interest: 0,
        ..owed
    };
    with(&mut sim, |w, _| book_loss(w, loss(1), borrower));
    assert_eq!(principals(&sim, bucket), [2, 2, 2]);
    with(&mut sim, |w, _| book_loss(w, loss(6), borrower));
    assert_eq!(principals(&sim, bucket), [0, 0, 0]);
    assert_full_reserve(&sim, "after the losses");
}

#[test]
fn unresolved_loan_keeps_the_bucket_open_for_that_claim_only() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 1000)[0];
    deposit(&mut sim, saver, postal, 52, 1000);
    let bucket = last_bucket(&sim);
    let f = facility(&sim, 0);
    let borrower = Account::Facility(f);
    let owed = lend_postal(&mut sim, borrower, (400, 0), 26);
    let postal_id = LenderId::bank(postal).0;
    sim.context_mut()
        .world
        .get_mut::<NpcLoanTable>()
        .add(f, postal_id, owed.balance, 1);
    *sim.context_mut()
        .world
        .get_mut::<NpcLoanTable>()
        .capital_part
        .last_mut()
        .unwrap() = 0;
    let before = cash(&sim, saver);
    let matures = turn(&sim) + 52;
    with(&mut sim, |w, _| mature(w, matures));
    assert_eq!(cash(&sim, saver), before + 600);
    let buckets = sim.world().get::<TermBuckets>();
    assert_eq!(
        (buckets.lent[bucket], buckets.open_claims[bucket]),
        (400, 1)
    );
    assert_eq!(principals(&sim, bucket), [400]);
    let config = &sim.context().services.database.config;
    assert_eq!(eligible(sim.world(), config, postal, Some(matures - 30)), 0);
    // A recovery is paid on to the depositor as it comes.
    let loans = sim.world().get::<NpcLoanTable>();
    let row = loans.find(f).unwrap();
    let owed = loans.owed(row);
    let paid = with(&mut sim, |w, _| take_repayment(w, owed, borrower, 150));
    reduce(&mut sim, row, paid);
    with(&mut sim, settle);
    with(&mut sim, |w, _| mature(w, matures + 1));
    assert_eq!(cash(&sim, saver), before + 750);
    assert_eq!(principals(&sim, bucket), [250]);
    assert_full_reserve(&sim, "after the recovery");
    assert_conserved(&sim, "after the recovery");
}

#[test]
fn there_is_no_early_withdrawal() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/tests/fixtures/commands.json"
    );
    let samples: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("samples")).expect("json");
    let names: Vec<String> = samples
        .as_array()
        .expect("a list")
        .iter()
        .map(|c| match c {
            serde_json::Value::Object(o) => o.keys().next().expect("a name").clone(),
            other => other.as_str().expect("a name").to_owned(),
        })
        .collect();
    assert!(names.contains(&"OpenTermDeposit".to_owned()));
    let term = names
        .iter()
        .filter(|n| n.contains("Term"))
        .collect::<Vec<_>>();
    assert_eq!(
        term,
        ["OpenTermDeposit"],
        "no command takes a time deposit out"
    );
}

#[test]
fn households_and_groups_pick_the_higher_advertised_rate() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let set = |sim: &mut Simulation, bank: i32, permille: i64| {
        let at = column(sim.world(), LenderId::bank(bank));
        sim.context_mut()
            .world
            .get_mut::<FinanceState>()
            .lender_rate[at] = Fx::from_permille(permille).raw();
    };
    set(&mut sim, postal, 60);
    set(&mut sim, trade, 90);
    let config = &sim.context().services.database.config;
    assert!(
        advertised_rate(sim.world(), config, trade, 52)
            > advertised_rate(sim.world(), config, postal, 52)
    );
    let opened = sim.world().get::<TermBuckets>().count();
    sim.step().expect("step");
    let buckets = sim.world().get::<TermBuckets>();
    let here: Vec<i32> = (opened..buckets.count())
        .map(|b| buckets.bank[b])
        .filter(|b| [postal, trade].contains(b))
        .collect();
    assert!(!here.is_empty(), "households and groups saved");
    assert!(here.iter().all(|&b| b == trade), "{here:?}");
    assert_full_reserve(&sim, "after a week");
    assert_conserved(&sim, "after a week");
    let _ = lenders_of;
}

#[test]
fn player_opens_a_time_deposit_at_a_branch() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let [postal, _] = banks(&sim);
    let c = continent(&sim) as i32;
    sim.context_mut().world.get_mut::<PlayerState>().coins[c as usize] += 500;
    issue(&mut sim, 500);
    let before = cash(&sim, Account::Player(c));
    let bad = OpenTermDeposit {
        bank: postal,
        term_weeks: 30,
        amount: 100,
    };
    assert_ne!(bad.validate(sim.context()), CommandResult::Ok);
    let open = OpenTermDeposit {
        bank: postal,
        term_weeks: 52,
        amount: 300,
    };
    assert_eq!(open.validate(sim.context()), CommandResult::Ok);
    open.apply(sim.context_mut());
    assert_eq!(cash(&sim, Account::Player(c)), before - 300);
    let buckets = sim.world().get::<TermBuckets>();
    let deposits = sim.world().get::<TermDeposits>();
    assert_eq!(deposits.held(buckets, Account::Player(c), postal), 300);
    assert_full_reserve(&sim, "after the deposit");
    assert_conserved(&sim, "after the deposit");
    assert_saved_and_loaded(&sim);
}
