//! The king's three ways to fill the treasury and what the state owes for it (dispositions design
//! G10 to G13).
use crate::common::bank_kit::{cash, issue, refs, with};
use crate::common::fiscal::*;
use crate::common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_save::read_save_borrowed;
use fes_sim::agents::credit_system::{state_debt, state_service_due, state_spread, BondRate};
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::finance_system::base_rate;
use fes_sim::agents::investing::crown_holder;
use fes_sim::agents::local_rule::{keep, LocalRule};
use fes_sim::agents::private_banks::fund::{chosen_fund, subscribe, units_held};
use fes_sim::agents::{AssetMarkets, BankState, BondTable, NobleState};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::state_loans::{owed, StateLoan};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::{SimError, Simulation};

const IMPROVER: u8 = 0;
const EXTRACTOR: u8 = 1;
const MATCHER: u8 = 2;
const CROWN: Account = Account::CrownPurse(0);
const COINS: i64 = 52_000_000;

fn king(sim: &Simulation) -> i32 {
    let r = refs(sim);
    r.banks.nation_node(r.nodes, 0)
}

fn house(sim: &Simulation) -> Account {
    Account::Noble(king(sim))
}

/// A world in which nothing runs but the close of the week, under a king of this type whose house
/// has an empty purse.
fn under(kind: u8) -> Simulation {
    let mut sim = world_of_systems(&[], &[]);
    let node = king(&sim) as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<Dispositions>().ruling[node] = kind;
    fill_house(&mut sim, 0);
    sim
}

/// Leaves `coins` in the royal house's purse, the change counted as issued.
fn fill_house(sim: &mut Simulation, coins: i64) {
    let had = cash(sim, house(sim));
    let node = king(sim) as usize;
    let world = &mut sim.context_mut().world;
    world.get_mut::<NobleState>().cash[node] = coins;
    issue(sim, coins - had);
}

fn rule(sim: &Simulation) -> &LocalRule {
    sim.world().get::<LocalRule>()
}

fn rule_mut(sim: &mut Simulation) -> &mut LocalRule {
    sim.context_mut().world.get_mut::<LocalRule>()
}

fn loan(lender: Account, principal: i64, interest: i64) -> StateLoan {
    StateLoan {
        nation: 0,
        lender,
        principal,
        interest,
        bears_interest: true,
        asked: false,
    }
}

fn weekly(sim: &Simulation, principal: i64) -> i64 {
    let config = &sim.context().services.database.config;
    BondRate::of(sim.world(), config, !0).weekly(principal)
}

/// What the wallet paid the king's two purses in the last turn: interest, principal.
fn repaid(sim: &Simulation) -> (i64, i64) {
    let records = turn_records(sim);
    let sum = |kind| {
        let paid = records
            .iter()
            .filter(|r| (r.payer, r.kind) == (wallet(0), kind));
        paid.map(|r| r.amount).sum()
    };
    (sum(TransferKind::Interest), sum(TransferKind::CrownLoan))
}

#[test]
fn the_kings_type_sets_the_form() {
    for kind in [IMPROVER, EXTRACTOR, MATCHER] {
        let mut sim = under(kind);
        fill_purse(&mut sim, 0, 5_000);
        set_short(&mut sim, 0, 1_000);
        sim.step().unwrap();
        let form = if kind == IMPROVER {
            TransferKind::CrownGrant
        } else {
            TransferKind::CrownLoan
        };
        let records = turn_records(&sim);
        let given: Vec<_> = records.iter().filter(|r| r.payer == CROWN).collect();
        assert_eq!(given.len(), 1, "type {kind}");
        assert_eq!(
            (given[0].payee, given[0].amount, given[0].kind),
            (wallet(0), 1_000, form)
        );
        let bears_interest = kind == EXTRACTOR;
        let row = StateLoan {
            bears_interest,
            ..loan(CROWN, 1_000, 0)
        };
        let rows = if kind == IMPROVER { vec![] } else { vec![row] };
        assert_eq!(rule(&sim).loans, rows, "type {kind}");
        if kind != IMPROVER {
            rule_mut(&mut sim).loans[0].principal = COINS;
            let week = weekly(&sim, COINS);
            assert!(week > 0);
            sim.step().unwrap();
            let interest = if bears_interest { week } else { 0 };
            assert_eq!(rule(&sim).loans[0].interest, interest);
        }
    }
}

