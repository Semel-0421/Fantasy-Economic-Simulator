//! Events the measurement reads (Plan 4a Task 12 Step 2): a recapitalisation, a loss of principal
//! with who bears it, and a fund redemption that could not be paid in full.
use crate::common;

use common::bank_kit::*;
use common::banks::player_at_branch;
use common::fiscal::without_spare_coins;
use common::{assert_conserved, build_sample};
use fes_sim::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use fes_sim::agents::private_banks::fund::{
    fund_holder, subscribe, units_held, FundRedemptionShort, FundTable,
};
use fes_sim::agents::private_banks::lender::{
    book_loss, pay_out_loan, publish_write_offs, LenderId, LoanWrittenOff, Owed, BEARER_BANK,
    BEARER_DEPOSITORS, BEARER_NATIONAL,
};
use fes_sim::agents::private_banks::resolution::BankRecapitalised;
use fes_sim::agents::private_banks::shares::BankShareTable;
use fes_sim::agents::private_banks::term::open_deposit;
use fes_sim::agents::share_capital::{ShareChange, ShareCountChanged};
use fes_sim::agents::share_income::{Holding, ShareIncome};
use fes_sim::agents::{BondTable, PlayerState};
use fes_sim::commands::private_bank::RedeemFundUnits;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::Account;
use fes_sim::{Command, CommandResult, SimEventRecord, Simulation};

/// Every event of type `T` published this turn so far.
fn published<T: Copy + 'static>(sim: &mut Simulation) -> Vec<T> {
    let ctx = sim.context_mut();
    ctx.dispatch_events().expect("events");
    let log = ctx.events.turn_log().iter();
    log.filter_map(|e| (**e).as_any().downcast_ref::<T>().copied())
        .collect()
}

fn capital(sim: &Simulation, bank: i32) -> i64 {
    cash(sim, Account::Group(bank))
}

#[test]
fn a_recapitalisation_is_an_event_of_its_own() {
    let mut sim = build_sample(&["bank.resolution_weeks,1000"]);
    let [_, trade] = banks(&sim);
    fill_funds(&mut sim, 10_000_000);
    desk(&mut sim, |d| {
        d.issue_shares(trade, 100, fes_core::Fx::from_int(50))
    });
    assert!(
        published::<BankRecapitalised>(&mut sim).is_empty(),
        "a paid issue is not one"
    );
    let issues = published::<ShareCountChanged>(&mut sim).len();
    assert_eq!(issues, 1);

    set_capital(&mut sim, trade, 0);
    let world = &mut sim.context_mut().world;
    let shares = world.get_mut::<BankShareTable>();
    shares.add(trade, households_holder(NATION as i32), -5);
    shares.add(trade, PLAYER_HOLDER, 5);
    world
        .get_mut::<ShareIncome>()
        .opened(Holding::Bank(trade), 300);
    let before = capital(&sim, trade);
    desk(&mut sim, |d| d.recapitalise(trade));
    // The player's cancelled shares are a loss of the year (DEC-152).
    assert_eq!(sim.world().get::<ShareIncome>().year_income[NATION], -300);
    let events = published::<BankRecapitalised>(&mut sim);
    assert_eq!(events.len(), 1);
    let e = events[0];
    assert_eq!(
        (e.bank, e.nation, e.turn),
        (trade, NATION as i32, turn(&sim))
    );
    assert!(e.anew, "without book capital the bank is founded anew");
    assert_eq!(e.coins, capital(&sim, trade) - before);
    assert!(e.coins > 0 && e.shares > 0);
    // The share count changes are still told: the shares written off, then the paid issue.
    let changes = published::<ShareCountChanged>(&mut sim);
    let kinds: Vec<u8> = changes[issues..].iter().map(|c| c.change).collect();
    assert_eq!(
        kinds,
        [ShareChange::WriteOff as u8, ShareChange::PaidIssue as u8]
    );
    assert_eq!(changes.last().unwrap().count, e.shares);
    assert_conserved(&sim, "after recapitalisation");
}

