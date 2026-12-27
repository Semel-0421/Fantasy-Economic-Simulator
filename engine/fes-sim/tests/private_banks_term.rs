//! Time deposits with maturity matching (Plan 4a Task 7).
use crate::common;

use common::bank_kit::*;
use common::banks::{assert_full_reserve, player_at_branch};
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::{DetRandom, Fx};
use fes_data::money::LEAST_TERM_LOAN_PART;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::bank_npc::lend;
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::private_banks::fund::{subscribe, FundTable, FundUnits, FundVentureShares};
use fes_sim::agents::private_banks::invest::{liquidity_floor, weekly_offer};
use fes_sim::agents::private_banks::lender::{
    book_loss, column, lendable, lenders_of, pay_out_loan, reduce_loan, take_repayment, LenderId,
    Owed,
};
use fes_sim::agents::private_banks::term::{
    advertised_rate, draw, eligible, mature, open_deposit, split, TermBuckets, TermDeposits,
    TermFunding,
};
use fes_sim::agents::{
    AssetMarkets, BankState, FacilityTable, FinanceState, GroupTable, LandState, LoanTable,
    NpcLoanTable, PlayerState,
};
use fes_sim::commands::bank::{RepayLoan, TakeLoan};
use fes_sim::commands::private_bank::OpenTermDeposit;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable, WorldState};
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

/// Takes a payment off NPC loan `row`; its time-deposit part reaches the buckets at once.
fn reduce(sim: &mut Simulation, row: usize, paid: Owed) {
    with(sim, |w, c| reduce_loan::<NpcLoanTable>(w, c, row, paid));
}

