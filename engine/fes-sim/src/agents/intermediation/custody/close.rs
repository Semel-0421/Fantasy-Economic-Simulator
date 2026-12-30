use super::freight::{begin_return, return_legs, settle_escrow, take_rest};
use super::payment::{settle_claims, settle_debts, settle_rest, Rank, RowPayer};
use super::{Debt, DebtKind};
use crate::agents::intermediation::{agency, SettlementStatus};
use crate::agents::merchants::exits::{estate::ClientGoods, PayRank};
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::probe::Counter;
use crate::stats::Account;
use crate::SimContext;

/// Close the failed row's client obligations and pay the V44 ranks in order.
/// The result indicates whether physical or escrow custody still blocks recapitalization.
pub(crate) fn close(ctx: &mut SimContext, row: i32) -> bool {
    let (clear, due) = ctx.timed("custody/close/prepare", |ctx| prepare_estate(ctx, row));
    ctx.timed("custody/close/settle_estate", |ctx| {
        settle_estate_with(ctx, Some(row), None, due)
    });
    clear
}

/// Pays what custody and the row's group owe for a bankrupt row at one rank. Returns the client
/// claims it wrote off: creditor, currency and amount.
pub(crate) fn settle_rank(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: i32,
    rank: PayRank,
) -> Vec<(Account, i32, i64)> {
    match rank {
        PayRank::Wage => settle_debts(ctx, budget, Some(row), DebtKind::Wage, None),
        PayRank::Client => return settle_claims(ctx, budget, Some(row), None),
        PayRank::Tax => settle_debts(ctx, budget, Some(row), DebtKind::Tax, None),
        PayRank::Operating => settle_rest(ctx, budget, Some(row), None, Rank::Operating),
        PayRank::Credit | PayRank::Capital => {}
    }
    Vec::new()
}

/// Complete client returns and rank ① without consuming funds for later ranks.
pub(crate) fn prepare_company_estate(ctx: &mut SimContext, row: i32) -> bool {
    prepare_estate(ctx, row).0
}

/// `prepare_company_estate`, with the estate's debt ranks when nothing was left to prepare: the
/// read that found no payable debt is then the one `settle_estate` would make, since nothing
/// changed in between.
fn prepare_estate(ctx: &mut SimContext, row: i32) -> (bool, Option<DueRanks>) {
    let table = ctx.world.get::<ContractTable>();
    let agencies: Vec<_> = table
        .intermediation
        .agencies
        .iter()
        .filter_map(|(&id, terms)| {
            (terms.agent_row == row && terms.closed_turn.is_none()).then_some(id)
        })
        .collect();
    let transports = closing_transports(ctx, row);
    let direct_in_transit = table
        .intermediation
        .shipments
        .values()
        .any(|shipment| shipment.carrying_row == row && shipment.direct_facility().is_some());
    if agencies.is_empty()
        && transports.is_empty()
        && !direct_in_transit
        && !table.custody.pending_rows.contains_key(&row)
        && !has_payable_claim(table, row)
    {
        // `has_payable_debt` is exactly "some rank selects a debt" for the row alone.
        let due = DueRanks::of(ctx, Some(row), None);
        #[cfg(feature = "testing")]
        assert_eq!(due.selects_any(), has_payable_debt(ctx, row));
        if !due.selects_any() {
            return (true, Some(due));
        }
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
        escrow_clear &= settle_escrow(ctx, &mut budget, id) || !escrow_waits(ctx, id);
    }
    budget.put_back(&mut ctx.world);
    (returned && escrow_clear && !direct_in_transit, None)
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
    !closing_transports(ctx, row).is_empty()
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
    settle_estate_with(ctx, row, company, None);
}

