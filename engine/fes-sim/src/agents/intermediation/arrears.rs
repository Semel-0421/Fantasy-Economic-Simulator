//! Collect toll, tax and employer operating claims in their weekly order.
use super::creditor_payment::CreditorPayment;
use super::hiring::{
    fund_group_cash_from, pay_from_unit_with, payroll_employer, Conversion, EmployerRows,
};
use super::partnership::call::Funding;
use super::partnership::purse::tagged_debt_paid;
use super::tax::{pay_company_refund, pay_company_tax};
use super::tax_books::purse_currency;
use super::{CarriageTollArrear, Debt, DebtKind};
use crate::agents::companies::is_bankrupt;
use crate::agents::merchants::exits::on_own_account;
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::{principal_within, ExchangePayment, FeePayer};
use crate::economy::CurrencyState;
use crate::probe::Counter;
use crate::stats::{Account, Accrual, TransferKind};
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
use fes_core::Fx;
use std::collections::BTreeMap;

/// Save the detached job's unpaid bills. A company row's remaining toll belongs to its group.
pub(crate) fn record_job_debts(world: &mut WorldState, debts: Vec<Debt>) {
    if debts.is_empty() || world.try_get::<ContractTable>().is_none() {
        return;
    }
    let debts: Vec<_> = debts
        .into_iter()
        .map(|mut debt| {
            if debt.kind == DebtKind::Toll && matches!(debt.debtor, Account::Merchant(_)) {
                if let Some(group) = debt.row.and_then(|row| payroll_employer(world, row)) {
                    debt.debtor = Account::Group(group);
                }
            }
            debt
        })
        .collect();
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .extend(debts);
}

/// A debt of a merchant row on its own account: the row has served it right after it acted.
pub(crate) fn owed_on_own_account(world: &WorldState, debt: &Debt) -> bool {
    matches!(debt.debtor, Account::Merchant(row) if on_own_account(world, row))
}

/// The insurance claims, agency commissions and advance refunds of companies of earlier weeks. They
/// are paid before the week's tax books are read, because the creditor of the first two earns them
/// when it receives them. A row refunds an advance with its own debts.
pub(crate) fn collect_claims(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) {
    let table = world.try_get::<ContractTable>();
    let is_claim = |debt: &Debt| match debt.kind {
        DebtKind::Claim | DebtKind::Commission => true,
        DebtKind::AdvanceRefund => matches!(debt.debtor, Account::Group(_)),
        _ => false,
    };
    if table.is_some_and(|table| table.intermediation.debts.iter().any(is_claim)) {
        collect_due(world, nodes, conversion, |debt, week| {
            is_claim(debt) && debt.accrual_turn < week
        });
    }
}

/// Tolls, and the taxes of earlier weeks. They are paid after the week's tax books are read,
/// because a toll is deducted when it accrues.
/// Returns principal discharged in the obligations' currencies.
pub(crate) fn collect_arrears(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) -> i64 {
    collect_due(world, nodes, conversion, |debt, week| {
        match debt.kind.collection_kind() {
            DebtKind::Toll => true,
            DebtKind::Tax | DebtKind::TaxRefund | DebtKind::SeveranceTax => {
                debt.accrual_turn < week
            }
            _ => false,
        }
    })
}