#[test]
fn the_treasury_gets_the_same_coins_from_every_king() {
    for (purse, spare, given) in [(5_000, 0, 1_000), (300, 200, 500), (300, 900, 1_000)] {
        for kind in [IMPROVER, EXTRACTOR, MATCHER] {
            let mut sim = under(kind);
            let kept = house_keep(&sim);
            fill_house(&mut sim, kept + spare);
            fill_purse(&mut sim, 0, purse);
            set_short(&mut sim, 0, 1_000);
            sim.step().unwrap();
            let from_purse = purse.min(1_000);
            assert_eq!(raw_excess_of(&sim, 0), given - 1_000, "type {kind}");
            assert_eq!(crown_of(&sim, 0), purse - from_purse);
            assert_eq!(cash(&sim, house(&sim)), kept + spare - (given - from_purse));
            assert_eq!(fiscal(&sim).crown_granted[0], from_purse);
            assert_eq!(rule(&sim).short_after_king[0], 1_000 - given);
        }
    }
}

fn house_keep(sim: &Simulation) -> i64 {
    let config = &sim.context().services.database.config;
    keep(sim.world(), config, king(sim))
}

#[test]
fn the_second_purse_gives_only_above_its_keep() {
    let mut sim = under(EXTRACTOR);
    let kept = house_keep(&sim);
    assert!(kept > 0);
    fill_house(&mut sim, kept);
    set_short(&mut sim, 0, 1_000);
    sim.step().unwrap();
    assert!(rule(&sim).loans.is_empty());
    assert_eq!(rule(&sim).short_after_king[0], 1_000);
    fill_house(&mut sim, kept + 400);
    fill_purse(&mut sim, 0, 300);
    sim.step().unwrap();
    let rows = [loan(CROWN, 300, 0), loan(house(&sim), 400, 0)];
    assert_eq!(rule(&sim).loans, rows);
    assert_eq!(cash(&sim, house(&sim)), kept);
    assert_eq!(rule(&sim).short_after_king[0], 300);
    pay_wallet(&mut sim, 0, 300, TransferKind::InternalFunding);
    sim.step().unwrap();
    assert_eq!(rule(&sim).short_after_king[0], 0);
    let r = refs(&sim);
    assert_eq!(owed(sim.world(), r.nodes, r.banks, 0), (700, 0));
}

#[test]
fn what_the_royal_house_has_set_aside_is_not_given() {
    let mut sim = under(MATCHER);
    let king = king(&sim) as usize;
    let kept = house_keep(&sim);
    fill_house(&mut sim, kept + 400);
    rule_mut(&mut sim).set_aside[king] = 250;
    set_short(&mut sim, 0, 1_000);
    sim.step().unwrap();
    assert_eq!(cash(&sim, house(&sim)), kept + 250);
    assert_eq!(rule(&sim).short_after_king[0], 850);
}

#[test]
fn the_crown_sells_its_savings_before_its_house_gives() {
    let mut sim = under(MATCHER);
    let kept = house_keep(&sim);
    fill_house(&mut sim, kept + 1_000_000);
    fill_purse(&mut sim, 0, 10_000);
    let units = with(&mut sim, |world, config| {
        let fund = chosen_fund(world, config, 0).unwrap();
        (fund, subscribe(world, fund, CROWN, 10_000))
    });
    assert!(units.1 > 10);
    set_short(&mut sim, 0, 1_000);
    sim.step().unwrap();
    assert_eq!(rule(&sim).loans[0].lender, CROWN);
    let left = units_held(sim.world(), units.0, CROWN);
    assert!(0 < left && left < units.1, "{left} of {units:?}");
    assert_eq!(rule(&sim).loans.len(), 1);
    assert_eq!(
        (raw_excess_of(&sim, 0), fiscal(&sim).crown_received[0]),
        (0, 10_000)
    );
    let c = continent_of(&sim, 0);
    let flow = |sim: &Simulation| sim.world().get::<AssetMarkets>().invest_flow[c];
    assert!(flow(&sim) < 0, "the next market week sees the sale");
    let back = load(&sim, |_| {}).unwrap();
    assert_eq!(flow(&back), flow(&sim));
}

#[test]
fn the_crown_sells_its_bonds_too() {
    let mut sim = under(IMPROVER);
    let company = match crate::common::bank_kit::savers(&mut sim, 3, 10_000_000)[0] {
        Account::Group(group) => group,
        other => panic!("{other:?}"),
    };
    let world = &mut sim.context_mut().world;
    let bonds = world.get_mut::<BondTable>();
    bonds.add(company, crown_holder(0), 1_000_000);
    set_short(&mut sim, 0, 50_000);
    sim.step().unwrap();
    let records = turn_records(&sim);
    let sold = records
        .iter()
        .filter(|r| (r.payee, r.kind) == (CROWN, TransferKind::BondSale));
    assert!(sold.map(|r| r.amount).sum::<i64>() >= 50_000);
    assert_eq!(grants(&records, 0), [50_000]);
    assert_eq!(fiscal(&sim).crown_received[0], 0);
}