/// `settle_estate` with the debt ranks already read, when the caller has them.
fn settle_estate_with(
    ctx: &mut SimContext,
    row: Option<i32>,
    company: Option<i32>,
    known: Option<DueRanks>,
) {
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    // A debt rank with nothing to pay only drops paid-off debts, so it runs when it selects a
    // debt or a paid-off debt is still listed. The custody claims between the ranks leave the
    // debt table alone.
    let counter = match known {
        Some(_) => Counter::CustodyDueReused,
        None => Counter::CustodyDueRescanned,
    };
    ctx.world.probe().count(counter, 1);
    let due = known.unwrap_or_else(|| DueRanks::of(ctx, row, company));
    #[cfg(feature = "testing")]
    assert_eq!(
        due,
        DueRanks::of(ctx, row, company),
        "reused estate debt ranks"
    );
    let mut paid_off = due.paid_off;
    if run_rank(ctx, due.wage || paid_off) {
        settle_debts(ctx, &mut budget, row, DebtKind::Wage, company);
        paid_off = false;
    } else {
        DueRanks::assert_skipped(ctx, row, company, Rank::Wage);
    }
    settle_claims(ctx, &mut budget, row, company);
    if run_rank(ctx, due.client || paid_off) {
        settle_rest(ctx, &mut budget, row, company, Rank::Client);
        paid_off = false;
    } else {
        DueRanks::assert_skipped(ctx, row, company, Rank::Client);
    }
    if run_rank(ctx, due.tax || paid_off) {
        settle_debts(ctx, &mut budget, row, DebtKind::Tax, company);
        paid_off = false;
    } else {
        DueRanks::assert_skipped(ctx, row, company, Rank::Tax);
    }
    if run_rank(ctx, due.operating || paid_off) {
        settle_rest(ctx, &mut budget, row, company, Rank::Operating);
    } else {
        DueRanks::assert_skipped(ctx, row, company, Rank::Operating);
    }
    budget.put_back(&mut ctx.world);
}

fn run_rank(ctx: &SimContext, run: bool) -> bool {
    let counter = if run {
        Counter::CustodyRanksRun
    } else {
        Counter::CustodyRanksSkipped
    };
    ctx.world.probe().count(counter, 1);
    run
}

/// The debts an estate pays by rank; the tolls of carriages only for a company.
fn ledger(ctx: &SimContext, company: Option<i32>) -> impl Iterator<Item = &Debt> {
    let table = ctx.world.get::<ContractTable>();
    let carriages = company.map(|_| table.carriage_progress.values());
    let carriages = carriages.into_iter().flatten();
    let tolls = carriages.flat_map(|progress| &progress.toll_arrears);
    let debts = table.intermediation.debts.iter();
    debts.chain(tolls.map(|arrear| &arrear.debt))
}

/// Which debt ranks of an estate select a debt, and whether a paid-off debt is listed, from one
/// read of the debt table.
#[derive(Default, Debug, PartialEq, Eq)]
struct DueRanks {
    wage: bool,
    client: bool,
    tax: bool,
    operating: bool,
    paid_off: bool,
}

impl DueRanks {
    fn of(ctx: &SimContext, row: Option<i32>, company: Option<i32>) -> Self {
        let payer = row.map(|row| RowPayer::of(ctx, row));
        let mut due = Self::default();
        let company_debtor = company.map(Account::Group);
        for debt in ledger(ctx, company) {
            due.paid_off |= debt.outstanding <= 0;
            // Only a debt of the row, its group or the company can be selected by a rank.
            if company_debtor != Some(debt.debtor)
                && !payer.is_some_and(|payer| payer.may_owe(debt))
            {
                Self::assert_unselectable(ctx, payer, company, debt);
                continue;
            }
            due.wage |= selects(ctx, payer, company, Rank::Wage, debt);
            due.client |= selects(ctx, payer, company, Rank::Client, debt);
            due.tax |= selects(ctx, payer, company, Rank::Tax, debt);
            due.operating |= selects(ctx, payer, company, Rank::Operating, debt);
        }
        due
    }

    /// A debt outside the row, its group and the company must be selected by no rank.
    #[cfg(feature = "testing")]
    fn assert_unselectable(
        ctx: &SimContext,
        payer: Option<RowPayer>,
        company: Option<i32>,
        debt: &Debt,
    ) {
        for rank in [Rank::Wage, Rank::Client, Rank::Tax, Rank::Operating] {
            assert!(!selects(ctx, payer, company, rank, debt));
        }
    }

    #[cfg(not(feature = "testing"))]
    #[inline(always)]
    fn assert_unselectable(_: &SimContext, _: Option<RowPayer>, _: Option<i32>, _: &Debt) {}

    fn selects_any(&self) -> bool {
        self.wage || self.client || self.tax || self.operating
    }

    /// The skipped rank would have selected nothing and dropped nothing.
    #[cfg(feature = "testing")]
    fn assert_skipped(ctx: &SimContext, row: Option<i32>, company: Option<i32>, rank: Rank) {
        let payer = row.map(|row| RowPayer::of(ctx, row));
        assert!(
            ledger(ctx, company)
                .all(|debt| { debt.outstanding > 0 && !selects(ctx, payer, company, rank, debt) }),
            "a skipped estate debt rank must have nothing to pay or drop"
        );
    }