/// Collect each debtor's due claims, oldest accrual first, then by creditor treasury.
fn collect_due(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    is_due: impl Fn(&Debt, i32) -> bool,
) -> i64 {
    if world.try_get::<ContractTable>().is_none() {
        return 0;
    }
    let week = world.get::<SimClock>().turn;
    let (mut debts, links) = take_tolls(world.get_mut::<ContractTable>());
    let ordinary = debts.len() - links.len();
    let mut order: Vec<_> = debts
        .iter()
        .enumerate()
        .filter(|(_, debt)| {
            debt.outstanding > 0
                && !owed_on_own_account(world, debt)
                && !paid_by_rank(world, debt)
                && is_due(debt, week)
        })
        .map(|(index, debt)| {
            (
                debt.debtor,
                debt.accrual_turn,
                debt.creditor,
                debt.row,
                index,
            )
        })
        .collect();
    order.sort();
    world
        .probe()
        .count(Counter::TaxArrearClaims, order.len() as u64);
    let mut discharged = 0;
    // Claims are paid in cash only, so the payroll rows of every debtor group stay as built.
    let rows = (!order.is_empty()).then(|| EmployerRows::build(world));
    for (_, _, _, _, index) in order {
        let debt = &debts[index];
        let link = index
            .checked_sub(ordinary)
            .and_then(|offset| links.get(offset));
        let first = world.journal.records().len();
        let claim = (debt, link.is_some());
        let funding = Funding::Rows {
            index: rows.as_ref(),
            taken: &debts,
        };
        let principal = pay_claim(world, nodes, conversion, claim, funding);
        if let Some(link) = link {
            let end = world.journal.records().len();
            world.journal.link_carriage(first..end, &[*link]);
        }
        tagged_debt_paid(world, debt, principal);
        debts[index].outstanding -= principal;
        discharged += principal;
    }
    let tagged = debts.split_off(ordinary);
    debts.retain(|debt| debt.outstanding > 0);
    let table = world.get_mut::<ContractTable>();
    table.intermediation.debts = debts;
    restore_linked_tolls(table, tagged, links);
    discharged
}

/// Both weekly collections of arrears: the rows' own debts, then those of companies.
#[cfg(test)]
pub(crate) fn collect_toll_arrears(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) -> i64 {
    use crate::agents::merchants::exits::own_debts::collect_from_rows;
    collect_from_rows(world, nodes, conversion) + collect_arrears(world, nodes, conversion)
}

/// `funding` brings the coins a company misses.
pub(super) fn pay_claim(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (debt, linked_toll): (&Debt, bool),
    funding: Funding,
) -> i64 {
    let kind = match debt.kind.collection_kind() {
        DebtKind::TaxRefund => return pay_company_refund(world, nodes, conversion, debt),
        DebtKind::Tax => return pay_company_tax(world, nodes, conversion, debt, funding),
        DebtKind::SeveranceTax => {
            return crate::agents::income_tax::pay_severance_tax_arrears(
                world, nodes, conversion, debt,
            );
        }
        DebtKind::Claim => return pay_insurance_claim(world, nodes, conversion, debt, funding),
        DebtKind::Commission => {
            let terms = (debt, TransferKind::AgencyCommission);
            return pay_party(world, nodes, conversion, terms, funding);
        }
        DebtKind::AdvanceRefund => {
            let terms = (debt, TransferKind::Withdraw);
            return pay_party(world, nodes, conversion, terms, funding);
        }
        DebtKind::Toll
            if linked_toll || matches!(debt.debtor, Account::Group(_) | Account::Facility(_)) =>
        {
            TransferKind::ShipperToll
        }
        DebtKind::Toll => TransferKind::RoadToll,
        _ => unreachable!("claim outside the weekly collector"),
    };
    let first = world.journal.records().len();
    let paid = pay_from_unit_with(world, nodes, Some(conversion), debt, kind, funding);
    super::tax::defer_tax_fx_fee(world, first);
    paid
}

/// Pays another party in its coins, with the exchange fee on top.
fn pay_party(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (debt, kind): (&Debt, TransferKind),
    funding: Funding,
) -> i64 {
    let owed = (debt.outstanding, debt.currency);
    let payment = CreditorPayment::new(world, nodes, debt.creditor, owed);
    let from = purse_currency(world, nodes, debt.debtor);
    if let (Account::Group(company), Some(from)) = (debt.debtor, from) {
        let cost = payment.cost_now(world, conversion, from);
        fund_group_cash_from(world, nodes, funding, (company, from, cost));
    }
    let parties = (debt.debtor, kind);
    let paid = payment.pay(world, nodes, conversion, parties, i64::MAX);
    paid.discharged
}

