use super::close::selects;
use super::{ClaimCause, CustodyClaim, Debt, DebtKind};
use crate::agents::intermediation::arrears::{
    operating_cost_kind, pay_claim, restore_linked_tolls, take_tolls,
};
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::partnership::call::{
    call_members, has_accounts, pay_from_holders, Funding,
};
use crate::agents::intermediation::partnership::purse::{
    book_move, move_coins, tagged_debt_paid, Purpose, WorldPurse,
};
use crate::agents::intermediation::tax_books::mark_capitalized;
use crate::agents::merchants::exits::rank_of;
use crate::agents::{AgentTable, ContractTable};
use crate::economy::settlement::exchange::{
    source_to_cover, ExchangeBudget, ExchangePayment, FeePayer,
};
use crate::economy::CurrencyState;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use std::ops::Range;

pub(super) fn currency(ctx: &SimContext, account: Account) -> i32 {
    match account {
        Account::ContractEscrow(id) => {
            ctx.world.get::<ContractTable>().intermediation.escrows[&id].currency
        }
        Account::InternationalReserve(currency) => currency,
        _ => node_currency(ctx.services.get::<NodeTable>(), account.node(&ctx.world)),
    }
}

pub(super) fn pay(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    (payer, payee): (Account, Account),
    (due, nominal): (i64, i32),
    kind: TransferKind,
    fee_payer: FeePayer,
) -> i64 {
    if due <= 0 || payer == payee {
        return 0;
    }
    let (from, to) = (currency(ctx, payer), currency(ctx, payee));
    let rates = ctx.world.get::<CurrencyState>();
    let local_due = if nominal == from || nominal == to {
        due
    } else {
        rates.convert(due, nominal as usize, to as usize)
    };
    let received = if from == to {
        transfer(&mut ctx.world, payer, payee, local_due, kind)
    } else {
        let rate = rates.rate(from as usize, to as usize);
        let terms = ExchangePayment {
            pair: (from, to),
            payer,
            payee,
            amount: if nominal == from {
                local_due
            } else {
                source_to_cover(local_due, rate)
            },
            destination_limit: if nominal == from { i64::MAX } else { local_due },
            rate,
            fee_rate: ctx.services.database.config.exchange_fee,
            fee_payer,
            kind,
            turn: ctx.turn(),
        };
        budget
            .convert_and_pay(&mut ctx.world, terms)
            .map_or(0, |fill| {
                if nominal == from {
                    fill.source
                } else {
                    fill.destination
                }
            })
    };
    if nominal == from || nominal == to {
        received
    } else {
        ctx.world
            .get::<CurrencyState>()
            .convert(received, to as usize, nominal as usize)
            .min(due)
    }
}

pub(super) fn group_payer(ctx: &SimContext, row: i32) -> Option<Account> {
    let group = super::super::hiring::payroll_employer(&ctx.world, row)
        .unwrap_or_else(|| ctx.world.get::<AgentTable>().group[row as usize]);
    (group >= 0).then_some(Account::Group(group))
}

/// Who answers for a row's debts, resolved once for one scan of the debt table.
#[derive(Clone, Copy)]
pub(super) struct RowPayer {
    row: i32,
    employer: Option<Account>,
    group: Option<Account>,
}

impl RowPayer {
    pub(super) fn of(ctx: &SimContext, row: i32) -> Self {
        Self {
            row,
            employer: super::super::hiring::payroll_employer(&ctx.world, row).map(Account::Group),
            group: group_payer(ctx, row),
        }
    }

    pub(super) fn owes(&self, kind: DebtKind, debt: &Debt) -> bool {
        let own = debt.debtor == Account::Merchant(self.row);
        if kind == DebtKind::Tax && debt.kind == DebtKind::SeveranceTax {
            return own;
        }
        if debt.kind.collection_kind() != kind {
            return false;
        }
        match kind {
            DebtKind::Wage => self.employs(debt),
            DebtKind::Tax => own || self.group == Some(debt.debtor),
            _ => false,
        }
    }

    pub(super) fn operating_cost(&self, debt: &Debt) -> Option<TransferKind> {
        let kind = operating_cost_kind(debt.kind)?;
        self.employs(debt).then_some(kind)
    }

