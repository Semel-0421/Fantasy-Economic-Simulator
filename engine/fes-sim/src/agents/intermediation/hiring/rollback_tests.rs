//! Each rollback path of the quarter opening is forced here. With feature `testing` every
//! restore also replays the whole-world restore it replaced and compares the two saves.
use super::*;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::intermediation::partnership::entry::found_partner;
use crate::agents::intermediation::tax::{TaxJurisdictionPeriod, TaxPeriodKey};
use crate::agents::requests::{NewRequest, Poster};
use crate::agents::{CargoTable, FacilityTable, InputStore};
use crate::economy::HouseholdCash;
use crate::probe::Counter;
use crate::stats::Accrual;
use crate::testing::requests::post_funded;
use crate::testing::{probed, Counters};
use crate::world::{NodeBanks, RollbackRegion};
use crate::Simulation;
use fes_core::QualityGrade;

fn counted(ctx: &mut SimContext) -> (Result<(), SimError>, Counters) {
    probed(ctx, crate::pipeline::begin_turn)
}

/// A counter of the opening; `None` when the build has no probe.
fn restores(counters: &Counters, site: Counter) -> Option<u64> {
    cfg!(feature = "probe").then(|| counters[site.label()])
}

fn disturb(ctx: &mut SimContext, row: usize) {
    let home = ctx.world.get::<AgentTable>().home[row];
    ctx.world.get_mut::<AgentTable>().cash[row] += 7;
    let debtor = group(ctx, home, 3);
    let currency = currency(ctx, debtor);
    ctx.world.journal.accrue(Accrual {
        week: ctx.turn(),
        payer: Account::Merchant(row as i32),
        payee: Account::Households(home),
        amount: 5,
        kind: TransferKind::WriteOff,
    });
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: Account::Group(debtor),
            creditor: Account::Households(home),
            currency,
            kind: DebtKind::Wage,
            accrual_turn: 0,
            row: None,
            outstanding: 1,
        });
}

#[test]
fn nested_rollback_points_restore_the_saved_world() {
    let regions = [RollbackRegion::Any, RollbackRegion::Settlement];
    for (mode, region) in [1, 2]
        .into_iter()
        .flat_map(|mode| regions.map(|r| (mode, r)))
    {
        let typed = region == RollbackRegion::Settlement;
        let mut sim = seeded_fixture(mode);
        at(sim.context_mut(), 26);
        let saved = sim.save();
        let ctx = sim.context_mut();
        let events = ctx.events.pending_len();
        let outer = OpeningCheckpoint::open(ctx, Counter::CaptureOpenQuarter);
        disturb(ctx, 0);
        let home = ctx.world.get::<AgentTable>().home[0];
        let owner = group(ctx, home, 0);
        stock(ctx, home, 3, 35, InventoryBasis::tax_only(owner, 0));
        let middle = sim.save();
        let ctx = sim.context_mut();
        let inner = OpeningCheckpoint::open_for(ctx, Counter::CaptureClosing, region);
        disturb(ctx, 1);
        assert_eq!(ctx.world.rollback_undoes("agents.contracts"), typed);
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.for_each_basis(|_, _, basis| *basis = basis.with_tax(owner, 9));
        *ctx.world.get_mut::<HouseholdCash>().balance_mut(0) += 3;
        for key in ["economy.markets", "economy.household_cash"] {
            assert_eq!(ctx.world.rollback_undoes(key), typed);
        }
        if !typed {
            stock(ctx, home, 2, 36, InventoryBasis::tax_only(owner, 0));
        }
        inner.undo(ctx, Counter::RestoreClosing).unwrap();
        assert!(
            sim.save() == middle,
            "the inner point restores its own start"
        );

        let ctx = sim.context_mut();
        let kept = OpeningCheckpoint::open_for(ctx, Counter::CaptureClosing, region);
        disturb(ctx, 1);
        assert_eq!(ctx.world.rollback_undoes("agents.contracts"), typed);
        kept.close(ctx);
        outer.restore(ctx, Counter::RestoreOpeningDeclined).unwrap();
        assert!(
            sim.save() == saved,
            "the outer point undoes closed inner regions"
        );

        let ctx = sim.context_mut();
        disturb(ctx, 2);
        outer.undo(ctx, Counter::RestoreOpeningDeclined).unwrap();
        assert_eq!(ctx.events.pending_len(), events);
        assert!(sim.save() == saved, "a point restores again after a retry");
        assert!(reload(&sim).save() == saved);
    }
}