#[test]
fn thirteen_good_weeks_then_half_the_excess() {
    let mut sim = under(EXTRACTOR);
    rule_mut(&mut sim).loans = vec![loan(CROWN, 1_000, 50)];
    set_short(&mut sim, 0, -400);
    for week in 1..=12 {
        sim.step().unwrap();
        assert_eq!((rule(&sim).stable_weeks[0], repaid(&sim)), (week, (0, 0)));
    }
    sim.step().unwrap();
    assert_eq!(repaid(&sim), (50, 150));
    assert_eq!(rule(&sim).loans, [loan(CROWN, 850, 0)]);
    assert_eq!((raw_excess_of(&sim, 0), crown_of(&sim, 0)), (200, 200));
    assert_eq!(
        fiscal(&sim).crown_received[0],
        50,
        "the principal is no income"
    );
    sim.step().unwrap();
    assert_eq!(repaid(&sim), (0, 100));
    set_short(&mut sim, 0, -10_000);
    sim.step().unwrap();
    assert_eq!(repaid(&sim), (0, 750));
    assert!(rule(&sim).loans.is_empty());
}

#[test]
fn a_bad_week_starts_the_count_again() {
    let mut sim = under(MATCHER);
    let free = StateLoan {
        bears_interest: false,
        ..loan(CROWN, 1_000, 0)
    };
    rule_mut(&mut sim).loans = vec![free];
    rule_mut(&mut sim).stable_weeks[0] = 12;
    fill_purse(&mut sim, 0, 1);
    set_short(&mut sim, 0, 1);
    sim.step().unwrap();
    assert_eq!(raw_excess_of(&sim, 0), 0, "the king made it good");
    assert_eq!(rule(&sim).stable_weeks[0], 0);
    set_short(&mut sim, 0, -400);
    for _ in 0..12 {
        sim.step().unwrap();
        assert_eq!(repaid(&sim), (0, 0));
    }
    sim.step().unwrap();
    assert_eq!(repaid(&sim), (0, 200));
}

#[test]
fn a_held_nation_repays_nothing_and_nothing_is_late() {
    let world = |owes: bool| {
        let mut sim = under(EXTRACTOR);
        push_player_state_bond(&mut sim, 0, 10_400_000);
        let row = state_row_indices(&sim, 0)[0];
        sim.context_mut().world.get_mut::<BondTable>().overdue[row] = 30_000;
        fiscal_mut(&mut sim).arrears[0] = 30_000;
        if owes {
            rule_mut(&mut sim).loans = vec![loan(CROWN, COINS, 0)];
        }
        rule_mut(&mut sim).stable_weeks[0] = 20;
        set_short(&mut sim, 0, -100_000);
        sim.step().unwrap();
        sim
    };
    let (mut sim, plain) = (world(true), world(false));
    assert_eq!((rule(&sim).stable_weeks[0], repaid(&sim)), (0, (0, 0)));
    let interest = weekly(&sim, COINS);
    assert_eq!(rule(&sim).loans, [loan(CROWN, COINS, interest)]);
    assert_eq!(differing(&sim, &plain), ["agents.local_rule"]);
    fiscal_mut(&mut sim).arrears[0] = 0;
    let row = state_row_indices(&sim, 0)[0];
    let world = &mut sim.context_mut().world;
    world.get_mut::<BondTable>().overdue[row] = 0;
    world.get_mut::<BankState>().debt_hold[0] = true;
    sim.step().unwrap();
    assert_eq!((rule(&sim).stable_weeks[0], repaid(&sim)), (0, (0, 0)));
}

/// The save sections in which two worlds differ.
pub fn differing(a: &Simulation, b: &Simulation) -> Vec<String> {
    let (a, b) = (a.save(), b.save());
    let (_, a) = read_save_borrowed(&a).unwrap();
    let (_, b) = read_save_borrowed(&b).unwrap();
    assert_eq!(a.len(), b.len());
    let pairs = a.iter().zip(&b).filter(|(a, b)| a != b);
    pairs.map(|(a, _)| a.key.clone()).collect()
}

#[test]
fn the_money_rules_do_not_see_the_debt() {
    let year = |principal: i64| {
        // It is never stable for long enough, so nothing is paid back and no coin moves by it.
        let mut sim = build_sample(&["crown.stable_weeks,1000"]);
        push_player_state_bond(&mut sim, 0, 10_400_000);
        if principal > 0 {
            rule_mut(&mut sim).loans = vec![loan(CROWN, principal, 0)];
        }
        for _ in 0..54 {
            sim.step().unwrap();
        }
        sim
    };
    let (free, owing) = (year(0), year(1_000_000));
    assert!(rule(&owing).loans[0].interest > 0);
    assert_eq!(differing(&free, &owing), ["agents.local_rule"]);
    assert_eq!(money_figures(&free, 0), money_figures(&owing, 0));
}