/// The insurer pays the claim in its currency and with the exchange fee out of it, as when a claim
/// is paid at once. A rest that buys the insured no coin is written off;
/// without a rate the claim waits.
fn pay_insurance_claim(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    debt: &Debt,
    funding: Funding,
) -> i64 {
    let Some(to) = purse_currency(world, nodes, debt.creditor) else {
        return 0;
    };
    let rates = world.get::<CurrencyState>();
    let rate = rates.rate(debt.currency as usize, to as usize);
    if rate <= Fx::ZERO {
        return 0;
    }
    let fee_rate = match debt.currency == to {
        true => Fx::ZERO,
        false => conversion.fee_rate,
    };
    let principal = principal_within(debt.outstanding, fee_rate);
    let week = world.get::<SimClock>().turn;
    if rate.mul_int(principal) == 0 {
        world.journal.accrue(Accrual {
            week,
            payer: debt.debtor,
            payee: debt.creditor,
            amount: debt.outstanding,
            kind: TransferKind::WriteOff,
        });
        return debt.outstanding;
    }
    let pair = (debt.currency, to);
    if let Account::Group(company) = debt.debtor {
        let limit = conversion.budget.source_limit_now(world, pair, rate);
        let payable = principal.min(limit);
        let debit = payable + fee_rate.mul_int(payable);
        fund_group_cash_from(world, nodes, funding, (company, debt.currency, debit));
    }
    let payment = ExchangePayment {
        pair,
        payer: debt.debtor,
        payee: debt.creditor,
        amount: principal,
        destination_limit: i64::MAX,
        rate,
        fee_rate,
        fee_payer: FeePayer::Payer,
        kind: TransferKind::Claim,
        turn: week,
    };
    let fill = conversion.budget.convert_and_pay(world, payment);
    fill.map_or(0, |fill| fill.source + fill.fee)
}

pub(super) fn operating_cost_kind(kind: DebtKind) -> Option<TransferKind> {
    match kind {
        DebtKind::EmployerUpkeep => Some(TransferKind::Upkeep),
        DebtKind::EmployerRouteFee => Some(TransferKind::RouteFee),
        _ => None,
    }
}

/// R-38 follows current payroll and the toll and tax collectors. The order of entries in the
/// saved debt ledger breaks same-week ties. Expense principal was recognized at accrual.
pub(crate) fn collect_operating_arrears(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) {
    let week = world.get::<SimClock>().turn;
    if world.try_get::<ContractTable>().is_none() {
        return;
    }
    let mark = world.probe().timer();
    let table = world.get_mut::<ContractTable>();
    let mut debts = std::mem::take(&mut table.intermediation.debts);
    let mut order: Vec<_> =
        debts
            .iter()
            .enumerate()
            .filter_map(|(index, debt)| {
                let kind = operating_cost_kind(debt.kind)?;
                let due = debt.accrual_turn < week && debt.outstanding > 0;
                (due && !owed_on_own_account(world, debt) && !paid_by_rank(world, debt))
                    .then_some((debt.accrual_turn, index, kind))
            })
            .collect();
    order.sort_by_key(|&(accrued, _, _)| accrued);
    world.probe().stop("operating_arrears/order", mark);
    world
        .probe()
        .count(Counter::OperatingArrearsDebts, order.len() as u64);
    let rows = EmployerRows::build(world);
    for (_, index, kind) in order {
        let debt = &debts[index];
        let first = world.journal.records().len();
        let mark = world.probe().timer();
        let funding = Funding::indexed(&rows, &debts);
        let paid = pay_from_unit_with(world, nodes, Some(conversion), debt, kind, funding);
        tagged_debt_paid(world, debt, paid);
        debts[index].outstanding -= paid;
        world.probe().stop("operating_arrears/pay", mark);
        let mark = world.probe().timer();
        super::tax::defer_tax_fx_fee(world, first);
        world.probe().stop("operating_arrears/defer_fx_fee", mark);
    }
    let mark = world.probe().timer();
    debts.retain(|debt| debt.outstanding > 0);
    world.get_mut::<ContractTable>().intermediation.debts = debts;
    world.probe().stop("operating_arrears/retain", mark);
}