fn exit_company(ctx: &mut SimContext, rows: usize) -> i32 {
    at(ctx, 26);
    // No private enterprise at the row's home can receive it.
    let nodes = ctx.services.get::<NodeTable>();
    let groups = ctx.world.get::<GroupTable>();
    let old_home = ctx.world.get::<AgentTable>().home[0];
    let vacant = (0..nodes.count() as i32)
        .find(|&node| {
            node_currency(nodes, node) == node_currency(nodes, old_home)
                && groups.unfunded_private_at(node).is_none()
        })
        .unwrap();
    let agents = ctx.world.get_mut::<AgentTable>();
    (agents.home[0], agents.node[0]) = (vacant, vacant);
    let (company, home) = company(ctx, 40);
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.membership.remove(&0);
    // A new receiving group has no cash to pay for the row's own.
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.cash[0] = 50;
    for row in 1..rows {
        agents.group[row] = company;
        agents.home[row] = home;
        agents.node[row] = home;
        agents.destination[row] = -1;
    }
    queue_quarter_company_exit(
        ctx,
        QuarterlyCompanyExit {
            turn: 26,
            row: 0,
            receiver: None,
        },
    )
    .unwrap();
    company
}

#[test]
fn an_unpaid_last_row_exit_removes_the_receiving_group_and_waits() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        let company = exit_company(ctx, 1);
        let groups = ctx.world.get::<GroupTable>().count();
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(ctx.world.get::<GroupTable>().count(), groups);
        assert_eq!(ctx.world.get::<AgentTable>().group[0], company);
        assert!(ctx.world.journal.records().is_empty());
        let state = &ctx.world.get::<ContractTable>().intermediation;
        assert!(state.pending_company_exits.contains_key(&0));
        for site in [Counter::RestoreClosing, Counter::RestoreExitFinalRow] {
            assert!(restores(&counters, site).is_none_or(|count| count == 1));
        }
        assert!(restores(&counters, Counter::CheckpointUndos).is_none_or(|count| count >= 1));
        assert!(reload(&sim).save() == sim.save());
    }
}

#[test]
fn an_unpaid_exit_of_one_of_two_rows_removes_the_receiving_group() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        let company = exit_company(ctx, 2);
        let groups = ctx.world.get::<GroupTable>().count();
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(ctx.world.get::<GroupTable>().count(), groups);
        assert_eq!(ctx.world.get::<AgentTable>().group[0], company);
        assert!(ctx.world.journal.records().is_empty());
        assert!(restores(&counters, Counter::RestoreExitUnpaid).is_none_or(|count| count == 1));
        assert!(restores(&counters, Counter::RestoreClosing).is_none_or(|count| count == 0));
        assert!(reload(&sim).save() == sim.save());
    }
}

fn block_foreign_sweep(ctx: &mut SimContext, home: i32) -> usize {
    let nodes = ctx.services.get::<NodeTable>();
    let source = node_currency(nodes, home);
    let foreign = (0..nodes.count() as i32)
        .find(|&node| node_currency(nodes, node) != source)
        .unwrap();
    let target = node_currency(nodes, foreign) as usize;
    ctx.world.get_mut::<AgentTable>().home[0] = foreign;
    ctx.world
        .get_mut::<CurrencyState>()
        .exchange_rate
        .fill(Fx::ONE);
    ctx.world.get_mut::<BankState>().international_reserve[target] = 0;
    target
}

