use super::freight::{begin_return, return_legs, settle_escrow};
use super::payment::{settle_claims, settle_debts, settle_operating_costs, RowPayer};
use super::DebtKind;
use crate::agents::intermediation::{agency, SettlementStatus};
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::SimContext;

/// Close the failed row's client obligations and pay the V44 ranks in order.
/// The result indicates whether physical or escrow custody still blocks recapitalization.
pub(crate) fn close(ctx: &mut SimContext, row: i32) -> bool {
    let clear = ctx.timed("custody/close/prepare", |ctx| {
        prepare_company_estate(ctx, row)
    });
    ctx.timed("custody/close/settle_estate", |ctx| {
        settle_estate(ctx, Some(row), None)
    });
    clear
}

/// Complete client returns and rank ① without consuming funds for later ranks.
pub(crate) fn prepare_company_estate(ctx: &mut SimContext, row: i32) -> bool {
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
    budget.put_back(&mut ctx.world);
    returned && escrow_clear && !direct_in_transit
}

/// V50 pays old group claims, including arrears for rows already released.
pub(crate) fn settle_company_estate(ctx: &mut SimContext, group: i32, row: i32) {
    debug_assert!(!company_estate_blocked(ctx, row));
    settle_estate(ctx, Some(row), Some(group));
}

/// V44 pays a memberless estate's ranked claims from its own group cash.
pub(crate) fn settle_memberless_estate(ctx: &mut SimContext, group: i32) {
    settle_estate(ctx, None, Some(group));
}

pub(crate) fn company_estate_blocked(ctx: &SimContext, row: i32) -> bool {
    let table = ctx.world.get::<ContractTable>();
    !closing_transports(table, row).is_empty()
        || table
            .intermediation
            .agencies
            .values()
            .any(|terms| terms.agent_row == row && terms.closed_turn.is_none())
        || table
            .intermediation
            .shipments
            .values()
            .any(|shipment| shipment.carrying_row == row && shipment.direct_facility().is_some())
}

fn settle_estate(ctx: &mut SimContext, row: Option<i32>, company: Option<i32>) {
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    settle_debts(ctx, &mut budget, row, DebtKind::Wage, company);
    settle_claims(ctx, &mut budget, row, company);
    settle_debts(ctx, &mut budget, row, DebtKind::Tax, company);
    settle_operating_costs(ctx, &mut budget, row, company);
    budget.put_back(&mut ctx.world);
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
        || {
            let debts = &table.intermediation.debts;
            let payer = (!debts.is_empty()).then(|| RowPayer::of(ctx, row));
            debts.iter().any(|debt| {
                payer.is_some_and(|payer| {
                    payer.check(ctx, debt);
                    payer.owes(DebtKind::Wage, debt)
                        || payer.owes(DebtKind::Tax, debt)
                        || payer.operating_cost(debt).is_some()
                })
            })
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::groups::KIND_CARRIER;
    use crate::agents::intermediation::Debt;
    use crate::agents::{AgentTable, GroupTable};
    use crate::stats::{Account, TransferKind};
    use crate::world::{node_currency, NodeBanks, NodeTable};

    #[test]
    fn memberless_estate_retries_senior_debts_without_using_released_row_cash() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let home = ctx.world.get::<AgentTable>().home[0];
        let nodes = ctx.services.get::<NodeTable>();
        let currency = node_currency(nodes, home);
        let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, home);
        let group = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_CARRIER, home, -1, 5, false);
        ctx.world.get_mut::<AgentTable>().cash[0] = 20;
        ctx.world.journal.clear();
        let wage = Debt {
            debtor: Account::Group(group),
            creditor: Account::Households(home),
            currency,
            kind: DebtKind::Wage,
            accrual_turn: 0,
            row: Some(0),
            outstanding: 6,
        };
        let tax = Debt {
            creditor: Account::BankReserve(nation),
            kind: DebtKind::Tax,
            row: None,
            outstanding: 2,
            ..wage.clone()
        };
        ctx.world.get_mut::<ContractTable>().intermediation.debts = vec![tax, wage];

        settle_memberless_estate(ctx, group);
        let debts = &ctx.world.get::<ContractTable>().intermediation.debts;
        assert_eq!((debts[0].outstanding, debts[1].outstanding), (2, 1));
        assert_eq!(ctx.world.get::<AgentTable>().cash[0], 20);
        assert_eq!(ctx.world.get::<GroupTable>().cash[group as usize], 0);

        ctx.world.get_mut::<GroupTable>().cash[group as usize] = 5;
        settle_memberless_estate(ctx, group);
        assert!(ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .debts
            .is_empty());
        assert_eq!(ctx.world.get::<AgentTable>().cash[0], 20);
        assert_eq!(ctx.world.get::<GroupTable>().cash[group as usize], 2);
        assert_eq!(
            ctx.world.journal.records()[1].kind,
            TransferKind::WeeklyWage
        );
        assert_eq!(
            ctx.world.journal.records()[2].kind,
            TransferKind::CompanyTax
        );
    }
}
