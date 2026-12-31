//! The bank's own investing (Plan 4a Task 8, rules I1–I3, I2a, N6).
use crate::common;
use fes_sim::agents::share_capital::{outstanding, ShareIssuer};

use common::bank_kit::*;
use common::banks::assert_full_reserve;
use common::fiscal::turn_records;
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_sim::agents::bond_desk::{group_holder, offers_of, raise};
use fes_sim::agents::credit::{draw_bill, BillTerms, BondOffers, BondTable};
use fes_sim::agents::private_banks::deposits::deposit;
use fes_sim::agents::private_banks::fund::{fund_holder, subscribe, FundTable};
use fes_sim::agents::private_banks::invest::{liquidity_floor, sell_for_liquidity, weekly_offer};
use fes_sim::agents::private_banks::term::open_deposit;
use fes_sim::agents::production::upkeep::pay_holders;
use fes_sim::agents::{FacilityTable, GroupTable, IncomeTaxState, ShareTable};
use fes_sim::clock::WEEKS_PER_QUARTER;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;

fn received(sim: &Simulation, payee: Account, kind: TransferKind) -> i64 {
    let records = sim.world().journal.records();
    records
        .iter()
        .filter(|r| r.payee == payee && r.kind == kind)
        .map(|r| r.amount)
        .sum()
}

fn give(sim: &mut Simulation, account: Account, coins: i64) {
    let world = &mut sim.context_mut().world;
    match account {
        Account::Group(g) => world.get_mut::<GroupTable>().cash[g as usize] += coins,
        Account::Households(n) => world.get_mut::<HouseholdCash>().cash[n as usize] += coins,
        _ => unreachable!(),
    }
    issue(sim, coins);
}

fn rich_households(sim: &mut Simulation) {
    let nodes = sim
        .world()
        .get::<fes_sim::agents::purses::PurseState>()
        .nation_nodes[NATION]
        .clone();
    for node in nodes {
        give(sim, Account::Households(node), 1_000_000);
    }
}

#[test]
fn bank_invests_only_capital_above_the_floor() {
    let mut sim = build_sample(&[]);
    let [postal, trade] = banks(&sim);
    let config = sim.context().services.database.config.clone();
    let floor = liquidity_floor(sim.world(), &config, postal);
    assert!(floor > 0);
    set_capital(&mut sim, postal, floor + 10_000);
    set_capital(&mut sim, trade, floor - 1);
    let share = i64::from(config.bank_invest_share_permille);
    assert_eq!(
        weekly_offer(sim.world(), &config, postal),
        10_000 * share / 1000
    );
    assert_eq!(weekly_offer(sim.world(), &config, trade), 0);
    let mut offers = BondOffers::default();
    offers_of(&mut offers, sim.world(), &config, sim.context().turn());
    assert_eq!(offers.groups[postal as usize], 10_000 * share / 1000);
    assert_eq!(offers.groups[trade as usize], 0);
}

/// The coins of all banks' customers: vaults, time deposits, funds, guarantee reserves.
fn customer_coins(sim: &Simulation) -> [i64; 4] {
    let mut held = [0; 4];
    for (account, coins) in Account::balances(sim.world()) {
        match account {
            Account::BankVault(_) => held[0] += coins,
            Account::BankTerm(_) => held[1] += coins,
            Account::BankFund(_) => held[2] += coins,
            Account::BankGuarantee(_) => held[3] += coins,
            _ => {}
        }
    }
    held
}

/// The postal bank takes a bill on the goods of a facility, and the trade bank guarantees it.
fn draw_guaranteed_bill(sim: &mut Simulation, face: i64) {
    let [postal, trade] = banks(sim);
    let markets = sim.world().get::<MarketStore>();
    let lots = markets.finance_candidates(|owner| matches!(owner, Account::Facility(_)));
    let drawn = lots.into_iter().any(|(cell, borrower, units)| {
        let terms = BillTerms {
            units,
            face,
            recourse: true,
            guarantor: trade,
            payable_at: -1,
        };
        let lender = Account::Group(postal);
        draw_bill(sim.context_mut(), cell, borrower, lender, terms).is_some()
    });
    assert!(drawn, "a facility of the nation with goods");
}

#[test]
fn customer_accounts_are_never_invested() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    let savers = savers(&mut sim, 2, 10_000);
    deposit(&mut sim.context_mut().world, savers[0], postal, 10_000);
    with(&mut sim, |w, c| {
        open_deposit(w, c, savers[1], postal, 104, 10_000)
    });
    // The first week brings goods to the shelves.
    sim.step().expect("step");
    // Each week starts with coins in all four customer accounts: the funds place theirs within the
    // week, and a guarantee ends with its bill. The bank buys only with its own capital; a fund
    // buys for its unit holders, not the bank.
    let mut issues = 0;
    for _ in 0..WEEKS_PER_QUARTER {
        fill_funds(&mut sim, 10_000);
        if customer_coins(&sim)[3] == 0 {
            draw_guaranteed_bill(&mut sim, 10_000);
        }
        let held = customer_coins(&sim);
        assert!(held.iter().all(|&coins| coins > 0), "{held:?}");
        sim.step().expect("step");
        for r in turn_records(&sim) {
            if !matches!(r.kind, TransferKind::BondIssue | TransferKind::ShareIssue) {
                continue;
            }
            issues += 1;
            assert!(
                !matches!(
                    r.payer,
                    Account::BankVault(_) | Account::BankTerm(_) | Account::BankGuarantee(_)
                ),
                "{r:?}"
            );
        }
    }
    assert!(issues > 0, "securities were issued");
    assert_full_reserve(&sim, "after the weeks");
    assert_conserved(&sim, "after the weeks");
}