#[test]
fn a_blocked_sweep_restores_the_closing_and_a_later_one_commits_without_a_point() {
    for forced in [false, true] {
        let mut sim = fixture(1);
        let ctx = sim.context_mut();
        at(ctx, 26);
        let (estate, home) = company(ctx, 40);
        let creditor = group(ctx, home, 0);
        seed_claim(ctx, estate, creditor, 6);
        let target = block_foreign_sweep(ctx, home);
        estate_tests::trigger_exit(ctx, estate, forced);
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(ctx.world.get::<GroupTable>().cash[estate as usize], 40);
        assert!(ctx.world.journal.records().is_empty());
        assert!(restores(&counters, Counter::RestoreClosing).is_none_or(|count| count == 1));
        assert!(restores(&counters, Counter::CheckpointUndos).is_none_or(|count| count >= 1));
        assert!(restores(&counters, Counter::CaptureSkipped).is_none_or(|count| count == 0));

        at(ctx, 39);
        ctx.world.get_mut::<BankState>().international_reserve[target] = 60;
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        let groups = ctx.world.get::<GroupTable>();
        assert_eq!(groups.kind[estate as usize], KIND_CLOSED_COMPANY);
        assert!(restores(&counters, Counter::RestoreClosing).is_none_or(|count| count == 0));
        assert!(restores(&counters, Counter::CaptureSkipped).is_none_or(|count| count == 1));
        assert!(reload(&sim).save() == sim.save());
    }
}

/// Rows 0 and 1 ask for the same employer, which can pay for one of them. Returns the employer.
fn queue_hires(ctx: &mut SimContext, rows: &[i32]) -> i32 {
    at(ctx, 13);
    let home = ctx.world.get::<AgentTable>().home[0];
    let employer = group(ctx, home, 0);
    let count = ctx.world.get::<AgentTable>().count();
    let previous = ctx.world.get::<AgentTable>().group[0];
    let agents = ctx.world.get_mut::<AgentTable>();
    for row in [0, 1] {
        agents.group[row] = previous;
        agents.home[row] = home;
        agents.node[row] = home;
        agents.cash[row] = 100;
        agents.vehicle[row] = agents.vehicle[0];
        agents.destination[row] = -1;
    }
    agents.owner[1] = OWNER_NPC;
    // Unrelated automatic role declines share the opening restore counter.
    agents.mode[2..].fill(0);
    let income = ctx.world.get_mut::<IncomeTaxState>();
    income.opened = true;
    income.merchant_start.resize(count, 0);
    let market = row_transfer_values(ctx, 0, previous, currency(ctx, previous)).unwrap();
    ctx.world.get_mut::<GroupTable>().cash[employer as usize] = market.market;
    for &row in rows {
        let loads = vec![super::tests::dated_load(ctx, employer, row)];
        queue_quarter_hire(
            ctx,
            HireRequest {
                employer,
                row,
                loads,
            },
        )
        .unwrap();
    }
    employer
}

/// Leaves the employer `coins` of tax on the closed quarter to the nation of `node`.
fn owe_tax(ctx: &mut SimContext, employer: i32, node: i32, coins: i64) -> TaxPeriodKey {
    let period = TaxPeriodKey {
        taxpayer: Account::Group(employer),
        start_turn: 0,
    };
    let nodes = ctx.services.get::<NodeTable>();
    let terms = TaxJurisdictionPeriod {
        nation: ctx.services.get::<NodeBanks>().nation_of(nodes, node),
        currency: node_currency(nodes, node),
        rate_permille: 200,
        end_turn: None,
    };
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.open_period(period, terms));
    ledger.owe_quarter(12, period, coins);
    period
}