#[test]
fn a_bank_with_book_capital_is_recapitalised_by_an_issue() {
    let mut sim = build_sample(&["bank.resolution_weeks,1000"]);
    let [_, trade] = banks(&sim);
    fill_funds(&mut sim, 10_000_000);
    let half = capital(&sim, trade) / 2;
    set_capital(&mut sim, trade, half);
    desk(&mut sim, |d| d.recapitalise(trade));
    let events = published::<BankRecapitalised>(&mut sim);
    assert_eq!(events.len(), 1);
    assert!(!events[0].anew);
    assert_eq!(events[0].coins, capital(&sim, trade) - half);
    assert!(events[0].coins > 0);
}

/// A debt of `principal` and `interest`, all of it lent from the lender's own money.
fn own_money(lender: LenderId, principal: i64, interest: i64) -> Owed {
    Owed {
        lender,
        borrower: 0,
        balance: principal + interest,
        capital_part: principal + interest,
        interest,
    }
}

#[test]
fn a_loss_names_who_bears_it() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let borrower = Account::Facility(facility(&sim, 0));
    let saver = savers(&mut sim, 1, 1_000)[0];
    let week = Some(turn(&sim) + 26);
    let lost = with(&mut sim, |w, c| {
        assert_eq!(open_deposit(w, c, saver, postal, 52, 1_000), 1_000);
        let lender = LenderId::bank(postal);
        let owed = pay_out_loan(w, c, lender, borrower, (1_000, 0), week);
        assert_eq!(owed.capital_part, 0, "lent from the time deposit");
        Owed {
            balance: 100,
            interest: 0,
            ..owed
        }
    });
    with(&mut sim, |w, _| {
        book_loss(w, lost, borrower);
        book_loss(
            w,
            own_money(LenderId::national(NATION as i32), 70, 5),
            borrower,
        );
        book_loss(w, own_money(LenderId::bank(trade), 200, 20), borrower);
        book_loss(w, own_money(LenderId::bank(trade), 50, 0), borrower);
    });
    publish_write_offs(sim.context_mut());
    let mut events = published::<LoanWrittenOff>(&mut sim);
    events.sort_by_key(|e| e.bearer);
    let seen: Vec<_> = events
        .iter()
        .map(|e| (e.bearer, e.nation, e.bank, e.amount))
        .collect();
    let nation = NATION as i32;
    assert_eq!(
        seen,
        [
            (BEARER_NATIONAL, nation, -1, 70),
            (BEARER_BANK, nation, trade, 250),
            (BEARER_DEPOSITORS, nation, postal, 100),
        ],
        "one event a bearer and bank, interest never counted"
    );
    assert!(events.iter().all(|e| e.turn == turn(&sim)));
}

#[test]
fn losses_of_the_week_are_told_when_the_turn_ends() {
    let mut sim = build_sample(&[]);
    let [_, trade] = banks(&sim);
    let borrower = Account::Facility(facility(&sim, 0));
    with(&mut sim, |w, _| {
        book_loss(w, own_money(LenderId::bank(trade), 300, 0), borrower);
    });
    let report = sim.step().expect("step");
    let told = |report: &fes_sim::TurnReport| -> i64 {
        let of_trade = report.events.iter().filter_map(|e| match e {
            SimEventRecord::LoanWrittenOff(e) if e.bank == trade => Some(e.amount),
            _ => None,
        });
        of_trade.sum()
    };
    assert_eq!(told(&report), 300);
    // Told once: the next week has no loss of its own.
    let report = sim.step().expect("step");
    assert_eq!(told(&report), 0);
}

/// The player holds units of the postal fund worth 500 and the fund has 100 coins left: the rest
/// is in a bond of the nation.
fn thin_fund(sim: &mut Simulation) -> (i32, i64) {
    player_at_branch(sim, NATION);
    let [postal, _] = banks(sim);
    let c = continent(sim);
    let fund = sim.world().get::<FundTable>().of_bank(postal).unwrap();
    sim.context_mut().world.get_mut::<PlayerState>().coins[c] += 500;
    issue(sim, 500);
    let purse = Account::Player(c as i32);
    let units = with(sim, |w, _| subscribe(w, fund, purse, 500));
    let world = &mut sim.context_mut().world;
    world.get_mut::<FundTable>().coins[postal as usize] -= 400;
    world
        .get_mut::<BondTable>()
        .add(!(NATION as i32), fund_holder(postal), 400);
    issue(sim, -400);
    (postal, units)
}