    /// False only for a debt that neither `owes` nor `operating_cost` can select: those need the
    /// row as debtor or debt row, or the row's group as debtor.
    pub(super) fn may_owe(&self, debt: &Debt) -> bool {
        debt.row == Some(self.row)
            || debt.debtor == Account::Merchant(self.row)
            || self.group == Some(debt.debtor)
    }

    fn employs(&self, debt: &Debt) -> bool {
        debt.row == Some(self.row) && self.employer == Some(debt.debtor)
    }

    /// The per-debt lookups this replaces must give the same answers.
    #[cfg(feature = "testing")]
    pub(super) fn check(&self, ctx: &SimContext, debt: &Debt) {
        for kind in [DebtKind::Wage, DebtKind::Tax] {
            assert_eq!(
                self.owes(kind, debt),
                due_for_row(ctx, self.row, kind, debt)
            );
        }
        assert_eq!(
            self.operating_cost(debt),
            operating_cost_for_row(ctx, self.row, debt)
        );
    }

    #[cfg(not(feature = "testing"))]
    #[inline(always)]
    pub(super) fn check(&self, _ctx: &SimContext, _debt: &Debt) {}
}

#[cfg(feature = "testing")]
fn due_for_row(ctx: &SimContext, row: i32, kind: DebtKind, debt: &Debt) -> bool {
    if kind == DebtKind::Tax && debt.kind == DebtKind::SeveranceTax {
        return debt.debtor == Account::Merchant(row);
    }
    if debt.kind.collection_kind() != kind {
        return false;
    }
    let group = group_payer(ctx, row);
    match kind {
        DebtKind::Wage => {
            debt.row == Some(row)
                && super::super::hiring::payroll_employer(&ctx.world, row).map(Account::Group)
                    == Some(debt.debtor)
        }
        DebtKind::Tax => debt.debtor == Account::Merchant(row) || group == Some(debt.debtor),
        _ => false,
    }
}

pub(super) fn settle_debts(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: Option<i32>,
    rank: DebtKind,
    company: Option<i32>,
) {
    let mut debts = std::mem::take(&mut ctx.world.get_mut::<ContractTable>().intermediation.debts);
    let payer = row.map(|row| RowPayer::of(ctx, row));
    let mut selected: Vec<_> = debts
        .iter()
        .enumerate()
        .filter(|(_, debt)| {
            payer.is_some_and(|payer| {
                payer.check(ctx, debt);
                payer.owes(rank, debt)
            }) || (debt.kind.collection_kind() == rank
                && company.map(Account::Group) == Some(debt.debtor))
        })
        .map(|(index, debt)| (debt.accrual_turn, debt.creditor, debt.currency, index))
        .collect();
    selected.sort();
    for (_, _, _, index) in selected {
        let debt = &debts[index];
        let paid = if rank == DebtKind::Wage {
            pay_wage(ctx, budget, row, debt, &debts)
        } else if debt.kind == DebtKind::SeveranceTax {
            let fee_rate = ctx.services.database.config.exchange_fee;
            let nodes = ctx.services.get::<NodeTable>();
            let mut conversion = Conversion { budget, fee_rate };
            crate::agents::income_tax::pay_severance_tax_arrears(
                &mut ctx.world,
                nodes,
                &mut conversion,
                debt,
            )
        } else {
            let first = ctx.world.journal.records().len();
            let terms = (TransferKind::CompanyTax, FeePayer::Payer);
            let paid = pay_from_estate(ctx, budget, row, debt, terms, &debts);
            super::super::tax::defer_tax_fx_fee(&mut ctx.world, first);
            super::super::tax::record_company_tax_payment(
                &mut ctx.world,
                ctx.services.get::<NodeTable>(),
                debt,
                paid,
            );
            paid
        };
        debts[index].outstanding -= paid;
    }
    debts.retain(|debt| debt.outstanding > 0);
    ctx.world.get_mut::<ContractTable>().intermediation.debts = debts;
}

#[cfg(feature = "testing")]
fn operating_cost_for_row(ctx: &SimContext, row: i32, debt: &Debt) -> Option<TransferKind> {
    let kind = operating_cost_kind(debt.kind)?;
    let employer = super::super::hiring::payroll_employer(&ctx.world, row).map(Account::Group);
    (debt.row == Some(row) && employer == Some(debt.debtor)).then_some(kind)
}