/// Lets the row leave its annual window without a profit, so its price is the same at the payment.
fn earn_nothing(ctx: &mut SimContext, row: usize) {
    let cash = ctx.world.get::<AgentTable>().cash[row];
    ctx.world.get_mut::<IncomeTaxState>().merchant_start[row] = cash;
}

/// Gives the employer the coins for a second hire. Returns the price of one.
fn fund_a_second_hire(ctx: &mut SimContext, employer: i32) -> i64 {
    let coins = &mut ctx.world.get_mut::<GroupTable>().cash[employer as usize];
    let price = *coins;
    *coins += price;
    price
}

/// Gives the employer the coins for a second hire, and a tax that takes them.
fn owe_a_hire_in_tax(ctx: &mut SimContext, employer: i32) {
    let home = ctx.world.get::<GroupTable>().node[employer as usize];
    let price = fund_a_second_hire(ctx, employer);
    owe_tax(ctx, employer, home, price);
}

/// Gives the employer the coins for a second hire, and a leaving row of a company to buy: it pays
/// for that one after both hires were found payable.
fn sell_a_row_to(ctx: &mut SimContext, employer: i32) {
    fund_a_second_hire(ctx, employer);
    let home = ctx.world.get::<GroupTable>().node[employer as usize];
    let seller = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_TRADING_COMPANY, home, -1, 0, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    for row in [3, 4] {
        agents.group[row] = seller;
        agents.home[row] = home;
        agents.node[row] = home;
        agents.owner[row] = OWNER_NPC;
        agents.cash[row] = 50;
        agents.vehicle[row] = agents.vehicle[0];
        agents.destination[row] = -1;
    }
    let exit = QuarterlyCompanyExit {
        turn: ctx.turn(),
        row: 3,
        receiver: Some(employer),
    };
    queue_quarter_company_exit(ctx, exit).unwrap();
}

fn assert_one_pass(counters: &Counters) {
    let passes = restores(counters, Counter::OpeningApplyRounds);
    assert!(passes.is_none_or(|count| count == 1), "{passes:?}");
}

fn assert_second_pass(counters: &Counters) {
    let declined = restores(counters, Counter::RestoreOpeningDeclined);
    assert!(declined.is_none_or(|count| count == 1), "{declined:?}");
}

/// An employer that can pay for one of two hires is told so before the opening's costly part.
#[test]
fn a_second_hire_beyond_the_employers_coins_is_refused_in_the_first_pass() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        let employer = queue_hires(ctx, &[1, 0]);
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
        assert_eq!(payroll_employer(&ctx.world, 1), None);
        assert_one_pass(&counters);
        assert!(reload(&sim).save() == sim.save());
    }
}

/// The quarter's tax is paid before the hires, so a hire it leaves no coins for is never tried.
#[test]
fn a_hire_the_tax_leaves_no_coins_for_is_refused_in_the_first_pass() {
    for mode in [1, 2] {
        let opened = |rows: &[i32]| {
            let mut sim = seeded_fixture(mode);
            let ctx = sim.context_mut();
            let employer = queue_hires(ctx, rows);
            owe_a_hire_in_tax(ctx, employer);
            let (opened, counters) = counted(ctx);
            opened.unwrap();
            assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
            assert_eq!(payroll_employer(&ctx.world, 1), None);
            assert_one_pass(&counters);
            sim.save()
        };
        assert!(opened(&[1, 0]) == opened(&[0]));
    }
}