/// What the rules of money, credit and default read or set for a nation, in one text.
pub fn money_figures(sim: &Simulation, nation: usize) -> String {
    let (world, config) = (sim.world(), &sim.context().services.database.config);
    let limits = [
        cap_of(sim, nation),
        player_room(sim, nation),
        state_debt(world, nation as i32),
    ];
    let bonds = (
        state_service_due(world, config, nation as i32, &[]),
        state_spread(world, config, nation),
        fiscal(sim).published[nation].debt_ratio,
    );
    let rates = (base_rate(config), weekly(sim, COINS));
    let credibility = world.get::<Credibility>();
    format!("{limits:?} {bonds:?} {rates:?} {credibility:?}")
}

#[test]
fn coins_are_conserved_and_the_ledger_loads_again() {
    let mut sim = build_sample(&["crown.stable_weeks,2"]);
    for (nation, kind) in (0..fiscal(&sim).nation_count()).zip([EXTRACTOR, MATCHER].repeat(8)) {
        let node = refs(&sim)
            .banks
            .nation_node(refs(&sim).nodes, nation as i32);
        let types = sim.context_mut().world.get_mut::<Dispositions>();
        types.ruling[node as usize] = kind;
        fill_purse(&mut sim, nation, 40_000);
    }
    let (mut lent, mut repaid) = (0, 0);
    for week in 0..26 {
        for nation in 0..fiscal(&sim).nation_count() {
            match week {
                0..=3 => drop(drain_wallet(&mut sim, nation)),
                6 => set_short(&mut sim, nation, -10_000_000),
                _ => {}
            }
        }
        sim.step().unwrap();
        assert_conserved(&sim, &format!("week {week}"));
        let records = turn_records(&sim);
        let loans = records.iter().filter(|r| r.kind == TransferKind::CrownLoan);
        let (back, out): (Vec<&Record>, Vec<&Record>) =
            loans.partition(|r| matches!(r.payer, Account::BankReserve(_)));
        repaid += back.iter().map(|r| r.amount).sum::<i64>();
        lent += out.iter().map(|r| r.amount).sum::<i64>();
        if week == 3 {
            assert!(!rule(&sim).loans.is_empty());
            assert_saved_and_loaded(&sim);
        }
    }
    let left: i64 = rule(&sim).loans.iter().map(|loan| loan.principal).sum();
    assert!(repaid > 0);
    assert_eq!(lent - repaid, left);
}

fn load(sim: &Simulation, spoil: impl Fn(&mut LocalRule)) -> Result<Simulation, SimError> {
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut sim = Simulation::load(db, map, &sim.save())?;
    spoil(rule_mut(&mut sim));
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, &sim.save())
}

#[test]
fn a_save_with_a_loan_there_cannot_be_is_refused() {
    let mut sim = under(EXTRACTOR);
    let good = loan(CROWN, 1_000, 5);
    rule_mut(&mut sim).loans = vec![good.clone()];
    let back = load(&sim, |_| {}).unwrap();
    assert_eq!(rule(&back), rule(&sim));
    let nations = fiscal(&sim).nation_count() as i32;
    let bad = |change: fn(&mut StateLoan, i32)| {
        let mut row = good.clone();
        change(&mut row, nations);
        vec![row]
    };
    for (i, rows) in [
        bad(|l, _| l.principal = -1),
        bad(|l, _| l.interest = -1),
        bad(|l, _| (l.principal, l.interest) = (0, 0)),
        bad(|l, _| l.principal = i64::MAX),
        bad(|l, _| l.bears_interest = false),
        bad(|l, nations| (l.nation, l.lender) = (nations, Account::CrownPurse(nations))),
        bad(|l, _| l.lender = Account::CrownPurse(1)),
        bad(|l, _| l.lender = Account::Noble(1 << 20)),
        bad(|l, _| l.lender = Account::Group(0)),
        vec![good.clone(), good.clone()],
    ]
    .into_iter()
    .enumerate()
    {
        let refused = load(&sim, |rule| rule.loans.clone_from(&rows)).is_err();
        assert!(refused, "row {i}: {rows:?}");
    }
    for (stable, short) in [(-1, 0), (0, -1)] {
        let refused = load(&sim, |rule| {
            (rule.stable_weeks[0], rule.short_after_king[0]) = (stable, short);
        });
        assert!(refused.is_err());
    }
}