/// Clear the residue after final employer liquidation has paid each priority rank.
pub fn write_off_operating_arrears(world: &mut WorldState, group: i32) {
    let debtor = Account::Group(group);
    let week = world.get::<SimClock>().turn;
    let debts = &mut world.get_mut::<ContractTable>().intermediation.debts;
    let mut write_offs = BTreeMap::<_, i64>::new();
    debts.retain(|debt| {
        if debt.debtor != debtor || operating_cost_kind(debt.kind).is_none() {
            return true;
        }
        *write_offs
            .entry((debt.creditor, debt.currency))
            .or_default() += debt.outstanding;
        false
    });
    for ((payee, _), amount) in write_offs {
        world.journal.accrue(Accrual {
            week,
            payer: debtor,
            payee,
            amount,
            kind: TransferKind::WriteOff,
        });
    }
}

pub(crate) fn take_tolls(table: &mut ContractTable) -> (Vec<Debt>, Vec<(i32, i32)>) {
    let mut debts = std::mem::take(&mut table.intermediation.debts);
    let mut links = Vec::new();
    for (&contract, progress) in &mut table.carriage_progress {
        for arrear in progress.toll_arrears.drain(..) {
            links.push((contract, arrear.dispatch));
            debts.push(arrear.debt);
        }
    }
    (debts, links)
}

pub(crate) fn restore_linked_tolls(
    table: &mut ContractTable,
    debts: Vec<Debt>,
    links: Vec<(i32, i32)>,
) {
    for (debt, (contract, dispatch)) in debts.into_iter().zip(links) {
        if debt.outstanding > 0 {
            table
                .carriage_progress
                .get_mut(&contract)
                .unwrap()
                .toll_arrears
                .push(CarriageTollArrear { dispatch, debt });
        }
    }
}

/// A debt with the contract and dispatch of its toll, if it is one.
pub(crate) type LinkedDebt = (Debt, Option<(i32, i32)>);

/// Records detached debts under a new debtor.
pub(crate) fn attach_debts(table: &mut ContractTable, detached: Vec<LinkedDebt>, debtor: Account) {
    let (mut tolls, mut links) = (vec![], vec![]);
    for (debt, link) in detached {
        let debt = Debt { debtor, ..debt };
        match link {
            Some(link) => {
                tolls.push(debt);
                links.push(link);
            }
            None => table.intermediation.debts.push(debt),
        }
    }
    restore_linked_tolls(table, tolls, links);
}

/// A retained company pays by rank in `pay_retained`, a bankrupt one at its end.
fn paid_by_rank(world: &WorldState, debt: &Debt) -> bool {
    let estates = &world.get::<ContractTable>().intermediation.company_estates;
    let by_rank = |group| estates.contains_key(&group) || is_bankrupt(world, group);
    matches!(debt.debtor, Account::Group(group) if by_rank(group))
}