/// At a rate of one half, 999 coins buy 499.5, rounded to the 500 foreign coins of the tax. The
/// employer pays them and their fee, or nothing while the reserve has no foreign coins.
#[test]
fn a_foreign_tax_and_its_fee_are_kept_back_from_the_hire() {
    let opened = |reserve: i64, kept: &dyn Fn(i64) -> i64| {
        let mut sim = seeded_fixture(1);
        let ctx = sim.context_mut();
        let home = ctx.world.get::<AgentTable>().home[0];
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let foreign = (0..nodes.count() as i32)
            .filter(|&node| node_currency(nodes, node) != node_currency(nodes, home))
            .find(|&node| banks.nation_of(nodes, node) >= 0)
            .unwrap();
        let target = node_currency(nodes, foreign) as usize;
        let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
        rates.fill(Fx::ONE);
        rates[target] = Fx::ONE + Fx::ONE;
        ctx.world.get_mut::<BankState>().international_reserve[target] = reserve;
        let employer = queue_hires(ctx, &[0]);
        earn_nothing(ctx, 0);
        owe_tax(ctx, employer, foreign, 500);
        let fee = ctx.services.database.config.exchange_fee.mul_int(999);
        assert!(fee > 1);
        ctx.world.get_mut::<GroupTable>().cash[employer as usize] += kept(fee);
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_one_pass(&counters);
        let owed = &ctx.world.get::<ContractTable>().intermediation.debts;
        assert_eq!(owed.is_empty(), reserve > 0);
        payroll_employer(&ctx.world, 0) == Some(employer)
    };
    assert!(opened(1_000_000, &|fee| 999 + fee));
    assert!(!opened(1_000_000, &|fee| 999 + fee - 1));
    assert!(!opened(1_000_000, &|_| 999));
    assert!(opened(0, &|_| 0));
}

#[test]
fn an_employer_with_the_coins_for_its_tax_and_a_hire_still_hires() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        let employer = queue_hires(ctx, &[0]);
        earn_nothing(ctx, 0);
        owe_a_hire_in_tax(ctx, employer);
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
        assert_eq!(ctx.world.get::<GroupTable>().cash[employer as usize], 0);
        let owed = &ctx.world.get::<ContractTable>().intermediation.debts;
        assert!(owed.is_empty());
        assert_one_pass(&counters);
        assert!(reload(&sim).save() == sim.save());
    }
}

/// Advances above the tax come back in the same opening, but only after the check.
#[test]
fn a_tax_refund_is_not_counted_as_the_employers_coins() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    let employer = queue_hires(ctx, &[0]);
    let home = ctx.world.get::<GroupTable>().node[employer as usize];
    let period = owe_tax(ctx, employer, home, 0);
    let key = TaxQuarterKey { quarter: 0, period };
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    ledger
        .quarter_payments
        .entry(key)
        .or_default()
        .advances_paid = 5;
    let coins = |ctx: &SimContext| ctx.world.get::<GroupTable>().cash[employer as usize];
    let price = coins(ctx);
    ctx.world.get_mut::<GroupTable>().cash[employer as usize] -= 1;
    let (opened, counters) = counted(ctx);
    opened.unwrap();
    assert_eq!(payroll_employer(&ctx.world, 0), None);
    assert_eq!(coins(ctx), price - 1 + 5);
    assert_one_pass(&counters);
}

/// The coins of a hire found payable leave for the row the employer buys from a company.
#[test]
fn a_declined_hire_replays_the_opening_from_the_rollback_point() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
        let employer = queue_hires(ctx, &[1, 0]);
        sell_a_row_to(ctx, employer);
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        let agents = ctx.world.get::<AgentTable>();
        assert_eq!((agents.group[3], agents.cash[1]), (employer, 100));
        assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
        assert_eq!(payroll_employer(&ctx.world, 1), None);
        assert_second_pass(&counters);
        assert!(reload(&sim).save() == sim.save());
    }
}