/// The ranks at which an estate pays debts of the ledger; custody claims are kept apart.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rank {
    Wage,
    Client,
    Tax,
    Operating,
}

impl Rank {
    pub(super) fn of_company(self, kind: DebtKind) -> bool {
        match self {
            Self::Wage => kind == DebtKind::Wage,
            Self::Client => matches!(kind, DebtKind::Claim | DebtKind::AdvanceRefund),
            Self::Tax => kind.collection_kind() == DebtKind::Tax,
            Self::Operating => matches!(
                kind,
                DebtKind::EmployerUpkeep
                    | DebtKind::EmployerRouteFee
                    | DebtKind::Toll
                    | DebtKind::Commission
            ),
        }
    }
}

/// Pays the operating costs of the row and what the company owes at the rank, oldest first.
pub(super) fn settle_rest(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: Option<i32>,
    company: Option<i32>,
    rank: Rank,
) {
    let payer = row.map(|row| RowPayer::of(ctx, row));
    let table = ctx.world.get_mut::<ContractTable>();
    // Only a company owes tolls of carriages, at the operating rank.
    let (mut debts, links) = if rank == Rank::Operating && company.is_some() {
        take_tolls(table)
    } else {
        (std::mem::take(&mut table.intermediation.debts), Vec::new())
    };
    let ordinary = debts.len() - links.len();
    let mut order: Vec<_> = (debts.iter().enumerate())
        .filter(|(_, debt)| selects(ctx, payer, company, rank, debt))
        .map(|(index, debt)| (debt.accrual_turn, index))
        .collect();
    order.sort();
    for (_, index) in order {
        let link = index.checked_sub(ordinary).map(|at| links[at]);
        let first = ctx.world.journal.records().len();
        let paid = pay_rest(ctx, budget, row, (&debts[index], link.is_some()), &debts);
        tagged_debt_paid(&mut ctx.world, &debts[index], paid);
        debts[index].outstanding -= paid;
        let end = ctx.world.journal.records().len();
        if let Some(link) = link {
            ctx.world.journal.link_carriage(first..end, &[link]);
        }
        mark_accrued(ctx, first..end);
    }
    let tolls = debts.split_off(ordinary);
    debts.retain(|debt| debt.outstanding > 0);
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.debts = debts;
    restore_linked_tolls(table, tolls, links);
}

fn pay_rest(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: Option<i32>,
    (debt, linked_toll): (&Debt, bool),
    taken: &[Debt],
) -> i64 {
    if let Some(kind) = operating_cost_kind(debt.kind) {
        return pay_from_estate(ctx, budget, row, debt, (kind, FeePayer::Payer), taken);
    }
    let funding = match row {
        Some(_) => Funding::with_taken(taken),
        None => Funding::Own,
    };
    let fee_rate = ctx.services.database.config.exchange_fee;
    let nodes = ctx.services.get::<NodeTable>();
    let conversion = &mut Conversion { budget, fee_rate };
    pay_claim(
        &mut ctx.world,
        nodes,
        conversion,
        (debt, linked_toll),
        funding,
    )
}

/// The payments of costs that were deducted when they accrued.
fn mark_accrued(ctx: &mut SimContext, posted: Range<usize>) {
    use TransferKind::{RouteFee, ShipperToll, Upkeep};
    for index in posted {
        let kind = ctx.world.journal.records()[index].kind;
        if matches!(kind, Upkeep | RouteFee | ShipperToll) {
            mark_capitalized(&mut ctx.world, index..index + 1);
        }
    }
}

fn pay_wage(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: Option<i32>,
    debt: &Debt,
    taken: &[Debt],
) -> i64 {
    let terms = (TransferKind::WeeklyWage, FeePayer::Payer);
    if let Some(row) = row {
        if let Some(company) = calling_company(ctx, debt) {
            return pay_by_call(ctx, budget, company, debt, terms, taken);
        }
        fund_wage_from_row(ctx, budget, row, debt);
    }
    pay(
        ctx,
        budget,
        (debt.debtor, debt.creditor),
        (debt.outstanding, debt.currency),
        terms.0,
        terms.1,
    )
}

