//! Creditor rights and commitments at a founded company's sale limit (NC26).
use crate::agents::intermediation::hiring::lifecycle;
use crate::agents::intermediation::{relocation, DebtKind};
use crate::agents::merchants::exits::estate::{awaits_estate, pass_estate_rights};
use crate::agents::{ContractTable, GroupTable, MoneyOrders};
use crate::stats::Account;
use crate::SimContext;

pub(super) fn pass(ctx: &mut SimContext, group: i32) {
    let world = &mut ctx.world;
    let owner = Account::Group(group);
    let homes = Account::Households(world.get::<GroupTable>().node[group as usize]);
    let Some(table) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    for debt in &mut table.partnership.capital_debts {
        if debt.creditor == owner {
            debt.creditor = homes;
        }
    }
    let tolls = table
        .carriage_progress
        .values_mut()
        .flat_map(|progress| &mut progress.toll_arrears)
        .map(|toll| &mut toll.debt);
    // Refunds are keyed by taxpayer in the allotment ledger. Custody and spin-offs
    // likewise keep the original party until their own settlement.
    for debt in table.intermediation.debts.iter_mut().chain(tolls) {
        if debt.creditor == owner && debt.kind != DebtKind::TaxRefund {
            debt.creditor = homes;
        }
    }
    pass_estate_rights(world, owner, homes);
}

pub(super) fn pending(ctx: &SimContext, group: i32) -> bool {
    let world = &ctx.world;
    let owner = Account::Group(group);
    if world
        .try_get::<MoneyOrders>()
        .is_some_and(|orders| orders.under_way(owner) > 0)
    {
        return true;
    }
    let Some(table) = world.try_get::<ContractTable>() else {
        return false;
    };
    let state = &table.intermediation;
    lifecycle::operating_commitments(ctx, group)
        || lifecycle::holds_receivables(ctx, group)
        || relocation::group_is_relocating(world, group)
        || table
            .partnership
            .capital_debts
            .iter()
            .any(|debt| debt.creditor == owner && debt.outstanding > 0)
        || table
            .carriage_progress
            .values()
            .flat_map(|progress| &progress.toll_arrears)
            .any(|toll| toll.debt.creditor == owner && toll.debt.outstanding > 0)
        || state.escrows.iter().any(|(id, escrow)| {
            escrow.balance > 0
                && (escrow.principal == owner
                    || state.carriage.get(id).is_some_and(|terms| {
                        terms.carrier == owner
                            || terms.replacement.as_ref().is_some_and(|extra| {
                                extra.funder == owner
                                    && extra.freight_deposited - extra.freight_paid
                                        > extra.freight_refunded
                            })
                    }))
        })
        || awaits_estate(table, group)
}