/// A member with a profit of 80 beside the hires: one settlement and one payout, however often
/// the opening is played.
#[test]
fn a_repeated_opening_settles_once() {
    let opened = |rows: &[i32]| {
        let mut sim = seeded_fixture(1);
        let ctx = sim.context_mut();
        let employer = queue_hires(ctx, rows);
        sell_a_row_to(ctx, employer);
        let member = 2;
        let home = ctx.world.get::<AgentTable>().home[0];
        let groups = ctx.world.get_mut::<GroupTable>();
        let company = groups.add(KIND_TRADING_COMPANY, home, -1, 200, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.group[member] = company;
        agents.home[member] = home;
        agents.node[member] = home;
        agents.owner[member] = OWNER_NPC;
        agents.cash[member] = 0;
        found_partner(ctx, 2, company, 0);
        ctx.world.get_mut::<AgentTable>().cash[member] = 5000;
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        let account = &ctx.world.get::<ContractTable>().partnership.accounts[&2];
        assert!(account.own > 0);
        let declined = restores(&counters, Counter::RestoreOpeningDeclined);
        (sim.save(), declined)
    };
    let (repeated, declined) = opened(&[1, 0]);
    let (once, none) = opened(&[0]);
    assert!(declined.is_none_or(|count| count == 1) && none.is_none_or(|count| count == 0));
    assert!(repeated == once);
}

#[test]
fn a_failed_opening_is_restored_before_its_error_returns() {
    for mode in [1, 2] {
        let mut sim = fixture(mode);
        let ctx = sim.context_mut();
        at(ctx, 26);
        let (company, home) = company(ctx, 40);
        stock(ctx, home, 3, 35, InventoryBasis::tax_only(company, 0));
        let exit = QuarterlyCompanyExit {
            turn: 26,
            row: 0,
            receiver: None,
        };
        queue_quarter_company_exit(ctx, exit).unwrap();
        // With its stock the row's market value no longer fits a coin amount.
        ctx.world.get_mut::<AgentTable>().cash[0] = i64::MAX;
        let (opened, counters) = counted(ctx);
        assert!(matches!(opened, Err(SimError::Invalid(_))));
        assert_eq!(ctx.world.get::<AgentTable>().group[0], company);
        assert!(ctx.world.journal.records().is_empty());
        assert!(restores(&counters, Counter::RestoreOpeningError).is_none_or(|count| count == 1));
        assert!(reload(&sim).save() == sim.save());
    }
}

/// A company at week 26 whose closing settles a frozen quarter, a wage, a tax debt and its
/// spin-off claim and then fails: its cash cannot reach the row's foreign home.
fn blocked_company(mode: i32) -> (Simulation, i32, i32) {
    let mut sim = fixture(mode);
    let ctx = sim.context_mut();
    at(ctx, 24);
    let (company, home) = company(ctx, 400);
    let creditor = group(ctx, home, 0);
    let bystander = group(ctx, home, 0);
    seed_claim(ctx, company, creditor, 6);
    let closing = quarter_period(ctx, company, home, 13);
    let kept = quarter_period(ctx, bystander, home, 13);
    for week in [24, 25] {
        for (period, amount) in [(closing, 25), (kept, 9), (closing, 75), (kept, 11)] {
            earn(ctx, period, amount + i64::from(week));
        }
        crate::pipeline::finish_turn(ctx).unwrap();
    }
    let mut sim = reload(&sim);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let source = node_currency(nodes, home);
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, home);
    block_foreign_sweep(ctx, home);
    let owed = [
        (DebtKind::Wage, Account::Households(home), 4),
        (DebtKind::Tax, Account::BankReserve(nation), 3),
    ];
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state
        .debts
        .extend(owed.map(|(kind, creditor, outstanding)| Debt {
            debtor: Account::Group(company),
            creditor,
            currency: source,
            kind,
            accrual_turn: 25,
            row: (kind == DebtKind::Wage).then_some(0),
            outstanding,
        }));
    (sim, company, creditor)
}

/// The sections whose closing settlement is undone by parts.
const TYPED: [Counter; 6] = [
    Counter::CopiedAgentsContracts,
    Counter::CopiedEconomyHouseholdCash,
    Counter::CopiedEconomyMarkets,
    Counter::CopiedAgentsCargo,
    Counter::CopiedAgentsInputStore,
    Counter::CopiedAgentsRequests,
];

const TAX_COST: i128 = 7;

