//! Which members a company dismisses at the next opening, and why (design 5.8).
use super::assets::{working_cash, AssetReader};
use super::figures::RowFigures;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::{Dismissal, DismissalCause};
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::merchants::exits::credit::overdue_rows;
use crate::agents::merchants::exits::BankruptcyCause;
use crate::agents::merchants::steps::{RowSteps, WorldSteps};
use crate::agents::{AgentTable, ContractTable};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use crate::SimContext;
use std::collections::BTreeMap;

/// Before the week's top-up `plan`: a row that it would leave short has stalled one week more.
/// Returns the rows that are marked now.
pub(super) fn mark_members(ctx: &mut SimContext, plan: &BTreeMap<i32, i64>) -> Vec<i32> {
    count_weeks(ctx, plan);
    let turn = ctx.turn();
    let causes = causes(ctx);
    let table = ctx.world.get_mut::<ContractTable>();
    for (&row, &cause) in &causes {
        let employer = table.partnership.accounts[&row].company;
        mark(table, row, employer, turn, cause);
    }
    causes.into_keys().collect()
}

/// How a member spent the week.
enum Week {
    /// On the road, or with a request or a load.
    Works,
    /// Held up, or not stepped: the counts stand still.
    Pauses,
    Rests,
}

fn week_of(world: &WorldState, steps: &WorldSteps, row: i32) -> Week {
    let at = row as usize;
    if waits(world, row) {
        Week::Pauses
    } else if steps.travels(at)
        || steps.holds_lot(at)
        || steps.carries(at)
        || row_is_committed(world, row)
    {
        Week::Works
    } else if steps.is_stepped(at) {
        Week::Rests
    } else {
        Week::Pauses
    }
}

/// For room at a shelf, or for the return of clients' goods.
fn waits(world: &WorldState, row: i32) -> bool {
    let table = world.get::<ContractTable>();
    let since = |row| table.exits.rows.get(row)?.waiting_since;
    world
        .get::<AgentTable>()
        .held_arrival(row as usize)
        .is_some()
        || table.custody.pending_rows.contains_key(&row)
        || since(&row).is_some()
}

/// Idle weeks, and weeks in which the row stays below W, of every member at a market.
fn count_weeks(ctx: &mut SimContext, plan: &BTreeMap<i32, i64>) {
    let (world, config) = (&ctx.world, &ctx.services.database.config);
    let steps = WorldSteps::new(ctx);
    let accounts = &world.get::<ContractTable>().partnership.accounts;
    let short = |row: i32| {
        let given = plan.get(&row).copied().unwrap_or(0);
        own_coins(world, row as usize) + given < working_cash(world, config, row)
    };
    let counts: Vec<_> = accounts
        .iter()
        .filter_map(|(&row, account)| match week_of(world, &steps, row) {
            Week::Pauses => None,
            Week::Works => Some((row, (0, 0))),
            Week::Rests if short(row) => Some((row, (account.stalled + 1, account.idle + 1))),
            Week::Rests => Some((row, (0, account.idle + 1))),
        })
        .collect();
    let accounts = &mut ctx.world.get_mut::<ContractTable>().partnership.accounts;
    for (row, (stalled, idle)) in counts {
        let account = accounts.get_mut(&row).expect("a counted member");
        (account.stalled, account.idle) = (stalled, idle);
    }
}

/// The first cause of each member in the order of the enum.
fn causes(ctx: &SimContext) -> BTreeMap<i32, DismissalCause> {
    let (world, config) = (&ctx.world, &ctx.services.database.config);
    let limits = &config.merchant_exits;
    let accounts = &world.get::<ContractTable>().partnership.accounts;
    let owners = accounts.keys().copied().map(Account::Merchant);
    let assets = AssetReader::new(world, ctx.services.get::<NodeTable>(), &[], owners);
    let overdue = overdue_rows(world, config);
    let cause = |row: i32| {
        let account = &accounts[&row];
        let assets = &assets.row(row);
        let loss = RowFigures { account, assets }.loss();
        let limit = working_cash(world, config, row).saturating_mul(limits.loss_limit);
        if loss > 0 && loss >= limit {
            return Some(DismissalCause::Loss);
        }
        if account.stalled >= limits.stall_weeks {
            return Some(DismissalCause::Stall);
        }
        if account.idle >= limits.idle_weeks {
            return Some(DismissalCause::Idle);
        }
        match overdue.get(&row)? {
            BankruptcyCause::Loan => Some(DismissalCause::Loan),
            BankruptcyCause::Bill => Some(DismissalCause::Bill),
            BankruptcyCause::OwnDebt => None,
        }
    };
    let rows = accounts.keys();
    rows.filter_map(|&row| Some((row, cause(row)?))).collect()
}

/// The first mark stays.
pub(crate) fn mark(
    table: &mut ContractTable,
    row: i32,
    employer: i32,
    turn: i32,
    cause: DismissalCause,
) {
    let fresh = Dismissal {
        employer,
        weeks: 0,
        last_week: turn,
        reserve_only_weeks: 0,
        trigger: None,
        pending: false,
        cause,
    };
    let state = table.dismissals.entry(row).or_insert(fresh.clone());
    if state.employer != employer {
        *state = fresh;
    }
    if state.trigger.is_none() {
        (state.trigger, state.cause, state.last_week) = (Some(turn), cause, turn);
    }
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