/// Books `owed`, lent to facility `f`, as its NPC loan; returns the row.
fn book_npc_loan(sim: &mut Simulation, f: i32, owed: Owed) -> usize {
    let loans = sim.context_mut().world.get_mut::<NpcLoanTable>();
    loans.add(f, owed.lender.0, owed.balance, 1);
    *loans.capital_part.last_mut().unwrap() = owed.capital_part;
    *loans.interest.last_mut().unwrap() = owed.interest;
    loans.count() - 1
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
    common::credibility::add_supply(world, c, -(excess + 10));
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
    assert_eq!(
        eligible(sim.world(), config, postal, Some(matures - 4), i64::MAX),
        0
    );
    assert_eq!(
        eligible(sim.world(), config, postal, Some(matures - 6), i64::MAX),
        500
    );
    assert_eq!(eligible(sim.world(), config, postal, None, i64::MAX), 0);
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
        assert_eq!(eligible(sim.world(), config, bank, None, i64::MAX), 0);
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
fn a_loan_takes_nothing_or_a_gold_from_a_bucket_and_what_was_promised() {
    let mut rng = DetRandom::new(11);
    let mut roll = |bound: u64| (rng.next_u64() % bound) as i64;
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let week = turn(&sim) + 26;
    for _ in 0..500 {
        let count = 1 + roll(8) as usize;
        let mut buckets = sim.world().get::<TermBuckets>().clone();
        buckets.bank = (0..count)
            .map(|_| [postal, trade][roll(4) as usize / 3])
            .collect();
        buckets.term = vec![104; count];
        buckets.matures = (0..count).map(|_| week + roll(20) as i32).collect();
        buckets.idle = (0..count).map(|_| roll(400)).collect();
        buckets.lent = vec![0; count];
        buckets.interest = vec![0; count];
        buckets.open_claims = vec![0; count];
        let before = buckets.idle.clone();
        *sim.context_mut().world.get_mut::<TermBuckets>() = buckets;
        let amount = roll(1500);
        let all = {
            let config = &sim.context().services.database.config;
            eligible(sim.world(), config, postal, Some(week), i64::MAX)
        };
        let promised = {
            let config = &sim.context().services.database.config;
            eligible(sim.world(), config, postal, Some(week), amount)
        };
        let drawn = with(&mut sim, |w, c| draw(w, c, postal, Some(week), amount));
        assert_eq!(drawn.iter().map(|&(_, part)| part).sum::<i64>(), promised);
        assert!(drawn.iter().all(|&(_, part)| part >= LEAST_TERM_LOAN_PART));
        assert!(promised <= amount && promised > amount.min(all) - LEAST_TERM_LOAN_PART);
        let after = sim.world().get::<TermBuckets>();
        let taken: Vec<_> = before.iter().zip(&after.idle).map(|(b, a)| b - a).collect();
        assert_eq!(taken, after.lent);
        assert!(drawn.iter().all(|&(b, part)| taken[b as usize] == part));
        assert_eq!(taken.iter().sum::<i64>(), promised);
    }
}

#[test]
fn the_rest_under_a_gold_comes_from_the_banks_own_coins_or_there_is_no_loan() {
    for (own, lent) in [(0, 0), (49, 0), (50, 150)] {
        let mut sim = build_sample(&["bank.npc_max_reserve_share_permille,1000"]);
        only_time_deposits(&mut sim);
        let [postal, _] = banks(&sim);
        let saver = savers(&mut sim, 1, 1100)[0];
        deposit(&mut sim, saver, postal, 52, 100);
        deposit(&mut sim, saver, postal, 104, 1000);
        set_capital(&mut sim, postal, own);
        let f = facility(&sim, 0);
        let got = {
            let ctx = sim.context_mut();
            let r = Refs {
                db: &ctx.services.database,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            };
            lend(&mut ctx.world, r, f, NATION as i32, 150)
        };
        assert_eq!(got, lent, "with {own} of its own");
        let funding = sim.world().get::<TermFunding>();
        let parts = if lent > 0 { vec![100] } else { vec![] };
        assert_eq!(funding.amount, parts);
    }
}

#[test]
fn a_bank_without_the_rest_of_a_loan_refuses_the_player() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    let node = sim.world().get::<PlayerState>().node;
    sim.context_mut().world.get_mut::<LandState>().player_plots[node as usize] = 20;
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 1100)[0];
    deposit(&mut sim, saver, postal, 104, 100);
    let borrow = TakeLoan {
        lender: LenderId::bank(postal).0,
        amount: 150,
    };
    let buckets = sim.context_mut().world.get_mut::<TermBuckets>();
    buckets.matures[0] -= 1;
    deposit(&mut sim, saver, postal, 104, 1000);
    set_capital(&mut sim, postal, 49);
    assert!(borrow.validate(sim.context()).reject().is_some());
    set_capital(&mut sim, postal, 50);
    assert!(borrow.validate(sim.context()).reject().is_none());
    borrow.apply(sim.context_mut());
    assert_eq!(sim.world().get::<TermFunding>().amount, [100]);
    assert_eq!(sim.world().get::<GroupTable>().cash[postal as usize], 0);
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
    // The facility pays everything back; the coins reach the bucket at once.
    let account = Account::Facility(f);
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f as usize] += owed.balance;
    issue(&mut sim, owed.balance);
    let paid = with(&mut sim, |w, _| {
        take_repayment(w, owed, account, owed.balance)
    });
    reduce(&mut sim, row, paid);
    assert_full_reserve(&sim, "after the repayment");
    let week = Some(turn(&sim) + refs(&sim).db.config.npc_loan_term_weeks);
    let config = &sim.context().services.database.config;
    assert_eq!(eligible(sim.world(), config, postal, week, i64::MAX), 1000);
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
    let f = facility(&sim, 0);
    let borrower = Account::Facility(f);
    let owed = lend_postal(&mut sim, borrower, (1000, 100), 26);
    assert_eq!(owed.capital_part, 0);
    let row = book_npc_loan(&mut sim, f, owed);
    let paid = with(&mut sim, |w, _| {
        take_repayment(w, owed, borrower, owed.balance)
    });
    assert_eq!(paid.balance, 1100);
    reduce(&mut sim, row, paid);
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
    let bearers = with(&mut sim, |w, _| book_loss(w, lost, borrower));
    assert_eq!(principals(&sim, bucket), [540, 360]);
    let shares = [(savers[0], 60), (savers[1], 40)];
    assert_eq!(bearers.len(), 2);
    assert!(shares.iter().all(|share| bearers.contains(share)));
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
    let savers = savers(&mut sim, 3, 110);
    for (&saver, amount) in savers.iter().zip([103, 102, 102]) {
        deposit(&mut sim, saver, postal, 52, amount);
    }
    let bucket = last_bucket(&sim);
    let borrower = Account::Facility(facility(&sim, 0));
    let owed = lend_postal(&mut sim, borrower, (307, 0), 26);
    let loss = |balance| Owed {
        balance,
        capital_part: 0,
        interest: 0,
        ..owed
    };
    with(&mut sim, |w, _| book_loss(w, loss(1), borrower));
    assert_eq!(principals(&sim, bucket), [102, 102, 102]);
    with(&mut sim, |w, _| book_loss(w, loss(306), borrower));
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
    book_npc_loan(&mut sim, f, owed);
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
    assert_eq!(
        eligible(sim.world(), config, postal, Some(matures - 30), i64::MAX),
        0
    );
    // A recovery is paid on to the depositor as it comes.
    let loans = sim.world().get::<NpcLoanTable>();
    let row = loans.find(f).unwrap();
    let owed = loans.owed(row);
    let paid = with(&mut sim, |w, _| take_repayment(w, owed, borrower, 150));
    reduce(&mut sim, row, paid);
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