/// Gives the company a shelf lot, a cargo lot, an input lot at a facility of its own and a
/// flight to that facility, each with a tax cost. Returns the facility and the input good.
fn hold_stock(ctx: &mut SimContext, company: i32, home: i32) -> (usize, i32) {
    let owner = Account::Group(company);
    let basis = InventoryBasis::tax_only(company, TAX_COST);
    let (_, cell) = stock(ctx, home, 1, 35, basis);
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned_with_basis(cell, owner, 2, basis));
    let good = markets.cell_good[cell];
    ctx.world.get_mut::<AgentTable>().destination[0] = -1;
    let lot = CargoLot::in_currency(2, Some(basis), None);
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.add_titled_lot(merchant_holder(0), good, owner, None, lot);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let facility = (0..facilities.count())
        .find(|&row| facilities.owner[row] == OWNER_NPC)
        .unwrap();
    facilities.group[facility] = company;
    let inputs = ctx.world.get_mut::<InputStore>();
    inputs.set_cap(facility, good, 9);
    assert_eq!(inputs.add_with_basis(facility, good, 4, Some(basis)), 0);
    let new = NewRequest {
        poster: Poster::Facility(facility as i32),
        node: home,
        good,
        min_grade: QualityGrade::Mid,
        quantity: 2,
        reward: 60,
        posted: 26,
        deadline: 40,
    };
    let request = post_funded(&mut ctx.world, new, Account::Facility(facility as i32));
    let board = ctx.world.get_mut::<RequestBoard>();
    let sent = board.send_flight_with_basis(request, 1, (home, 30), Some(basis), (false, None));
    assert_eq!(sent, Some(60));
    (facility, good)
}

fn assert_only_typed_undos(counters: &Counters, stocked: bool) {
    assert!(restores(counters, Counter::RestoreClosing).is_none_or(|count| count == 1));
    assert!(restores(counters, Counter::CheckpointUndos).is_none_or(|count| count >= 1));
    // Every byte copied of these sections is a typed undo's: none was copied whole.
    let typed = restores(counters, Counter::CheckpointUndoBytes);
    assert!(typed.is_none_or(|bytes| bytes > 0));
    let copied = TYPED.map(|section| restores(counters, section));
    assert_eq!(copied.into_iter().sum::<Option<u64>>(), typed);
    assert!(copied[0].is_none_or(|bytes| bytes > 0));
    // The stock sections hold only the bases the closing replaced.
    for bytes in copied[2..].iter().flatten() {
        assert_eq!(*bytes > 0, stocked);
        assert!(*bytes < 1024);
    }
}

fn assert_closed_with_bases(
    ctx: &mut SimContext,
    company: i32,
    accruals: usize,
    held: Option<(usize, i32)>,
) {
    let table = ctx.world.get::<ContractTable>();
    assert_eq!(
        ctx.world.get::<GroupTable>().kind[company as usize],
        KIND_CLOSED_COMPANY
    );
    assert!(table.company_tax.accruals().len() < accruals);
    assert!(table.intermediation.debts.is_empty());
    assert!(table.intermediation.spin_off_claims[&company].closed);
    if let Some((facility, good)) = held {
        // The closed point keeps the bases its settlement zeroed.
        let zeroed = Some(InventoryBasis::tax_only(company, TAX_COST).with_tax(company, 0));
        let inputs = ctx.world.get::<InputStore>();
        assert_eq!(inputs.lots(facility, good)[0].basis, zeroed);
        let flights = ctx.world.get::<RequestBoard>().flights();
        assert_eq!(flights.last().unwrap().basis, zeroed);
    }
}