/// The debtor when it is a company that calls its members for its debts.
fn calling_company(ctx: &SimContext, debt: &Debt) -> Option<i32> {
    match debt.debtor {
        Account::Group(company) => has_accounts(&ctx.world, company).then_some(company),
        _ => None,
    }
}

/// The company pays after calling all its members, not only the row that is settled.
fn pay_by_call(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    company: i32,
    debt: &Debt,
    (kind, fee_payer): (TransferKind, FeePayer),
    taken: &[Debt],
) -> i64 {
    let own = currency(ctx, debt.debtor);
    let due = debt.outstanding;
    let needed = if own == debt.currency {
        due
    } else {
        let rates = ctx.world.get::<CurrencyState>();
        let rate = rates.rate(own as usize, debt.currency as usize);
        let limit = budget.source_limit((own, debt.currency), rate);
        with_fee(ctx, source_to_cover(due, rate).min(limit))
    };
    let funding = Funding::with_taken(taken);
    let nodes = ctx.services.get::<NodeTable>();
    let purse = &mut WorldPurse {
        world: &mut ctx.world,
    };
    call_members(purse, nodes, funding, (company, own), needed);
    let parties = (debt.debtor, debt.creditor);
    let paid = pay(ctx, budget, parties, (due, debt.currency), kind, fee_payer);
    if own == debt.currency {
        return paid;
    }
    let nodes = ctx.services.get::<NodeTable>();
    let rest = (debt, due - paid);
    paid + pay_from_holders(&mut ctx.world, nodes, funding, rest, kind)
}

fn with_fee(ctx: &SimContext, principal: i64) -> i64 {
    let fee_rate = ctx.services.database.config.exchange_fee;
    principal.saturating_add(fee_rate.mul_int(principal))
}

fn fund_wage_from_row(ctx: &mut SimContext, budget: &mut ExchangeBudget, row: i32, debt: &Debt) {
    let group_currency = currency(ctx, debt.debtor);
    let rate = ctx
        .world
        .get::<CurrencyState>()
        .rate(group_currency as usize, debt.currency as usize);
    let principal = source_to_cover(debt.outstanding, rate);
    let funding = if group_currency == debt.currency {
        principal
    } else {
        with_fee(ctx, principal)
    };
    let funding = Debt {
        creditor: debt.debtor,
        currency: group_currency,
        outstanding: funding,
        ..debt.clone()
    };
    let kind = TransferKind::InternalFunding;
    pay_from_row(ctx, budget, row, &funding, kind, FeePayer::Payer);
}

/// A row's coins for its company: capital returned, whatever account they are posted to.
fn pay_from_row(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: i32,
    debt: &Debt,
    kind: TransferKind,
    fee_payer: FeePayer,
) -> i64 {
    let coins = |ctx: &SimContext| ctx.world.get::<AgentTable>().cash[row as usize];
    let before = coins(ctx);
    let paid = pay(
        ctx,
        budget,
        (Account::Merchant(row), debt.creditor),
        (debt.outstanding, debt.currency),
        kind,
        fee_payer,
    );
    if let Account::Group(company) = debt.debtor {
        let drawn = before - coins(ctx);
        let book = &mut ctx.world.get_mut::<ContractTable>().partnership;
        book_move(book, company, row, drawn, Purpose::CapitalReturn);
    }
    paid
}

fn pay_from_estate(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: Option<i32>,
    debt: &Debt,
    (kind, fee_payer): (TransferKind, FeePayer),
    taken: &[Debt],
) -> i64 {
    let Some(row) = row else {
        return pay(
            ctx,
            budget,
            (debt.debtor, debt.creditor),
            (debt.outstanding, debt.currency),
            kind,
            fee_payer,
        );
    };
    let Account::Group(company) = debt.debtor else {
        return pay_from_row(ctx, budget, row, debt, kind, fee_payer);
    };
    if has_accounts(&ctx.world, company) {
        return pay_by_call(ctx, budget, company, debt, (kind, fee_payer), taken);
    }
    let one_currency = [Account::Merchant(row), debt.debtor]
        .iter()
        .all(|&account| currency(ctx, account) == debt.currency);
    let paid = if one_currency {
        let world = &mut ctx.world;
        let purpose = Purpose::CapitalReturn;
        move_coins(
            &mut WorldPurse { world },
            company,
            row,
            debt.outstanding,
            purpose,
        );
        0
    } else {
        pay_from_row(ctx, budget, row, debt, kind, fee_payer)
    };
    paid + pay(
        ctx,
        budget,
        (debt.debtor, debt.creditor),
        (debt.outstanding - paid, debt.currency),
        kind,
        fee_payer,
    )
}