/// Lends the player `amount` from the postal bank as `TakeLoan` does; returns what is owed.
fn player_loan(sim: &mut Simulation, amount: i64) -> Owed {
    let c = continent(sim) as i32;
    let weeks = refs(sim).db.config.loan_term_weeks;
    let owed = lend_postal(sim, Account::Player(c), (amount, amount / 10), weeks);
    let loans = sim.context_mut().world.get_mut::<LoanTable>();
    loans.add(owed.lender.0, owed.balance, owed.balance);
    *loans.interest.last_mut().unwrap() = owed.interest;
    *loans.capital_part.last_mut().unwrap() = owed.capital_part;
    owed
}

/// The player repays `owed` in full by command.
fn repay_by_command(sim: &mut Simulation, owed: Owed) {
    let c = continent(sim);
    sim.context_mut().world.get_mut::<PlayerState>().coins[c] += owed.balance;
    issue(sim, owed.balance);
    let repay = RepayLoan {
        lender: owed.lender.0,
        amount: owed.balance,
    };
    assert_eq!(repay.validate(sim.context()), CommandResult::Ok);
    repay.apply(sim.context_mut());
}

/// Each bucket's (lent, open claims), and the player's funding rows (amount, due) in total.
fn claims(sim: &Simulation) -> (Vec<(i64, i32)>, (i64, i64)) {
    let buckets = sim.world().get::<TermBuckets>();
    let funding = sim.world().get::<TermFunding>();
    let rows = (0..buckets.count()).map(|b| (buckets.lent[b], buckets.open_claims[b]));
    let player = (0..funding.count()).filter(|&r| funding.borrower[r] < 0);
    let total = player.fold((0, 0), |(a, d), r| {
        (a + funding.amount[r], d + funding.due[r])
    });
    (rows.collect(), total)
}

#[test]
fn a_repayment_by_command_leaves_the_bank_only_its_own_coins() {
    let mut sim = build_sample(&["bank.invest_share_permille,1000"]);
    player_at_branch(&mut sim, NATION);
    only_time_deposits(&mut sim);
    let [postal, _] = banks(&sim);
    let floor = with(&mut sim, |w, c| liquidity_floor(w, c, postal));
    set_capital(&mut sim, postal, floor);
    let saver = savers(&mut sim, 1, 1000)[0];
    deposit(&mut sim, saver, postal, 104, 1000);
    let owed = player_loan(&mut sim, 400);
    assert_eq!(owed.capital_part, 0, "all of it from time deposits");
    repay_by_command(&mut sim, owed);
    let margin = owed.interest * i64::from(refs(&sim).db.config.bank_term_margin_permille) / 1000;
    assert_eq!(cash(&sim, Account::Group(postal)), floor + margin);
    let offer = with(&mut sim, |w, c| weekly_offer(w, c, postal));
    assert_eq!(offer, margin, "the depositors' coins are not offered");
    assert_eq!(claims(&sim), (vec![(0, 0)], (0, 0)));
    assert_full_reserve(&sim, "after the repayment");
    assert_conserved(&sim, "after the repayment");
}

#[test]
fn a_loan_repaid_and_taken_again_in_one_week_keeps_its_funding_apart() {
    let mut sim = build_sample(&[]);
    player_at_branch(&mut sim, NATION);
    only_time_deposits(&mut sim);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 1000)[0];
    deposit(&mut sim, saver, postal, 104, 1000);
    let first = player_loan(&mut sim, 400);
    repay_by_command(&mut sim, first);
    assert_eq!(
        claims(&sim),
        (vec![(0, 0)], (0, 0)),
        "the first loan is closed"
    );
    let second = player_loan(&mut sim, 300);
    let due = second.balance - second.capital_part;
    assert_eq!(claims(&sim), (vec![(300, 1)], (300, due)));
    repay_by_command(&mut sim, second);
    assert_eq!(claims(&sim), (vec![(0, 0)], (0, 0)));
    assert_full_reserve(&sim, "after both loans");
    assert_conserved(&sim, "after both loans");
}