#[test]
fn coupons_and_dividends_reach_the_banks_capital() {
    let mut sim = build_sample(&[]);
    let [postal, _] = banks(&sim);
    sim.context_mut().world.get_mut::<BondTable>().add(
        !(NATION as i32),
        group_holder(postal),
        100_000,
    );
    sim.step().expect("step");
    assert!(received(&sim, Account::Group(postal), TransferKind::Interest) > 0);
    // A dividend on shares the bank and its fund hold.
    let f = facility(&sim, 0) as usize;
    let shares = &mut sim.context_mut().world;
    shares.get_mut::<ShareTable>().add(f as i32, postal, 100);
    shares
        .get_mut::<ShareTable>()
        .add(f as i32, fund_holder(postal), 100);
    let group = sim.world().get::<FacilityTable>().group[f];
    let payer = if group >= 0 {
        Account::Group(group)
    } else {
        Account::Households(sim.world().get::<FacilityTable>().node[f])
    };
    give(&mut sim, payer, 10_000_000);
    let was = sim.world().get::<IncomeTaxState>().facility_dividends[f];
    sim.context_mut()
        .world
        .get_mut::<IncomeTaxState>()
        .facility_dividends[f] = was + 1_000_000;
    let before = cash(&sim, Account::Group(postal));
    let fund_before = sim.world().get::<FundTable>().coins[postal as usize];
    let held = |holder: i32| i64::from(sim.world().get::<ShareTable>().held(f as i32, holder));
    let (bank_shares, fund_shares) = (held(postal), held(fund_holder(postal)));
    {
        let ctx = sim.context_mut();
        let services = &ctx.services;
        let (nodes, seats) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
        pay_holders(
            &mut ctx.world,
            nodes,
            seats,
            &services.database,
            &[(f, was)],
            (&mut BondOffers::default(), 0),
        );
    }
    let config = &sim.context().services.database.config;
    let shares = outstanding(sim.world(), config, ShareIssuer::Facility(f as i32));
    assert_eq!(
        cash(&sim, Account::Group(postal)) - before,
        1_000_000 * bank_shares / shares
    );
    let fund_coins = sim.world().get::<FundTable>().coins[postal as usize];
    assert_eq!(fund_coins - fund_before, 1_000_000 * fund_shares / shares);
}

#[test]
fn postal_bank_buys_state_bonds_first() {
    let mut sim = build_sample(&[]);
    rich_households(&mut sim);
    let [postal, trade] = banks(&sim);
    let config = sim.context().services.database.config.clone();
    let offer = weekly_offer(sim.world(), &config, postal);
    assert!(offer > 0);
    let issuer = !(NATION as i32);
    let mut offers = BondOffers::default();
    let turn = sim.context().turn();
    let payee = Account::BankReserve(NATION as i32);
    let raised = raise(
        &mut sim.context_mut().world,
        &mut offers,
        &config,
        turn,
        issuer,
        NATION as i32,
        (payee, offer),
    );
    assert_eq!(raised, offer);
    let bonds = sim.world().get::<BondTable>();
    let held = |holder: i32| -> i64 {
        (0..bonds.count())
            .filter(|&r| bonds.issuer[r] == issuer && bonds.holder[r] == holder)
            .map(|r| bonds.face[r])
            .sum()
    };
    assert_eq!(held(group_holder(postal)), offer);
    assert_eq!(held(group_holder(trade)), 0);
    assert_conserved(&sim, "after the issue");
}

#[test]
fn bank_sells_only_under_the_liquidity_floor() {
    let mut sim = build_sample(&[]);
    rich_households(&mut sim);
    let [postal, _] = banks(&sim);
    let issuer = !(NATION as i32);
    let config = sim.context().services.database.config.clone();
    let floor = liquidity_floor(sim.world(), &config, postal);
    // The other bank's fund has coins to buy with.
    let trade_fund = sim
        .world()
        .get::<FundTable>()
        .of_bank(banks(&sim)[1])
        .expect("a fund");
    let saver = savers(&mut sim, 1, 100_000)[0];
    with(&mut sim, |w, _| subscribe(w, trade_fund, saver, 100_000));
    // The bank holds state bonds it once bought.
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(issuer, group_holder(postal), 50_000);
    let face = |sim: &Simulation| {
        let bonds = sim.world().get::<BondTable>();
        (0..bonds.count())
            .filter(|&r| bonds.holder[r] == group_holder(postal))
            .map(|r| bonds.face[r])
            .sum::<i64>()
    };
    let sell = |sim: &mut Simulation| {
        let turn = sim.context().turn();
        let ctx = sim.context_mut();
        let mut offers = BondOffers::default();
        let r = fes_sim::agents::asset_prices::Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<fes_sim::world::NodeTable>(),
            banks: ctx.services.get::<fes_sim::world::NodeBanks>(),
        };
        sell_for_liquidity(&mut ctx.world, &mut offers, (r, turn), postal);
    };
    set_capital(&mut sim, postal, floor);
    sell(&mut sim);
    assert_eq!(face(&sim), 50_000, "at the floor it keeps what it holds");
    set_capital(&mut sim, postal, floor - 20_000);
    sell(&mut sim);
    let sold = 50_000 - face(&sim);
    assert!(sold > 0 && sold <= 20_000, "sold {sold}");
    assert_eq!(
        sim.world().get::<GroupTable>().cash[postal as usize],
        floor - 20_000 + sold
    );
    assert_conserved(&sim, "after the sale");
    assert_saved_and_loaded(&sim);
}
