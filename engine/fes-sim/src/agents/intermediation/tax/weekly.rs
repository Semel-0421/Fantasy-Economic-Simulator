//! Weekly advances and the quarter close for company-tax principal.
use super::{
    assess_scaled_profit, quarterly_taxpayer, CompanyTaxLedger, PendingTaxFxFee, TaxAccrual,
    TaxAmount, TaxEntryKind, TaxPeriodKey, TaxQuarterKey,
};
use crate::agents::intermediation::arrears::collect_arrears;
use crate::agents::intermediation::hiring::{pay_from_unit, Conversion};
use crate::agents::intermediation::tax_books;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::ContractTable;
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::economy::settlement::exchange::{ExchangePayment, FeePayer};
use crate::economy::CurrencyState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimError;
use fes_core::Fx;
use std::collections::BTreeMap;

type Totals = BTreeMap<TaxPeriodKey, i128>;

pub(crate) fn settle_weekly_company_tax(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) -> Result<(), SimError> {
    let clock = world.get::<SimClock>();
    let (week, quarter_end) = (clock.turn, clock.is_quarter_end());
    let Some(table) = world.try_get::<ContractTable>() else {
        return Ok(());
    };
    let ledger = &table.company_tax;
    if (ledger.periods().is_empty() && ledger.pending_fx_fees.is_empty())
        || ledger.settled_week.is_some_and(|settled| settled >= week)
    {
        collect_arrears(world, nodes, conversion);
        return Ok(());
    }
    tax_books::accrue_week(world, nodes);
    tax_books::accrue_vehicle_depreciation(world, nodes);
    if quarter_end {
        super::scope::accrue_exiting_inventory(world, nodes, week);
    }
    recognize_tax_fx_fees(world, week);
    let ledger = &world.get::<ContractTable>().company_tax;
    let quarter = week / WEEKS_PER_QUARTER;
    let weekly = profit_by_period(ledger, week, week)?;
    let closing = if quarter_end {
        Some(profit_by_period(ledger, quarter * WEEKS_PER_QUARTER, week)?)
    } else {
        None
    };
    collect_arrears(world, nodes, conversion);
    prepay(world, nodes, conversion, week, weekly);
    if let Some(closing) = closing {
        close_quarter(world, nodes, conversion, week, closing);
    }
    world.get_mut::<ContractTable>().company_tax.settled_week = Some(week);
    Ok(())
}

fn recognize_tax_fx_fees(world: &mut WorldState, week: i32) {
    let mut fees =
        std::mem::take(&mut world.get_mut::<ContractTable>().company_tax.pending_fx_fees);
    fees.retain(|fee| {
        if fee.week >= week {
            return true;
        }
        let Some(taxpayer) = quarterly_taxpayer(world, fee.payer, week) else {
            return false;
        };
        let ledger = &mut world.get_mut::<ContractTable>().company_tax;
        if let Some(period) = ledger.period_at(taxpayer, week) {
            let currency = ledger.periods()[&period].currency;
            let debit_rate = Fx::from_raw(fee.reference_rates[fee.currency as usize]);
            let target_rate = Fx::from_raw(fee.reference_rates[currency as usize]);
            let recognized = ledger.accrue(TaxAccrual {
                actor: fee.payer,
                week,
                period,
                currency: fee.currency,
                to_jurisdiction_raw: (debit_rate / target_rate).raw(),
                amount: TaxAmount::from_coins(fee.amount),
                kind: TaxEntryKind::ExchangeFee,
                links: Vec::new(),
            });
            assert!(recognized, "valid tax FX expense");
        }
        false
    });
    world.get_mut::<ContractTable>().company_tax.pending_fx_fees = fees;
}

pub(crate) fn defer_tax_fx_fee(world: &mut WorldState, start: usize) {
    // The exchange primitive posts the fee as the last cash leg of a filled payment.
    let Some(last) = world
        .journal
        .records()
        .get(start..)
        .and_then(|legs| legs.last())
    else {
        return;
    };
    let Account::InternationalReserve(currency) = last.payee else {
        return;
    };
    if last.kind != TransferKind::FxFee {
        return;
    }
    let fee = PendingTaxFxFee {
        payer: last.payer,
        week: last.turn,
        currency,
        amount: last.amount,
        reference_rates: world
            .get::<CurrencyState>()
            .exchange_rate
            .iter()
            .map(|rate| rate.raw())
            .collect(),
    };
    world
        .get_mut::<ContractTable>()
        .company_tax
        .pending_fx_fees
        .push(fee);
}

pub(crate) fn pay_company_tax(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    obligation: &Debt,
) -> i64 {
    let start = world.journal.records().len();
    let paid = pay_from_unit(
        world,
        nodes,
        Some(conversion),
        obligation,
        TransferKind::CompanyTax,
    );
    defer_tax_fx_fee(world, start);
    paid
}

