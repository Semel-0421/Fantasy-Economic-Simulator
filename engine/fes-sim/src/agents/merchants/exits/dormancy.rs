//! A bankrupt row whose group cannot pay for a new start rests at home until it can (design 6.6).
use crate::agents::merchants::bankrupt::restart;
use crate::agents::{AgentTable, ContractTable};
use crate::stats::merchant_exits::MerchantExitStats;
use crate::world::WorldState;
use crate::SimContext;

pub(crate) fn is_dormant(world: &WorldState, row: i32) -> bool {
    let rows = &world.get::<ContractTable>().exits.rows;
    rows.get(&row)
        .is_some_and(|record| record.dormant_since.is_some())
}

/// Whether the row takes no new business: it is dormant, or its settlement still waits.
pub(crate) fn rests(world: &WorldState, row: i32) -> bool {
    let table = world.get::<ContractTable>();
    table.custody.pending_rows.contains_key(&row) || is_dormant(world, row)
}

/// Notes a bankruptcy. The first restarts at once, a later one after the wait since the one before.
pub(crate) fn note_bankruptcy(ctx: &mut SimContext, row: i32) {
    let (turn, wait) = (ctx.turn(), exits_config(ctx).restart_wait_weeks);
    let rows = &mut ctx.world.get_mut::<ContractTable>().exits.rows;
    let record = rows.entry(row).or_default();
    let before = record.bankrupt_week.replace(turn);
    record.restart_from = before.map(|week| week.saturating_add(wait));
}

/// The settled row starts again when its wait is over and its group can pay.
pub(crate) fn try_restart(ctx: &mut SimContext, row: i32) -> bool {
    let rows = &ctx.world.get::<ContractTable>().exits.rows;
    let waits = rows.get(&row).and_then(|record| record.restart_from);
    let restarted = waits.is_none_or(|week| week <= ctx.turn()) && restart(ctx, row as usize);
    if restarted {
        end_dormancy(&mut ctx.world, row);
    }
    restarted
}

/// The row goes home with its coins. It costs nothing there and does nothing.
pub(crate) fn enter_dormancy(ctx: &mut SimContext, row: i32) {
    let turn = ctx.turn();
    ctx.world.get_mut::<AgentTable>().send_home(row as usize);
    let rows = &mut ctx.world.get_mut::<ContractTable>().exits.rows;
    rows.entry(row).or_default().dormant_since = Some(turn);
}

pub(crate) fn end_dormancy(world: &mut WorldState, row: i32) {
    let rows = &mut world.get_mut::<ContractTable>().exits.rows;
    if let Some(record) = rows.get_mut(&row) {
        record.dormant_since = None;
    }
}

/// The week's restarts, in row order: a group pays for the first of its rows it can pay for.
pub(crate) fn revive_dormant(ctx: &mut SimContext) {
    let rows = &ctx.world.get::<ContractTable>().exits.rows;
    let dormant = rows
        .iter()
        .filter(|(_, record)| record.dormant_since.is_some());
    let dormant: Vec<i32> = dormant.map(|(&row, _)| row).collect();
    let mut resting = 0;
    for row in dormant {
        resting += usize::from(!try_restart(ctx, row));
    }
    MerchantExitStats::rested(&mut ctx.world, resting);
}

fn exits_config(ctx: &SimContext) -> &fes_data::config::MerchantExits {
    &ctx.services.database.config.merchant_exits
}

#[cfg(test)]
mod tests;
