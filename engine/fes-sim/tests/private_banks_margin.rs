//! Households' margin credit from the private banks' capital (Plan 4a Task 4, rules L3 and L4).
use crate::common;

use common::bank_kit::*;
use common::banks::assert_full_reserve;
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_sim::agents::asset_markets::AssetMarketSystem;
use fes_sim::agents::private_banks::lender::{lendable, loan_rate, LenderId};
use fes_sim::agents::private_banks::term::{eligible, open_deposit, split};
use fes_sim::agents::AssetMarkets;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};

fn records(sim: &Simulation) -> Vec<Record> {
    sim.world().journal.records().to_vec()
}

fn received(sim: &Simulation, payee: Account, kind: TransferKind) -> i64 {
    let households = |a: Account| matches!(a, Account::Households(_));
    records(sim)
        .iter()
        .filter(|r| r.payee == payee && r.kind == kind && households(r.payer))
        .map(|r| r.amount)
        .sum()
}

/// The land book and the property market of the nation's most populous node, with every other
/// book's debt gone.
fn only_market(sim: &mut Simulation, debt: [i64; 2]) -> (usize, usize, i32) {
    let r = refs(sim);
    let population = &sim
        .world()
        .get::<fes_sim::economy::HouseholdState>()
        .population;
    let node = (0..r.nodes.count() as i32)
        .filter(|&n| r.banks.nation_of(r.nodes, n) == NATION as i32)
        .max_by_key(|&n| (population[n as usize], -n))
        .expect("a node in the nation");
    let (book, m) = {
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = sim.world().get::<AssetMarkets>();
        (
            markets.land_book(nodes, node as usize),
            markets.property(nodes, node as usize),
        )
    };
    let markets = sim.context_mut().world.get_mut::<AssetMarkets>();
    markets.debt.fill(0);
    markets.debt_by_bank.fill([0; 2]);
    markets.debt[book] = debt[0] + debt[1];
    markets.debt_by_bank[book] = debt;
    (book, m, node)
}

fn market_step(sim: &mut Simulation) {
    AssetMarketSystem::default()
        .execute(sim.context_mut())
        .expect("the market step");
}

fn assert_debt_adds_up(sim: &Simulation) {
    let markets = sim.world().get::<AssetMarkets>();
    for b in 0..markets.books() {
        let [postal, trade] = markets.debt_by_bank[b];
        assert_eq!(markets.debt[b], postal + trade, "book {b}");
    }
}

#[test]
fn margin_credit_comes_from_bank_capital_only() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let saver = savers(&mut sim, 1, 5000)[0];
    with(&mut sim, |w, c| {
        open_deposit(w, c, saver, postal, 104, 5000)
    });
    sim.step().expect("step");
    let loans: Vec<Record> = records(&sim)
        .into_iter()
        .filter(|r| r.kind == TransferKind::Loan && matches!(r.payee, Account::Households(_)))
        .collect();
    assert!(!loans.is_empty(), "households borrowed on margin");
    for r in &loans {
        assert!(matches!(r.payer, Account::Group(_)), "{r:?}");
        assert!(!matches!(
            r.payer,
            Account::BankReserve(_) | Account::BankTerm(_)
        ));
    }
    assert_debt_adds_up(&sim);
    let markets = sim.world().get::<AssetMarkets>();
    let r = refs(&sim);
    let [p, t] = markets.nation_debt_by_bank(NATION as i32, r.nodes, r.banks);
    assert!(p + t > 0);
    assert_full_reserve(&sim, "after the draw");
    assert_conserved(&sim, "after the draw");
    assert_saved_and_loaded(&sim);
}