#[test]
fn interest_of_a_bucket_with_all_principal_lost_goes_to_its_first_deposit() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let savers = savers(&mut sim, 2, 100);
    deposit(&mut sim, savers[0], postal, 52, 60);
    deposit(&mut sim, savers[1], postal, 52, 40);
    let bucket = last_bucket(&sim);
    let borrower = Account::Facility(facility(&sim, 0));
    let owed = lend_postal(&mut sim, borrower, (100, 0), 26);
    with(&mut sim, |w, _| book_loss(w, owed, borrower));
    assert_eq!(principals(&sim, bucket), [0, 0]);
    let world = &mut sim.context_mut().world;
    world.get_mut::<TermBuckets>().interest[bucket] += 5;
    world.get_mut::<TermBuckets>().coins[postal as usize] += 5;
    issue(&mut sim, 5);
    let before = [cash(&sim, savers[0]), cash(&sim, savers[1])];
    let matures = turn(&sim) + 52;
    with(&mut sim, |w, _| mature(w, matures));
    assert_eq!(
        [cash(&sim, savers[0]), cash(&sim, savers[1])],
        [before[0] + 5, before[1]]
    );
    assert_eq!(sim.world().get::<TermBuckets>().coins[postal as usize], 0);
    assert_full_reserve(&sim, "after maturity");
    assert_conserved(&sim, "after maturity");
}

/// A change that breaks a loaded world.
type Spoil = fn(&mut WorldState);

/// A world with a time deposit, a loan it funds, fund units, a fund's venture shares and margin
/// debt, saved after `spoil`; whether the load refuses it.
fn refused_after(spoil: impl FnOnce(&mut WorldState)) -> bool {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let savers = savers(&mut sim, 2, 1000);
    deposit(&mut sim, savers[0], postal, 52, 1000);
    let f = facility(&sim, 0);
    let owed = lend_postal(&mut sim, Account::Facility(f), (400, 40), 26);
    book_npc_loan(&mut sim, f, owed);
    let fund = sim.world().get::<FundTable>().of_bank(postal).unwrap();
    with(&mut sim, |w, _| subscribe(w, fund, savers[1], 500));
    let world = &mut sim.context_mut().world;
    let ventures = world.get_mut::<FundVentureShares>();
    ventures.fund.push(fund as i32);
    ventures.venture.push(0);
    ventures.shares.push(1);
    let markets = world.get_mut::<AssetMarkets>();
    markets.debt[0] = 10;
    markets.debt_by_bank[0] = [6, 4];
    spoil(world);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    fes_sim::Simulation::load(db, map, &sim.save()).is_err()
}

#[test]
fn a_save_whose_deposits_funds_or_margin_debt_do_not_add_up_is_refused() {
    assert!(!refused_after(|_| ()), "the whole world loads");
    let spoils: [(&str, Spoil); 14] = [
        ("bucket bank", |w| w.get_mut::<TermBuckets>().bank[0] = 9999),
        ("negative idle", |w| w.get_mut::<TermBuckets>().idle[0] = -1),
        ("history length", |w| {
            w.get_mut::<TermBuckets>().history.pop();
        }),
        ("history_at", |w| w.get_mut::<TermBuckets>().history_at = 13),
        ("BankTerm coins", |w| {
            let bank = w.get::<TermBuckets>().bank[0] as usize;
            w.get_mut::<TermBuckets>().coins[bank] += 1;
        }),
        ("deposit bucket", |w| {
            w.get_mut::<TermDeposits>().bucket[0] = 7
        }),
        ("deposit principal", |w| {
            w.get_mut::<TermDeposits>().principal[0] += 1
        }),
        ("funding amount", |w| {
            w.get_mut::<TermFunding>().amount[0] += 1
        }),
        ("open claims", |w| {
            w.get_mut::<TermBuckets>().open_claims[0] += 1
        }),
        ("fund bank", |w| w.get_mut::<FundTable>().bank[0] = 9999),
        ("fund units", |w| w.get_mut::<FundUnits>().units[0] += 1),
        ("fund index", |w| w.get_mut::<FundUnits>().fund[0] = 99),
        ("venture index", |w| {
            *w.get_mut::<FundVentureShares>().venture.last_mut().unwrap() = 9999;
        }),
        ("margin debt", |w| {
            w.get_mut::<AssetMarkets>().debt_by_bank[0][0] += 1
        }),
    ];
    for (name, spoil) in spoils {
        assert!(refused_after(spoil), "{name}");
    }
}

