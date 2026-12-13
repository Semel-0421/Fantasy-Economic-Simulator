use super::freight::{begin_return, return_legs, settle_escrow};
use super::payment::{
    due_for_row, operating_cost_for_row, settle_claims, settle_debts, settle_operating_costs,
};
use super::DebtKind;
use crate::agents::intermediation::{agency, SettlementStatus};
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::SimContext;

/// Close the failed row's client obligations and pay the V44 ranks in order.
/// The result indicates whether physical or escrow custody still blocks recapitalization.
pub(crate) fn close(ctx: &mut SimContext, row: i32) -> bool {
    let table = ctx.world.get::<ContractTable>();
    let agencies: Vec<_> = table
        .intermediation
        .agencies
        .iter()
        .filter_map(|(&id, terms)| {
            (terms.agent_row == row && terms.closed_turn.is_none()).then_some(id)
        })
        .collect();
    let transports = closing_transports(table, row);
    let direct_in_transit = table
        .intermediation
        .shipments
        .values()
        .any(|shipment| shipment.carrying_row == row && shipment.direct_facility().is_some());
    if agencies.is_empty()
        && transports.is_empty()
        && !direct_in_transit
        && !has_payable_debt(ctx, row)
        && !table.custody.pending_rows.contains_key(&row)
    {
        return true;
    }
    let now = ctx.turn();
    let table = ctx.world.get_mut::<ContractTable>();
    table.custody.pending_rows.insert(row, now);
    for id in agencies {
        agency::close_insolvent(ctx, id);
    }
    let returned = return_transports(ctx, &transports);
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut escrow_clear = true;
    for id in transports {
        escrow_clear &= settle_escrow(ctx, &mut budget, id);
    }
    settle_debts(ctx, &mut budget, row, DebtKind::Wage);
    settle_claims(ctx, &mut budget, row);
    settle_debts(ctx, &mut budget, row, DebtKind::Tax);
    settle_operating_costs(ctx, &mut budget, row);
    budget.put_back(&mut ctx.world);
    returned && escrow_clear && !direct_in_transit
}

/// Retry only physical returns while a mandatory release waits for the next opening.
pub(crate) fn retry_returns(ctx: &mut SimContext, row: i32) {
    let transports = closing_transports(ctx.world.get::<ContractTable>(), row);
    return_transports(ctx, &transports);
}

fn closing_transports(table: &ContractTable, row: i32) -> Vec<i32> {
    table
        .detailed_carriage
        .iter()
        .filter_map(|(&id, assignment)| {
            is_closing_transport(table, id, assignment.row, row).then_some(id)
        })
        .collect()
}

fn is_closing_transport(table: &ContractTable, id: i32, assigned_row: i32, failed: i32) -> bool {
    if assigned_row != failed {
        return false;
    }
    if table.intermediation.carriage[&id].status != SettlementStatus::Closed {
        return true;
    }
    table.custody.returns.get(&id).is_some_and(|record| {
        record.original_held > record.original_returned
            || record.replacement_held > record.replacement_returned
            || table.intermediation.escrows[&id].balance > 0
    })
}

fn has_payable_debt(ctx: &SimContext, row: i32) -> bool {
    let table = ctx.world.get::<ContractTable>();
    table
        .custody
        .claims
        .iter()
        .any(|claim| claim.debt.row == Some(row) && claim.remaining() > 0)
        || table.intermediation.debts.iter().any(|debt| {
            due_for_row(ctx, row, DebtKind::Wage, debt)
                || due_for_row(ctx, row, DebtKind::Tax, debt)
                || operating_cost_for_row(ctx, row, debt).is_some()
        })
}

fn return_transports(ctx: &mut SimContext, transports: &[i32]) -> bool {
    let mut returned = true;
    for &id in transports {
        if !ctx
            .world
            .get::<ContractTable>()
            .custody
            .returns
            .contains_key(&id)
        {
            begin_return(ctx, id);
        }
        returned &= return_legs(ctx, id);
    }
    returned
}