#[test]
fn a_failed_closing_leaves_the_saved_bytes_through_its_typed_undo() {
    let cases = [(1, true), (1, false), (2, true), (2, false)];
    for ((mode, attached), stocked) in cases
        .into_iter()
        .flat_map(|case| [(case, false), (case, true)])
    {
        let (mut sim, company, receiver) = blocked_company(mode);
        let ctx = sim.context_mut();
        let accruals = ctx
            .world
            .get::<ContractTable>()
            .company_tax
            .accruals()
            .len();
        assert!(accruals >= 8);
        if !attached {
            ctx.world.get_mut::<AgentTable>().group[0] = receiver;
            succession::retain_estate(ctx, company, 0, receiver);
        }
        let held = stocked.then(|| {
            let home = ctx.world.get::<GroupTable>().node[company as usize];
            ctx.world.get_mut::<GroupTable>().cash[receiver as usize] = 100_000;
            hold_stock(ctx, company, home)
        });
        let saved = sim.save();
        let (closed, counters) = probed(sim.context_mut(), |ctx| {
            if attached {
                succession::close_with_member(ctx, company, 0, receiver, true, false)
            } else {
                succession::retry_estate(ctx, company).map(|()| false)
            }
        });
        assert!(!closed.unwrap());
        assert_only_typed_undos(&counters, stocked);
        assert!(
            sim.save() == saved,
            "the typed undo restores the saved bytes"
        );
        assert!(reload(&sim).save() == saved);

        // The same settlement completes once the reserve can carry the sweep.
        let ctx = sim.context_mut();
        let reserve = &mut ctx.world.get_mut::<BankState>().international_reserve;
        reserve.fill(if stocked { 1_000_000 } else { 1_000 });
        if attached {
            assert!(succession::close_with_member(ctx, company, 0, receiver, true, false).unwrap());
        } else {
            succession::retry_estate(ctx, company).unwrap();
        }
        // The quarter opening's exits end with this pass; the closing only deferred it.
        crate::agents::intermediation::tax::retire_closings(&mut ctx.world);
        assert_closed_with_bases(ctx, company, accruals, held);
        assert!(reload(&sim).save() == sim.save());
    }
}

#[test]
fn a_settlement_point_before_any_outer_copy_leaves_both_points_restorable() {
    let mut sim = seeded_fixture(1);
    at(sim.context_mut(), 26);
    let saved = sim.save();
    let ctx = sim.context_mut();
    let outer = OpeningCheckpoint::open(ctx, Counter::CaptureOpenQuarter);
    let region = RollbackRegion::Settlement;
    let inner = OpeningCheckpoint::open_for(ctx, Counter::CaptureClosing, region);
    disturb(ctx, 1);
    assert!(ctx.world.rollback_undoes("agents.contracts"));
    inner.restore(ctx, Counter::RestoreClosing).unwrap();
    assert!(sim.save() == saved);
    let ctx = sim.context_mut();
    disturb(ctx, 2);
    inner.close(ctx);
    assert!(sim.save() != saved);
    outer
        .undo(sim.context_mut(), Counter::RestoreOpeningDeclined)
        .unwrap();
    assert!(sim.save() == saved);
    assert!(reload(&sim).save() == saved);
}

#[cfg(feature = "testing")]
#[test]
#[should_panic(expected = "agents.contracts changed outside its typed undo")]
fn a_settlement_point_catches_a_write_outside_its_typed_undo() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let region = RollbackRegion::Settlement;
    let point = OpeningCheckpoint::open_for(ctx, Counter::CaptureClosing, region);
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.annual_merchant_openings.insert(0, 26);
    point.close(ctx);
}

#[cfg(feature = "testing")]
#[test]
#[should_panic(expected = "economy.markets changed outside its typed undo")]
fn a_settlement_point_catches_a_shelf_write_that_is_no_basis_edit() {
    let mut sim = seeded_fixture(1);
    let ctx = sim.context_mut();
    at(ctx, 26);
    let region = RollbackRegion::Settlement;
    let point = OpeningCheckpoint::open_for(ctx, Counter::CaptureClosing, region);
    ctx.world.get_mut::<MarketStore>().price[0] += 1;
    point.close(ctx);
}