#[cfg(test)]
pub(crate) mod claim_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::facilities::OWNER_NPC;
    use crate::agents::groups::KIND_TRADING_COMPANY;
    use crate::agents::{AgentTable, GroupTable};
    use crate::economy::settlement::exchange::ExchangeBudget;
    use crate::world::node_currency;
    use crate::SimClock;
    use fes_core::{testing::flat_free_data_dir, Fx, WorldLevel};
    use fes_data::{FileDataSource, MapDef, SimulationConfig};

    #[test]
    fn operating_arrears_follow_senior_toll_and_survive_exit_until_final_write_off() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        let home = nodes.level_start(WorldLevel::City);
        let group = world
            .get_mut::<GroupTable>()
            .add(KIND_TRADING_COMPANY, home, -1, 6, false);
        let debtor = Account::Group(group);
        let household = Account::Households(world.household_account_node(home));
        let currency = node_currency(nodes, home);
        let claim = |kind, accrual_turn, outstanding| Debt {
            debtor,
            creditor: household,
            currency,
            kind,
            accrual_turn,
            row: Some(0),
            outstanding,
        };
        let toll = Debt {
            creditor: Account::InternationalReserve(currency),
            ..claim(DebtKind::Toll, 0, 4)
        };
        // The earlier claim and then the first-inserted same-week claim have priority.
        world.get_mut::<ContractTable>().intermediation.debts = vec![
            claim(DebtKind::EmployerRouteFee, 1, 3),
            claim(DebtKind::EmployerUpkeep, 0, 1),
            claim(DebtKind::EmployerUpkeep, 1, 3),
            toll,
            claim(DebtKind::EmployerRouteFee, 2, 3),
        ];
        world.get_mut::<SimClock>().turn = 2;
        world.journal.clear();
        let mut budget = ExchangeBudget::take(world);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };
        assert_eq!(collect_arrears(world, nodes, &mut conversion), 4);
        collect_operating_arrears(world, nodes, &mut conversion);
        let remaining = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(
            remaining,
            &[
                claim(DebtKind::EmployerRouteFee, 1, 2),
                claim(DebtKind::EmployerUpkeep, 1, 3),
                claim(DebtKind::EmployerRouteFee, 2, 3),
            ]
        );
        let kinds: Vec<_> = world
            .journal
            .records()
            .iter()
            .map(|entry| entry.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                TransferKind::ShipperToll,
                TransferKind::Upkeep,
                TransferKind::RouteFee
            ]
        );

        write_off_operating_arrears(world, group);
        write_off_operating_arrears(world, group);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
        assert_eq!(
            world.journal.accruals(),
            &[Accrual {
                week: 2,
                payer: debtor,
                payee: household,
                amount: 8,
                kind: TransferKind::WriteOff,
            }]
        );
        budget.put_back(world);
    }

    #[test]
    fn member_row_toll_is_owed_and_collected_by_its_company() {
        let source = FileDataSource::new(flat_free_data_dir());
        let nodes = crate::world::build_nodes(
            &MapDef::load(&source).unwrap(),
            &SimulationConfig::defaults(),
        )
        .unwrap();
        let home = nodes.level_start(WorldLevel::City);
        let mut groups = GroupTable::default();
        groups.add(KIND_TRADING_COMPANY, home, -1, 2, false);
        let mut banks = crate::agents::BankState::new(1, 1);
        banks.reserve[0] = 0;
        let mut world = WorldState::new();
        world.add(SimClock::default()).unwrap();
        world.add(groups).unwrap();
        world
            .add(AgentTable {
                owner: vec![OWNER_NPC; 2],
                home: vec![home; 2],
                node: vec![home; 2],
                group: vec![0; 2],
                cash: vec![4, 9],
                ..Default::default()
            })
            .unwrap();
        world.add(ContractTable::default()).unwrap();
        world.add(banks).unwrap();
        let toll = Debt {
            debtor: Account::Merchant(1),
            creditor: Account::BankReserve(0),
            currency: node_currency(&nodes, home),
            kind: DebtKind::Toll,
            accrual_turn: 0,
            row: Some(1),
            outstanding: 7,
        };
        record_job_debts(&mut world, vec![toll.clone()]);
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(debts[0].debtor, Account::Group(0));

        let mut budget = ExchangeBudget::new(&[0]);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };
        assert_eq!(collect_toll_arrears(&mut world, &nodes, &mut conversion), 7);
        assert_eq!(world.get::<GroupTable>().cash[0], 0);
        assert_eq!(world.get::<AgentTable>().cash, [0, 8]);
        assert_eq!(world.get::<crate::agents::BankState>().reserve[0], 7);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
        let legs: Vec<_> = world
            .journal
            .records()
            .iter()
            .map(|record| (record.payer, record.payee, record.amount, record.kind))
            .collect();
        assert_eq!(
            legs,
            [
                (
                    Account::Merchant(0),
                    Account::Group(0),
                    4,
                    TransferKind::InternalFunding
                ),
                (
                    Account::Merchant(1),
                    Account::Group(0),
                    1,
                    TransferKind::InternalFunding
                ),
                (
                    Account::Group(0),
                    Account::BankReserve(0),
                    7,
                    TransferKind::ShipperToll
                ),
            ]
        );
    }
}