#[test]
fn a_redemption_the_fund_cannot_pay_in_full_is_told() {
    let mut sim = build_sample(&[]);
    without_spare_coins(&mut sim, NATION);
    let (postal, units) = thin_fund(&mut sim);
    let fund = sim.world().get::<FundTable>().of_bank(postal).unwrap();
    let purse = Account::Player(continent(&sim) as i32);
    let back = RedeemFundUnits {
        bank: postal,
        units,
    };
    assert_eq!(back.validate(sim.context()), CommandResult::Ok);
    back.apply(sim.context_mut());
    let left = units_held(sim.world(), fund, purse);
    let events = published::<FundRedemptionShort>(&mut sim);
    assert!(left > 0, "the fund had 100 coins for units worth 500");
    assert_eq!(events.len(), 1);
    let e = events[0];
    assert_eq!((e.bank, e.households), (postal, false));
    assert_eq!((e.units_asked, e.units_paid), (units, units - left));
    assert!(e.units_paid < e.units_asked);
    assert_conserved(&sim, "after the redemption");
}

#[test]
fn a_redemption_paid_in_full_tells_nothing() {
    let mut sim = build_sample(&[]);
    let (postal, units) = thin_fund(&mut sim);
    let back = RedeemFundUnits {
        bank: postal,
        units: units / 10,
    };
    back.apply(sim.context_mut());
    assert!(published::<FundRedemptionShort>(&mut sim).is_empty());
}

#[test]
fn households_short_of_coins_are_told_once_a_fund_and_week() {
    let mut sim = build_sample(&[]);
    without_spare_coins(&mut sim, NATION);
    let [postal, trade] = banks(&sim);
    let world = sim.world();
    let people = &world.get::<fes_sim::economy::HouseholdState>().population;
    let of_nation = &world.get::<fes_sim::agents::PurseState>().nation_nodes[NATION];
    let nodes: Vec<i32> = of_nation
        .iter()
        .copied()
        .filter(|&n| people[n as usize] > 0)
        .take(2)
        .collect();
    assert_eq!(nodes.len(), 2, "two peopled nodes");
    let funds = [postal, trade].map(|b| world.get::<FundTable>().of_bank(b).unwrap());
    // Two nodes hold units of both funds, and both funds have all their coins in bonds.
    for &node in &nodes {
        let holder = Account::Households(node);
        sim.context_mut().world.get_mut::<HouseholdCash>().cash[node as usize] += 2_000;
        issue(&mut sim, 2_000);
        for fund in funds {
            with(&mut sim, |w, _| subscribe(w, fund, holder, 1_000));
        }
    }
    for bank in [postal, trade] {
        let world = &mut sim.context_mut().world;
        let coins = std::mem::take(&mut world.get_mut::<FundTable>().coins[bank as usize]);
        let bonds = world.get_mut::<BondTable>();
        bonds.add(!(NATION as i32), fund_holder(bank), coins);
        issue(&mut sim, -coins);
    }
    // The holders have no cash left, so they redeem.
    for &node in &nodes {
        let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
        let had = std::mem::take(&mut cash.cash[node as usize]);
        issue(&mut sim, -had);
    }
    let report = sim.step().expect("step");
    let short: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::FundRedemptionShort(e) => Some(*e),
            _ => None,
        })
        .collect();
    assert!(!short.is_empty(), "the funds could not pay");
    let mut keys: Vec<i32> = short.iter().map(|e| e.bank).collect();
    keys.dedup();
    assert_eq!(keys.len(), short.len(), "one event a fund");
    for e in &short {
        assert!(e.households && e.units_paid < e.units_asked, "{e:?}");
    }
}