/// Returns what a failed row leaves unpaid and is written off: creditor, currency and amount.
pub(super) fn settle_claims(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    row: Option<i32>,
    company: Option<i32>,
) -> Vec<(Account, i32, i64)> {
    let mut lost = Vec::new();
    let mut claims = std::mem::take(&mut ctx.world.get_mut::<ContractTable>().custody.claims);
    let mut selected: Vec<_> = claims
        .iter()
        .enumerate()
        .filter(|(_, claim)| {
            claim.remaining() > 0
                && match row {
                    Some(row) => claim.debt.row == Some(row),
                    None => company.map(Account::Group) == Some(claim.debt.debtor),
                }
        })
        .map(|(index, claim)| {
            let debt = &claim.debt;
            (debt.accrual_turn, claim.contract, debt.creditor, index)
        })
        .collect();
    selected.sort();
    for (_, _, _, index) in selected {
        let taken: Vec<Debt> = claims.iter().map(CustodyClaim::open_debt).collect();
        let debt = &taken[index];
        let claim = &mut claims[index];
        let first = ctx.world.journal.records().len();
        let paid = pay_from_estate(
            ctx,
            budget,
            row,
            debt,
            (claim.cause.transfer_kind(), FeePayer::Recipient),
            &taken,
        );
        claim.paid += paid;
        tagged_debt_paid(&mut ctx.world, debt, paid);
        if debt.kind == DebtKind::Shipper {
            let dispatch =
                ctx.world.get::<ContractTable>().carriage_progress[&claim.contract].dispatch;
            let end = ctx.world.journal.records().len();
            ctx.world
                .journal
                .link_carriage(first..end, &[(claim.contract, dispatch)]);
        }
        if row.is_some() && claim.remaining() > 0 {
            lost.push((debt.creditor, debt.currency, claim.remaining()));
            write_off_claim(ctx, claim);
        }
        update_paid_claim(ctx, claim, paid);
        if claim.cause == ClaimCause::Damages && paid > 0 {
            update_agency_relief(ctx.world.get_mut::<ContractTable>(), claim.contract);
        }
    }
    ctx.world.get_mut::<ContractTable>().custody.claims = claims;
    lost
}

/// V34 extinguishes a memberless estate's remaining custody claims at actual closure.
pub(crate) fn write_off_memberless_claims(ctx: &mut SimContext, group: i32) {
    let mut claims = std::mem::take(&mut ctx.world.get_mut::<ContractTable>().custody.claims);
    for claim in claims
        .iter_mut()
        .filter(|claim| claim.debt.debtor == Account::Group(group) && claim.remaining() > 0)
    {
        let (rank, creditor) = (rank_of(claim.debt.kind), claim.debt.creditor);
        MerchantExitStats::lost(&mut ctx.world, rank, creditor, claim.remaining());
        write_off_claim(ctx, claim);
        update_paid_claim(ctx, claim, 0);
    }
    ctx.world.get_mut::<ContractTable>().custody.claims = claims;
}

fn write_off_claim(ctx: &mut SimContext, claim: &mut super::CustodyClaim) {
    let written_off = claim.remaining();
    if written_off > 0 {
        claim.written_off += written_off;
        let week = ctx.turn();
        ctx.world.journal.accrue(Accrual {
            week,
            payer: claim.debt.debtor,
            payee: claim.debt.creditor,
            amount: written_off,
            kind: TransferKind::WriteOff,
        });
    }
}

fn update_agency_relief(table: &mut ContractTable, id: i32) {
    let Some(agency) = super::freight::agency_for_carriage(table, id) else {
        return;
    };
    let Some(value) = table.detailed_carriage[&id].deadline_value.as_ref() else {
        return;
    };
    let Some(record) = table.custody.returns.get(&id) else {
        return;
    };
    let paid = table.carriage_progress[&id].damages_paid;
    let units = crate::economy::settlement::funded_units(i64::from(record.claim_units), |units| {
        crate::agents::intermediation::carriage::settlement::deadline_damages(units as i32, value)
            .is_some_and(|amount| amount <= paid)
    }) as i32;
    let terms = table.intermediation.agencies.get_mut(&agency).unwrap();
    if terms.closed_turn.is_none() {
        terms.cash_compensated_units = terms.cash_compensated_units.max(units);
    }
}

