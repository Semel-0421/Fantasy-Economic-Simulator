//! What may hold a row up, and how it ends (design 6.2): a load its shelf has no room for, and
//! goods of clients it cannot return.
use super::estate::{hold_for_clients, ClientGoods};
use crate::agents::cargo::merchant_holder;
use crate::agents::intermediation::{custody, Shipment};
use crate::agents::{AgentTable, CargoTable, ContractTable};
use crate::world::WorldState;
use crate::SimContext;

/// Whether the row has waited `limit` weeks: for room at the shelf it has reached, else for the
/// return of its clients' goods.
pub(crate) fn wait_is_over(world: &WorldState, row: i32, turn: i32, limit: i32) -> bool {
    let rows = &world.get::<ContractTable>().exits.rows;
    let since = world
        .get::<AgentTable>()
        .held_arrival(row as usize)
        .or_else(|| rows.get(&row)?.waiting_since);
    since.is_some_and(|since| turn - since >= limit)
}

/// The arrivals that waited too long end: the row has arrived, and its estate keeps for the owners
/// what does not fit.
pub(crate) fn end_held_arrivals(ctx: &mut SimContext) {
    let (turn, limit) = (ctx.turn(), limit(ctx));
    let agents = ctx.world.get::<AgentTable>();
    let held: Vec<i32> = (0..agents.count())
        .filter(|&at| agents.held_arrival(at).is_some())
        .map(|at| at as i32)
        .filter(|&row| wait_is_over(&ctx.world, row, turn, limit))
        .collect();
    for row in held {
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.stand(row as usize);
        let node = agents.node[row as usize];
        CargoTable::drop_exit_stock(ctx);
        let cargo = ctx.world.get_mut::<CargoTable>();
        let loads = cargo.take_direct_loads(merchant_holder(row));
        let goods = loads.into_iter().filter_map(|(good, lot)| {
            let owner = lot.title()?;
            Some(ClientGoods::new(
                Shipment::DIRECT_FACILITY,
                owner,
                (node, good),
                lot,
            ))
        });
        let goods = goods.collect();
        let shipments = &mut ctx
            .world
            .get_mut::<ContractTable>()
            .intermediation
            .shipments;
        shipments.retain(|_, load| load.carrying_row != row || load.direct_facility().is_none());
        hold_for_clients(ctx, row, goods);
    }
}

/// Ends or continues the row's wait for the return of its clients' goods; whether it is over.
pub(crate) fn custody_wait_ends(ctx: &mut SimContext, row: i32) -> bool {
    let (turn, limit) = (ctx.turn(), limit(ctx));
    let rows = &mut ctx.world.get_mut::<ContractTable>().exits.rows;
    let since = &mut rows.entry(row).or_default().waiting_since;
    since.get_or_insert(turn);
    if !wait_is_over(&ctx.world, row, turn, limit) {
        return false;
    }
    hold_client_goods(ctx, row);
    true
}

/// The row waits for nothing any more.
pub(crate) fn end_wait(world: &mut WorldState, row: i32) {
    let rows = &mut world.get_mut::<ContractTable>().exits.rows;
    if let Some(record) = rows.get_mut(&row) {
        record.waiting_since = None;
    }
}

/// What the row could not return of its clients' goods goes to its estate in their names.
pub(crate) fn hold_client_goods(ctx: &mut SimContext, row: i32) {
    let goods = custody::take_unreturned(ctx, row);
    hold_for_clients(ctx, row, goods);
}

fn limit(ctx: &SimContext) -> i32 {
    ctx.services.database.config.merchant_exits.exit_wait_weeks
}

#[cfg(test)]
mod tests;