#[test]
fn margin_draw_never_uses_term_money() {
    let mut sim = build_sample(&["bank.liquidity_floor_permille,0"]);
    let both = banks(&sim);
    // Only time deposits: no capital at either bank, and no debt whose repayment would bring some.
    only_market(&mut sim, [0, 0]);
    for bank in both {
        set_capital(&mut sim, bank, 0);
    }
    let saver = savers(&mut sim, 1, 5000)[0];
    with(&mut sim, |w, c| {
        open_deposit(w, c, saver, both[0], 104, 5000)
    });
    let r = refs(&sim);
    let (world, config) = (sim.world(), &r.db.config);
    let lender = LenderId::bank(both[0]);
    assert_eq!(eligible(world, config, both[0], None, i64::MAX), 0);
    assert_eq!(lendable(world, r, lender, None), 0);
    assert_eq!(lendable(world, r, lender, Some(turn(&sim) + 26)), 5000);
    // The market step alone: in a whole week the bank would first receive coins of its own to lend.
    market_step(&mut sim);
    let nation_debt = |sim: &Simulation| {
        let r = refs(sim);
        let markets = sim.world().get::<AssetMarkets>();
        markets.nation_debt_by_bank(NATION as i32, r.nodes, r.banks)
    };
    assert_eq!(nation_debt(&sim), [0, 0]);
    let term = |sim: &Simulation| Account::BankTerm(both[0]).spendable(sim.world());
    assert_eq!(term(&sim), Some(5000));
    // The markets want more credit than this capital: all of it is lent, the time deposits are not.
    set_capital(&mut sim, both[0], 500);
    market_step(&mut sim);
    assert_eq!(nation_debt(&sim), [500, 0]);
    assert_eq!(term(&sim), Some(5000));
    assert_full_reserve(&sim, "after the draws");
    assert_conserved(&sim, "after the draws");
}

#[test]
fn margin_debt_is_split_by_what_each_bank_lent() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    // Only the postal bank has capital: it lends all of the draw.
    set_capital(&mut sim, trade, 0);
    sim.step().expect("step");
    let r = refs(&sim);
    let markets = sim.world().get::<AssetMarkets>();
    let [p, t] = markets.nation_debt_by_bank(NATION as i32, r.nodes, r.banks);
    assert!(p > 0);
    assert_eq!(t, 0);
    // Repayments go to each bank by what it lent.
    let mut sim = build_sample(&[]);
    let (book, _, node) = only_market(&mut sim, [3_000_000, 1_000_000]);
    // Households with idle money pay what is due out of it.
    sim.context_mut().world.get_mut::<HouseholdCash>().cash[node as usize] += 10_000_000_000;
    issue(&mut sim, 10_000_000_000);
    let config = &sim.context().services.database.config;
    let principal = config.market_repay_share.mul_int(4_000_000) / 52;
    let parts = split(principal, &[3_000_000, 1_000_000]);
    let due = [postal, trade].map(|b| loan_rate(sim.world(), LenderId::bank(b)));
    let expected = [
        due[0].mul_int(3_000_000) / 52 + parts[0],
        due[1].mul_int(1_000_000) / 52 + parts[1],
    ];
    sim.step().expect("step");
    assert_eq!(
        [
            received(&sim, Account::Group(postal), TransferKind::Repay),
            received(&sim, Account::Group(trade), TransferKind::Repay),
        ],
        expected
    );
    let debt = sim.world().get::<AssetMarkets>().debt_by_bank[book];
    assert!(
        debt[0] < 3_000_000 + expected[0] && debt[1] <= 1_000_000,
        "{debt:?}"
    );
    assert_debt_adds_up(&sim);
    assert_conserved(&sim, "after the repayment");
}

#[test]
fn margin_write_off_hits_each_bank_by_its_share() {
    let mut sim = build_sample(&[]);
    let (book, m, node) = only_market(&mut sim, [75_000_000, 25_000_000]);
    // The market is all but worthless and its households have no coins: the call is lost.
    sim.context_mut().world.get_mut::<AssetMarkets>().premium[m] = 1;
    let coins = sim.world().get::<HouseholdCash>().cash[node as usize];
    sim.context_mut().world.get_mut::<HouseholdCash>().cash[node as usize] = 0;
    issue(&mut sim, -coins);
    let written_off = sim.world().get::<AssetMarkets>().written_off[NATION];
    sim.step().expect("step");
    let markets = sim.world().get::<AssetMarkets>();
    let [p, t] = markets.debt_by_bank[book];
    let lost = [75_000_000 - p, 25_000_000 - t];
    assert!(lost[0] > 0 && lost[1] > 0, "{lost:?}");
    let share = lost[0] * 1000 / (lost[0] + lost[1]);
    assert!((748..=752).contains(&share), "postal share {share}‰");
    assert!(markets.written_off[NATION] > written_off);
    assert_debt_adds_up(&sim);
    assert_conserved(&sim, "after the call");
}