/// Interest paid stays out of the storage costs and the penalty of an agency.
fn update_paid_claim(ctx: &mut SimContext, claim: &super::CustodyClaim, paid: i64) {
    let turn = ctx.turn();
    let table = ctx.world.get_mut::<ContractTable>();
    match claim.cause {
        ClaimCause::Storage => {
            let shelf = table.agency_shelf.get_mut(&claim.contract).unwrap();
            shelf.reimbursement_paid = shelf.reimbursement_due.min(shelf.reimbursement_paid + paid);
        }
        ClaimCause::AgencyPenalty => {
            let agencies = &mut table.intermediation.agencies;
            let balance = &mut agencies.get_mut(&claim.contract).unwrap().penalty_balance;
            *balance = claim.remaining().min(*balance);
        }
        cause => {
            let progress = table.carriage_progress.get_mut(&claim.contract).unwrap();
            let (damages, penalty) = match cause {
                ClaimCause::Damages => {
                    progress.damages_paid += paid;
                    (paid, 0)
                }
                _ => {
                    progress.penalties_paid += paid;
                    (0, paid)
                }
            };
            if paid > 0 {
                table
                    .intermediation
                    .carriage
                    .get_mut(&claim.contract)
                    .unwrap()
                    .settlements
                    .push(super::super::Settlement {
                        turn,
                        currency: claim.debt.currency,
                        units: 0,
                        payment: 0,
                        refund: 0,
                        damages,
                        penalty,
                    });
            }
        }
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::agents::groups::KIND_CARRIER;
    use crate::agents::intermediation::Employment;
    use crate::agents::GroupTable;

    const KINDS: [DebtKind; 12] = [
        DebtKind::Wage,
        DebtKind::Toll,
        DebtKind::Tax,
        DebtKind::SpinOff,
        DebtKind::AdvanceRefund,
        DebtKind::Shipper,
        DebtKind::Consignor,
        DebtKind::TaxRefund,
        DebtKind::EmployerUpkeep,
        DebtKind::EmployerRouteFee,
        DebtKind::SeveranceTax,
        DebtKind::Commission,
    ];

    fn debts(groups: &[i32]) -> Vec<Debt> {
        let mut debtors = vec![Account::Merchant(0), Account::Merchant(1)];
        debtors.extend(groups.iter().map(|&group| Account::Group(group)));
        KINDS
            .into_iter()
            .flat_map(|kind| {
                debtors.iter().flat_map(move |&debtor| {
                    [Some(0), Some(1), None].map(|row| Debt {
                        debtor,
                        creditor: Account::Households(0),
                        currency: 0,
                        kind,
                        accrual_turn: 0,
                        row,
                        outstanding: 1,
                    })
                })
            })
            .collect()
    }

    #[test]
    fn row_payer_matches_the_per_debt_lookups() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let home = ctx.world.get::<AgentTable>().home[0];
        let own = ctx.world.get::<AgentTable>().group[0];
        let groups = ctx.world.get_mut::<GroupTable>();
        let carrier = groups.add(KIND_CARRIER, home, -1, 5, false);
        let employer = groups.add(KIND_CARRIER, home, -1, 5, false);
        let debts = debts(&[own, carrier, employer]);
        let matched = |ctx: &SimContext| {
            let payer = RowPayer::of(ctx, 0);
            let due = |debt: &&Debt| {
                payer.check(ctx, debt);
                payer.owes(DebtKind::Wage, debt)
                    || payer.owes(DebtKind::Tax, debt)
                    || payer.operating_cost(debt).is_some()
            };
            debts.iter().filter(due).count()
        };
        let plain = matched(ctx);
        ctx.world.get_mut::<AgentTable>().group[0] = carrier;
        let carried = matched(ctx);
        let employment = Employment {
            employer,
            pre_hire_group: Some(carrier),
        };
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(0, employment);
        let employed = matched(ctx);
        assert_eq!((plain, carried, employed), (12, 12, 12));
    }
}
