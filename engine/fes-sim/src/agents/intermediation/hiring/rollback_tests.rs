//! Each rollback path of the quarter opening is forced here. With feature `testing` every
//! restore also replays the whole-world restore it replaced and compares the two saves.
use super::*;
use crate::probe::Counter;
use crate::stats::Accrual;
use std::collections::BTreeMap;

fn counted(ctx: &mut SimContext) -> (Result<(), SimError>, BTreeMap<&'static str, u64>) {
    ctx.world.probe().open();
    let opened = crate::pipeline::begin_turn(ctx);
    let counters = ctx.world.probe().counters().into_iter().collect();
    ctx.world.probe().close();
    (opened, counters)
}

/// Restores by site; `None` when the build has no probe.
fn restores(counters: &BTreeMap<&'static str, u64>, site: Counter) -> Option<u64> {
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
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        at(sim.context_mut(), 26);
        let saved = sim.save();
        let ctx = sim.context_mut();
        let events = ctx.events.pending_len();
        let outer = OpeningCheckpoint::open(ctx, Counter::CaptureOpenQuarter);
        disturb(ctx, 0);
        let middle = sim.save();
        let ctx = sim.context_mut();
        let inner = OpeningCheckpoint::open(ctx, Counter::CaptureClosing);
        disturb(ctx, 1);
        let home = ctx.world.get::<AgentTable>().home[0];
        let owner = group(ctx, home, 0);
        stock(ctx, home, 3, 35, InventoryBasis::tax_only(owner, 0));
        inner.undo(ctx, Counter::RestoreClosing).unwrap();
        assert!(
            sim.save() == middle,
            "the inner point restores its own start"
        );

        let ctx = sim.context_mut();
        let kept = OpeningCheckpoint::open(ctx, Counter::CaptureClosing);
        disturb(ctx, 1);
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

#[test]
fn a_blocked_sweep_restores_the_closing_and_a_later_one_commits_without_a_point() {
    for forced in [false, true] {
        let mut sim = fixture(1);
        let ctx = sim.context_mut();
        at(ctx, 26);
        let (estate, home) = company(ctx, 40);
        let creditor = group(ctx, home, 0);
        seed_claim(ctx, estate, creditor, 6);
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
        estate_tests::trigger_exit(ctx, estate, forced);
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(ctx.world.get::<GroupTable>().cash[estate as usize], 40);
        assert!(ctx.world.journal.records().is_empty());
        assert!(restores(&counters, Counter::RestoreClosing).is_none_or(|count| count == 1));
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

#[test]
fn a_declined_hire_replays_the_opening_from_the_rollback_point() {
    for mode in [1, 2] {
        let mut sim = seeded_fixture(mode);
        let ctx = sim.context_mut();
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
        let income = ctx.world.get_mut::<IncomeTaxState>();
        income.opened = true;
        income.merchant_start.resize(count, 0);
        // The employer can pay for one of its two candidates.
        let market = row_transfer_values(ctx, 0, previous, currency(ctx, previous)).unwrap();
        ctx.world.get_mut::<GroupTable>().cash[employer as usize] = market.market;
        for row in [1, 0] {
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
        let (opened, counters) = counted(ctx);
        opened.unwrap();
        assert_eq!(payroll_employer(&ctx.world, 0), Some(employer));
        assert_eq!(payroll_employer(&ctx.world, 1), None);
        assert_eq!(ctx.world.get::<AgentTable>().cash[1], 100);
        let declined = restores(&counters, Counter::RestoreOpeningDeclined);
        assert!(declined.is_none_or(|count| count == 1));
        assert!(reload(&sim).save() == sim.save());
    }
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
