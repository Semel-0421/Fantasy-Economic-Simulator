use super::super::rig::{Firm, OPENING};
use super::super::week::close_merchant_week;
use super::*;
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::intermediation::hiring::{lifecycle::open_quarter, payroll_employer};
use crate::agents::merchants::exits::list_bankrupts;
use crate::agents::{LodState, NpcLoanTable};
use crate::SimClock;
use fes_core::SimDetail;

fn detailed(mut firm: Firm) -> Firm {
    set_detail(&mut firm, SimDetail::Detailed);
    firm
}

fn set_detail(firm: &mut Firm, detail: SimDetail) {
    let lod = firm.ctx_mut().services.get_mut::<LodState>();
    lod.detail.fill(detail as u8);
}

fn after(firm: &mut Firm, weeks: i32) -> Option<DismissalCause> {
    for _ in 0..weeks {
        firm.world_mut().get_mut::<SimClock>().turn += 1;
        close_merchant_week(firm.ctx_mut()).unwrap();
    }
    cause(firm)
}

fn cause(firm: &Firm) -> Option<DismissalCause> {
    let state = firm.table().dismissals.get(&firm.rows[0])?;
    state.trigger.map(|_| state.cause)
}

fn counts(firm: &Firm) -> (i32, i32) {
    (firm.account(0).stalled, firm.account(0).idle)
}

fn travels(firm: &mut Firm, to: i32) {
    let row = firm.rows[0] as usize;
    let agents = firm.world_mut().get_mut::<AgentTable>();
    agents.destination[row] = to;
    agents.arrival_turn[row] = if to < 0 { -1 } else { OPENING + 3 };
}

#[test]
fn example_6_the_loss_limit_marks() {
    for (limit, expected) in [(1, Some(DismissalCause::Loss)), (2, None)] {
        let firm = Firm::trading().hire(30, 230, 40).lots(0, 70);
        let mut firm = detailed(firm.partner(100, 100, 100, 0));
        let database = &mut firm.ctx_mut().services.database;
        let config = &mut std::sync::Arc::make_mut(database).config;
        config.merchant_exits.loss_limit = limit;
        assert_eq!(after(&mut firm, 1), expected, "L 130, limit {limit}");
    }
}

#[test]
fn goods_and_bonds_are_no_loss() {
    let mut firm = detailed(Firm::trading().hire(60, 300, 0).lots(0, 250));
    assert_eq!(after(&mut firm, 1), None);
    firm.reserve(0, 60);
    assert_eq!((firm.cash(0), after(&mut firm, 1)), (0, None));
}

#[test]
fn thirteen_stalled_weeks_mark() {
    let mut firm = detailed(Firm::trading().hire(30, 30, 0));
    assert_eq!(after(&mut firm, 12), None);
    assert_eq!(after(&mut firm, 1), Some(DismissalCause::Stall));
}

#[test]
fn a_week_that_ends_full_is_no_stall() {
    let mut firm = detailed(Firm::trading().hire(30, 30, 0));
    after(&mut firm, 5);
    assert_eq!(counts(&firm), (5, 5));
    let mut firm = firm.company_coins(500);
    after(&mut firm, 1);
    assert_eq!((firm.cash(0), counts(&firm)), (100, (0, 6)));
}

#[test]
fn twenty_six_idle_weeks_mark_a_rich_member() {
    let mut firm = detailed(Firm::trading().hire(1000, 100, 900));
    assert_eq!(after(&mut firm, 25), None);
    assert_eq!(after(&mut firm, 1), Some(DismissalCause::Idle));
}

#[test]
fn a_trip_resets_and_an_unstepped_week_pauses() {
    let mut firm = detailed(Firm::trading().hire(1000, 100, 900));
    after(&mut firm, 12);
    set_detail(&mut firm, SimDetail::Aggregate);
    after(&mut firm, 4);
    assert_eq!(counts(&firm), (0, 12));
    travels(&mut firm, 1);
    after(&mut firm, 1);
    assert_eq!(counts(&firm), (0, 0));
}

#[test]
fn a_wait_pauses_both_counts() {
    let firm = || {
        let mut firm = detailed(Firm::trading().hire(30, 30, 0));
        after(&mut firm, 4);
        firm
    };
    let mut held = firm();
    let row = held.rows[0];
    let node = held.world().get::<AgentTable>().node[row as usize];
    travels(&mut held, node);
    let mut clients = firm();
    let pending = &mut clients.table_mut().custody.pending_rows;
    pending.insert(row, OPENING);
    for firm in [&mut held, &mut clients] {
        after(firm, 3);
        assert_eq!(counts(firm), (4, 4));
    }
}

#[test]
fn a_member_with_an_old_loan_is_marked_not_bankrupt() {
    let mut firm = detailed(Firm::trading().hire(100, 100, 0));
    let limit = firm.config().merchant_exits.loan_default_weeks;
    let (row, currency) = (firm.rows[0], firm.currency());
    let loans = firm.world_mut().get_mut::<NpcLoanTable>();
    loans.add(merchant_borrower(row), currency, 50, 10);
    *loans.overdue_weeks.last_mut().unwrap() = limit + 1;
    assert_eq!(after(&mut firm, 1), Some(DismissalCause::Loan));
    assert_eq!(list_bankrupts(firm.ctx()), []);
}

#[test]
fn a_mark_over_a_missed_wage_keeps_the_count_and_the_first_cause() {
    let mut firm = Firm::trading().hire(0, 0, 0);
    let (row, company) = (firm.rows[0], firm.company);
    let table = firm.table_mut();
    let missed = Dismissal {
        employer: company,
        weeks: 2,
        last_week: OPENING,
        reserve_only_weeks: 0,
        trigger: None,
        pending: false,
        cause: DismissalCause::Wage,
    };
    table.dismissals.insert(row, missed.clone());
    mark(table, row, company, OPENING, DismissalCause::Stall);
    mark(table, row, company, OPENING + 1, DismissalCause::Idle);
    let expected = Dismissal {
        trigger: Some(OPENING),
        cause: DismissalCause::Stall,
        ..missed
    };
    assert_eq!(table.dismissals[&row], expected);
}

#[test]
fn a_marked_member_leaves_at_the_next_opening() {
    let firm = Firm::trading().hire(100, 100, 0).partner(100, 100, 100, 0);
    let mut firm = detailed(firm);
    let row = firm.rows[0];
    let company = firm.company;
    let table = firm.table_mut();
    mark(table, row, company, OPENING + 12, DismissalCause::Idle);
    assert_eq!(payroll_employer(firm.world(), row), Some(company));
    firm.world_mut().get_mut::<SimClock>().turn = OPENING + 13;
    open_quarter(firm.ctx_mut()).unwrap();
    assert_ne!(payroll_employer(firm.world(), row), Some(company));
    assert!(!firm.table().dismissals.contains_key(&row));
}