    #[cfg(not(feature = "testing"))]
    #[inline(always)]
    fn assert_skipped(_: &SimContext, _: Option<i32>, _: Option<i32>, _: Rank) {}
}

/// Whether the row or the company owes the debt at the rank.
pub(super) fn selects(
    ctx: &SimContext,
    payer: Option<RowPayer>,
    company: Option<i32>,
    rank: Rank,
    debt: &Debt,
) -> bool {
    let by_row = payer.is_some_and(|payer| {
        payer.check(ctx, debt);
        match rank {
            Rank::Wage => payer.owes(DebtKind::Wage, debt),
            Rank::Client => false,
            Rank::Tax => payer.owes(DebtKind::Tax, debt),
            Rank::Operating => payer.operating_cost(debt).is_some(),
        }
    });
    by_row || rank.of_company(debt.kind) && company.map(Account::Group) == Some(debt.debtor)
}

/// Retry only physical returns while a mandatory release waits for the next opening.
pub(crate) fn retry_returns(ctx: &mut SimContext, row: i32) {
    let transports = closing_transports(ctx, row);
    return_transports(ctx, &transports);
}

/// The goods of the row's closed carriages that found no room, as goods of their owners.
pub(crate) fn take_unreturned(ctx: &mut SimContext, row: i32) -> Vec<ClientGoods> {
    let closing = closing_transports(ctx, row).into_iter();
    closing.flat_map(|id| take_rest(ctx, id)).collect()
}

/// Settles what the escrows of closed carriages still hold once no row waits for them.
pub(crate) fn retry_escrows(ctx: &mut SimContext, budget: &mut ExchangeBudget) {
    let table = ctx.world.get::<ContractTable>();
    let open: Vec<i32> = table
        .custody
        .returns
        .keys()
        .copied()
        .filter(|id| table.intermediation.escrows[id].balance > 0 && !escrow_waits(ctx, *id))
        .collect();
    for id in open {
        settle_escrow(ctx, budget, id);
    }
}

/// Whether the row still waits for the settlement of a closed carriage's escrow.
fn escrow_waits(ctx: &SimContext, id: i32) -> bool {
    let table = ctx.world.get::<ContractTable>();
    let limit = ctx.services.database.config.merchant_exits.exit_wait_weeks;
    let closed = table.custody.returns.get(&id);
    closed.is_none_or(|record| ctx.turn() - record.close_turn < limit)
}

fn closing_transports(ctx: &SimContext, row: i32) -> Vec<i32> {
    ctx.world
        .get::<ContractTable>()
        .detailed_carriage
        .iter()
        .filter_map(|(&id, assignment)| {
            is_closing_transport(ctx, id, assignment.row, row).then_some(id)
        })
        .collect()
}

fn is_closing_transport(ctx: &SimContext, id: i32, assigned_row: i32, failed: i32) -> bool {
    if assigned_row != failed {
        return false;
    }
    let table = ctx.world.get::<ContractTable>();
    if table.intermediation.carriage[&id].status != SettlementStatus::Closed {
        return true;
    }
    table.custody.returns.get(&id).is_some_and(|record| {
        record.original_held > record.original_returned
            || record.replacement_held > record.replacement_returned
            || table.intermediation.escrows[&id].balance > 0 && escrow_waits(ctx, id)
    })
}

fn has_payable_claim(table: &ContractTable, row: i32) -> bool {
    table
        .custody
        .claims
        .iter()
        .any(|claim| claim.debt.row == Some(row) && claim.remaining() > 0)
}

/// The full test `prepare_estate` reads from `DueRanks` and `has_payable_claim`.
#[cfg(feature = "testing")]
fn has_payable_debt(ctx: &SimContext, row: i32) -> bool {
    let table = ctx.world.get::<ContractTable>();
    has_payable_claim(table, row) || {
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
        let annual = Debt {
            kind: DebtKind::AnnualTax,
            ..tax.clone()
        };
        ctx.world.get_mut::<ContractTable>().intermediation.debts = vec![tax, wage, annual];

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
        assert_eq!(ctx.world.get::<GroupTable>().cash[group as usize], 0);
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