/// The principal a loan still owes its buckets, over its funding rows.
fn funded_principal(sim: &Simulation, bank: i32, f: i32) -> i64 {
    let funding = sim.world().get::<TermFunding>();
    let of_loan = |r: &usize| funding.bank[*r] == bank && funding.borrower[*r] == f;
    let rows = (0..funding.amount.len()).filter(of_loan);
    rows.map(|r| funding.amount[r]).sum()
}

#[test]
fn a_part_payment_is_split_alike_for_the_loan_and_its_buckets() {
    let mut sim = build_sample(&[]);
    only_time_deposits(&mut sim);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 100)[0];
    deposit(&mut sim, saver, postal, 52, 100);
    let bucket = last_bucket(&sim);
    let f = facility(&sim, 0);
    let borrower = Account::Facility(f);
    let owed = lend_postal(&mut sim, borrower, (100, 10), 26);
    assert_eq!((owed.balance, owed.capital_part), (110, 0));
    let row = book_npc_loan(&mut sim, f, owed);
    let paid = with(&mut sim, |w, _| take_repayment(w, owed, borrower, 1));
    assert_eq!(
        (paid.balance, paid.interest),
        (1, 0),
        "one coin of principal"
    );
    reduce(&mut sim, row, paid);
    let left = sim.world().get::<NpcLoanTable>().owed(row);
    assert_eq!(left.balance - left.interest, 99);
    assert_eq!(funded_principal(&sim, postal, f), 99);
    let buckets = sim.world().get::<TermBuckets>();
    assert_eq!((buckets.lent[bucket], buckets.idle[bucket]), (99, 1));
    // Written off, the depositors lose the 99 the loan still owed and the bank's capital nothing.
    let accruals = sim.world().journal.accruals().len();
    with(&mut sim, |w, _| book_loss(w, left, borrower));
    assert_eq!(principals(&sim, bucket), [1]);
    let booked = &sim.world().journal.accruals()[accruals..];
    let by = |payer| -> i64 {
        let of_payer = booked.iter().filter(|a| a.payer == payer);
        of_payer.map(|a| a.amount).sum()
    };
    assert_eq!(by(Account::BankTerm(postal)), 99);
    assert_eq!(by(Account::Group(postal)), 0);
    assert!(booked.iter().all(|a| a.amount >= 0), "{booked:?}");
    assert_full_reserve(&sim, "after the loss");
}

#[test]
fn part_payments_never_leave_a_bucket_more_principal_than_the_loan() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    set_capital(&mut sim, postal, 1);
    let saver = savers(&mut sim, 1, 199)[0];
    deposit(&mut sim, saver, postal, 52, 199);
    let f = facility(&sim, 0);
    let borrower = Account::Facility(f);
    let lender = LenderId::bank(postal);
    let week = Some(turn(&sim) + 26);
    let owed = with(&mut sim, |w, c| {
        pay_out_loan(w, c, lender, borrower, (200, 20), week)
    });
    let row = book_npc_loan(&mut sim, f, owed);
    for pay in [1, 30, 7, 1, 13] {
        let owed = sim.world().get::<NpcLoanTable>().owed(row);
        let paid = with(&mut sim, |w, _| take_repayment(w, owed, borrower, pay));
        reduce(&mut sim, row, paid);
        let left = sim.world().get::<NpcLoanTable>().owed(row);
        let principal = left.balance - left.interest;
        assert!(
            funded_principal(&sim, postal, f) <= principal,
            "after {pay}"
        );
    }
    let left = sim.world().get::<NpcLoanTable>().owed(row);
    let accruals = sim.world().journal.accruals().len();
    with(&mut sim, |w, _| book_loss(w, left, borrower));
    let booked = &sim.world().journal.accruals()[accruals..];
    assert!(booked.iter().all(|a| a.amount >= 0), "{booked:?}");
    let lost: i64 = booked.iter().map(|a| a.amount).sum();
    assert_eq!(lost, left.balance - left.interest);
    assert_full_reserve(&sim, "after the loss");
}