fn profit_by_period(
    ledger: &CompanyTaxLedger,
    from: i32,
    through: i32,
) -> Result<Totals, SimError> {
    let mut totals = Totals::new();
    let overflow = || SimError::Invalid("company-tax profit exceeds the ledger range".into());
    for entry in ledger
        .accruals()
        .iter()
        .filter(|entry| (from..=through).contains(&entry.week))
    {
        let translated = entry
            .amount
            .raw()
            .checked_mul(i128::from(entry.to_jurisdiction_raw))
            .ok_or_else(overflow)?;
        let signed = if entry.kind.is_revenue() {
            translated
        } else {
            -translated
        };
        let total = totals.entry(entry.period).or_default();
        *total = total.checked_add(signed).ok_or_else(overflow)?;
    }
    Ok(totals)
}

fn assessment(raw: i128, rate: i32) -> i64 {
    assess_scaled_profit(raw, i128::from(Fx::ONE_RAW).pow(2), rate)
}

fn prepay(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    week: i32,
    totals: Totals,
) {
    for (period, profit) in totals {
        let record = world.get::<ContractTable>().company_tax.periods()[&period];
        let due = assessment(profit, record.rate_permille);
        if due == 0 {
            continue;
        }
        let key = TaxQuarterKey {
            quarter: week / WEEKS_PER_QUARTER,
            period,
        };
        let obligation = tax_debt(period.taxpayer, record.nation, record.currency, week, due);
        let paid = pay_company_tax(world, nodes, conversion, &obligation);
        world
            .get_mut::<ContractTable>()
            .company_tax
            .quarter_payments
            .entry(key)
            .or_default()
            .advances_paid += paid;
    }
}

fn close_quarter(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    week: i32,
    totals: Totals,
) {
    let ledger = &mut world.get_mut::<ContractTable>().company_tax;
    let quarter = week / WEEKS_PER_QUARTER;
    let funds = close_balances(ledger, quarter, totals);
    for ((taxpayer, nation, currency), net) in funds {
        let net = i64::try_from(net).expect("quarter tax payable fits treasury coins");
        let debt = if net > 0 {
            let mut debt = tax_debt(taxpayer, nation, currency, week, net);
            debt.outstanding -= pay_company_tax(world, nodes, conversion, &debt);
            debt
        } else if net < 0 {
            Debt {
                debtor: Account::BankReserve(nation),
                creditor: taxpayer,
                currency,
                kind: DebtKind::TaxRefund,
                accrual_turn: week,
                row: None,
                outstanding: -net,
            }
        } else {
            continue;
        };
        if debt.outstanding > 0 {
            world
                .get_mut::<ContractTable>()
                .intermediation
                .debts
                .push(debt);
        }
    }
    world
        .get_mut::<ContractTable>()
        .company_tax
        .retain_accruals(|entry| entry.week > week);
}

fn close_balances(
    ledger: &mut CompanyTaxLedger,
    quarter: i32,
    mut totals: Totals,
) -> BTreeMap<(Account, i32, i32), i128> {
    let mut balances = BTreeMap::new();
    for key in ledger
        .quarter_payments
        .keys()
        .filter(|key| key.quarter == quarter)
    {
        totals.entry(key.period).or_default();
    }
    for (period, profit) in totals {
        let record = ledger.periods()[&period];
        let payments = ledger
            .quarter_payments
            .entry(TaxQuarterKey { quarter, period })
            .or_default();
        if payments.assessment.is_some() {
            continue;
        }
        let assessed = assessment(profit, record.rate_permille);
        payments.assessment = Some(assessed);
        *balances
            .entry((period.taxpayer, record.nation, record.currency))
            .or_insert(0) += i128::from(assessed) - i128::from(payments.advances_paid);
    }
    balances
}

fn tax_debt(taxpayer: Account, nation: i32, currency: i32, week: i32, due: i64) -> Debt {
    Debt {
        debtor: taxpayer,
        creditor: Account::BankReserve(nation),
        currency,
        kind: DebtKind::Tax,
        accrual_turn: week,
        row: None,
        outstanding: due,
    }
}

/// The claim is discharged in the original treasury's currency, with any FX fee paid
/// from the recipient's converted proceeds.
pub(crate) fn pay_company_refund(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    debt: &Debt,
) -> i64 {
    let to = node_currency(nodes, debt.creditor.node(world));
    let from = debt.currency;
    if from == to {
        return transfer(
            world,
            debt.debtor,
            debt.creditor,
            debt.outstanding,
            TransferKind::CompanyTaxRefund,
        );
    }
    let rate = world
        .get::<CurrencyState>()
        .rate(from as usize, to as usize);
    let payment = ExchangePayment {
        pair: (from, to),
        payer: debt.debtor,
        payee: debt.creditor,
        amount: debt.outstanding,
        destination_limit: i64::MAX,
        rate,
        fee_rate: conversion.fee_rate,
        fee_payer: FeePayer::Recipient,
        kind: TransferKind::CompanyTaxRefund,
        turn: world.get::<SimClock>().turn,
    };
    let start = world.journal.records().len();
    let paid = conversion
        .budget
        .convert_and_pay(world, payment)
        .map_or(0, |fill| fill.source);
    defer_tax_fx_fee(world, start);
    paid
}

#[cfg(test)]
mod tests;
