//! Weekly advances and the quarter close for company-tax principal.
use super::allotment::{self, AssessedPeriod, SettlementKey};
use super::{
    assess_scaled_profit, quarterly_taxpayer, CompanyTaxLedger, PendingTaxFxFee, PendingTaxQuarter,
    SettledAccruals, TaxAccrual, TaxAmount, TaxEntryKind, TaxPeriodKey, TaxQuarterKey,
};
use crate::agents::companies::{is_bankrupt, is_frozen};
use crate::agents::discontent::TaxPart;
use crate::agents::intermediation::arrears::{collect_arrears, collect_claims};
use crate::agents::intermediation::carriage::utilisation::headquarters_in;
use crate::agents::intermediation::hiring::{pay_from_unit_with, Conversion, EmployerRows};
use crate::agents::intermediation::partnership::call::Funding;
use crate::agents::intermediation::tax_books;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::ContractTable;
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::context::Services;
use crate::economy::settlement::exchange::{ExchangePayment, FeePayer};
use crate::economy::CurrencyState;
use crate::parallel::ForkJoin;
use crate::probe::{Counter, Probe};
use crate::stats::{transfer, Account, TransferKind};
use crate::type_map::IntMap;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimError;
use fes_core::Fx;
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

type Totals = BTreeMap<TaxPeriodKey, i128>;

/// `fork` reads this week's journal for the tax books; the result is the same for any count.
pub(crate) fn settle_weekly_company_tax(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    config: &SimulationConfig,
    fork: ForkJoin,
) -> Result<(), SimError> {
    retire_closings(world);
    collect_claims(world, nodes, conversion);
    let clock = world.get::<SimClock>();
    let (week, quarter_end) = (clock.turn, clock.is_quarter_end());
    let Some(table) = world.try_get::<ContractTable>() else {
        return Ok(());
    };
    let ledger = &table.company_tax;
    if (ledger.periods().is_empty() && ledger.pending_fx_fees.is_empty())
        || ledger.settled_week.is_some_and(|settled| settled >= week)
    {
        world.timed("company_tax/arrears", |world| {
            collect_arrears(world, nodes, conversion)
        });
        return Ok(());
    }
    tax_books::accrue_week_on(world, nodes, fork);
    world.timed("company_tax/vehicles", |world| {
        tax_books::accrue_vehicle_depreciation(world, nodes)
    });
    world.timed("company_tax/fx_fees", |world| {
        recognize_tax_fx_fees(world, week)
    });
    world.get_mut::<ContractTable>().company_tax.settled_week = Some(week);
    let ledger = &world.get::<ContractTable>().company_tax;
    let probe = world.probe();
    probe.set(Counter::TaxLedgerAccruals, ledger.accruals().len() as u64);
    let quarter = week / WEEKS_PER_QUARTER;
    let first = quarter * WEEKS_PER_QUARTER;
    let (weekly, quarterly) = probe.time("company_tax/weekly_profit", || {
        let from = quarter_end.then_some(first);
        let result = survey_profit(ledger, week, from, fork, probe);
        #[cfg(feature = "testing")]
        assert_eq!(result, week_and_quarter_profit(ledger, week, from));
        result
    })?;
    probe.count(Counter::TaxPrepayments, weekly.len() as u64);
    let closing = if let Some(mut profits) = quarterly {
        for (key, period) in ledger.periods() {
            if key.start_turn <= week && period.end_turn.is_none_or(|end| end > first) {
                profits.entry(*key).or_default();
            }
        }
        (!profits.is_empty()).then_some(PendingTaxQuarter {
            closing_week: week,
            profits,
        })
    } else {
        None
    };
    world.timed("company_tax/arrears", |world| {
        collect_arrears(world, nodes, conversion)
    });
    world.timed("company_tax/prepay", |world| {
        fix_parts(world, config, week, &weekly);
        prepay(world, nodes, conversion, week, weekly)
    });
    let table = world.get_mut::<ContractTable>();
    let ledger = &mut table.company_tax;
    if closing.is_some() {
        assert!(
            ledger.pending_quarter.is_none(),
            "prior quarter settled at opening"
        );
        ledger.pending_quarter = closing;
    }
    if quarter_end {
        ledger.prune_settled(first);
        table.intermediation.prune_regimes(first);
    }
    Ok(())
}

/// Removes the accruals that closings left in the ledger, in one pass. The quarter opening calls
/// it when its exits end, and at once when an exit fails (no checkpoint may undo the closings);
/// the weekly settlement calls it in case an opening stopped early anyway.
pub(crate) fn retire_closings(world: &mut WorldState) {
    let deferred = world
        .try_get::<ContractTable>()
        .is_some_and(|table| table.company_tax.has_deferred_retirement());
    if deferred {
        world.probe().count(Counter::ClosingRetirementPasses, 1);
        world.timed("company_tax/retire_closings", |world| {
            world
                .get_mut::<ContractTable>()
                .company_tax
                .retire_deferred()
        });
    }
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

/// The fee of a payment made after the week's books were read is deducted in the next week, by the
/// company that owns or employs the payer now. Without one, the yearly books count it in the
/// payer's coins. Before the reading, the books find it in the journal.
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
    let ledger = &world.get::<ContractTable>().company_tax;
    if last.kind != TransferKind::FxFee || ledger.settled_week != Some(last.turn) {
        return;
    }
    let Some(taxpayer) = quarterly_taxpayer(world, last.payer, last.turn) else {
        return;
    };
    let fee = PendingTaxFxFee {
        payer: taxpayer,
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
    funding: Funding,
) -> i64 {
    let start = world.journal.records().len();
    let kind = TransferKind::CompanyTax;
    let paid = pay_from_unit_with(world, nodes, Some(conversion), obligation, kind, funding);
    defer_tax_fx_fee(world, start);
    allotment::record_company_tax_payment(world, nodes, obligation, paid);
    paid
}

/// A period gets one slot on first use. Only the final ordered maps drive payments.
#[derive(Default)]
struct PeriodSums {
    slots: IntMap<(Account, i32), usize>,
    sums: Vec<(TaxPeriodKey, i128, Option<i128>)>,
}

impl PeriodSums {
    fn add(&mut self, key: TaxPeriodKey, signed: i128, current: bool) -> Option<()> {
        let slot = self
            .slots
            .entry((key.taxpayer, key.start_turn))
            .or_insert_with(|| {
                self.sums.push((key, 0, None));
                self.sums.len() - 1
            });
        let (_, total, weekly) = &mut self.sums[*slot];
        if current {
            *weekly = Some(weekly.unwrap_or_default().checked_add(signed)?);
        }
        *total = total.checked_add(signed)?;
        Some(())
    }

    fn finish(self, closing: bool) -> (Totals, Option<Totals>) {
        let mut weekly = Totals::new();
        let mut quarterly = closing.then(Totals::new);
        for (key, total, current) in self.sums {
            let Some(quarter) = &mut quarterly else {
                weekly.insert(key, total);
                continue;
            };
            quarter.insert(key, total);
            if let Some(value) = current {
                weekly.insert(key, value);
            }
        }
        (weekly, quarterly)
    }
}

/// Select and translate company accruals independently. Never combine partial sums:
/// an intermediate checked addition can overflow even when the final sum fits.
fn survey_profit(
    ledger: &CompanyTaxLedger,
    week: i32,
    quarter_from: Option<i32>,
    fork: ForkJoin,
    probe: &Probe,
) -> Result<(Totals, Option<Totals>), SimError> {
    let rows = ledger.accruals();
    let from = quarter_from.unwrap_or(week);
    let closing = quarter_from.is_some();
    let selected = |entry: &&TaxAccrual| (from..=week).contains(&entry.week);
    let translate = |entry: &TaxAccrual| {
        let value = entry
            .amount
            .raw()
            .checked_mul(i128::from(entry.to_jurisdiction_raw))?;
        let signed = if entry.kind.is_revenue() {
            value
        } else {
            -value
        };
        Some((entry.period, signed, closing && entry.week == week))
    };
    let overflow = || SimError::Invalid("company-tax profit exceeds the ledger range".into());
    let mut sums = PeriodSums::default();
    let workers = fork.workers_for(rows.len() / 32768);
    if workers <= 1 {
        probe.count(Counter::ProfitSerial, 1);
        for entry in rows.iter().filter(selected) {
            let (key, signed, current) = translate(entry).ok_or_else(overflow)?;
            sums.add(key, signed, current).ok_or_else(overflow)?;
        }
    } else {
        probe.count(Counter::ProfitParallel, 1);
        let parts = probe.time("company_tax/profit_survey_wall", || {
            fork.map_ranges(
                probe,
                0..rows.len(),
                rows.len().div_ceil(workers),
                |range| {
                    rows[range]
                        .iter()
                        .filter(selected)
                        .map(translate)
                        .collect::<Option<Vec<_>>>()
                },
            )
        });
        for part in parts {
            for (key, signed, current) in part.ok_or_else(overflow)? {
                sums.add(key, signed, current).ok_or_else(overflow)?;
            }
        }
    }
    Ok(sums.finish(closing))
}

#[cfg(feature = "testing")]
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

/// This week's profit and, with `quarter_from`, the profit from that week through this one,
/// summed in one walk of the ledger. Each total adds the same entries in the same order as
/// `profit_by_period` over its own weeks, and an overflow in either is the same error.
#[cfg(feature = "testing")]
fn week_and_quarter_profit(
    ledger: &CompanyTaxLedger,
    week: i32,
    quarter_from: Option<i32>,
) -> Result<(Totals, Option<Totals>), SimError> {
    let Some(from) = quarter_from else {
        return Ok((profit_by_period(ledger, week, week)?, None));
    };
    let (mut weekly, mut quarterly) = (Totals::new(), Totals::new());
    let overflow = || SimError::Invalid("company-tax profit exceeds the ledger range".into());
    for entry in ledger
        .accruals()
        .iter()
        .filter(|entry| (from..=week).contains(&entry.week))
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
        if entry.week == week {
            let total = weekly.entry(entry.period).or_default();
            *total = total.checked_add(signed).ok_or_else(overflow)?;
        }
        let total = quarterly.entry(entry.period).or_default();
        *total = total.checked_add(signed).ok_or_else(overflow)?;
    }
    #[cfg(feature = "testing")]
    assert!(
        Some(&weekly) == profit_by_period(ledger, week, week).ok().as_ref()
            && Some(&quarterly) == profit_by_period(ledger, from, week).ok().as_ref(),
        "the one-walk weekly and quarter profit must match two walks"
    );
    Ok((weekly, Some(quarterly)))
}

fn assessment(raw: i128, rate: i32) -> i64 {
    assess_scaled_profit(raw, i128::from(Fx::ONE_RAW).pow(2), rate)
}

impl CompanyTaxLedger {
    /// What is collected of the tax on a profit of that quarter. A quarter without a part, as in
    /// an older save, pays whole.
    fn collected(&self, key: TaxQuarterKey, profit: i128) -> i64 {
        let due = assessment(profit, self.periods[&key.period].rate_permille);
        self.parts.get(&key).map_or(due, |part| part.of(due))
    }
}

/// A quarter pays by the city where the headquarters stand in its first week with books: neither
/// their move nor a new figure sets its advances apart from its settlement.
fn fix_parts(world: &mut WorldState, config: &SimulationConfig, week: i32, totals: &Totals) {
    let quarter = week / WEEKS_PER_QUARTER;
    for &period in totals.keys() {
        let key = TaxQuarterKey { quarter, period };
        let known = &world.get::<ContractTable>().company_tax.parts;
        let Account::Group(group) = period.taxpayer else {
            continue;
        };
        let seat = headquarters_in(world, group).filter(|_| !known.contains_key(&key));
        if let Some(seat) = seat {
            let part = TaxPart::at(world, config, seat);
            let ledger = &mut world.get_mut::<ContractTable>().company_tax;
            ledger.parts.insert(key, part);
        }
    }
}

fn prepay(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    week: i32,
    totals: Totals,
) {
    // Advances are paid in cash only, so the payroll rows of every taxpayer stay as built.
    let rows = (!totals.is_empty()).then(|| EmployerRows::build(world));
    for (period, profit) in totals {
        let key = TaxQuarterKey {
            quarter: week / WEEKS_PER_QUARTER,
            period,
        };
        let ledger = &world.get::<ContractTable>().company_tax;
        let (record, due) = (ledger.periods()[&period], ledger.collected(key, profit));
        if due == 0 || is_frozen(world, period.taxpayer) {
            continue;
        }
        let obligation = tax_debt(period.taxpayer, record.nation, record.currency, week, due);
        let funding = Funding::Rows {
            index: rows.as_ref(),
            taken: &[],
        };
        let paid = pay_company_tax(world, nodes, conversion, &obligation, funding);
        allotment::hold_advance(world, period, &obligation, paid);
        world
            .get_mut::<ContractTable>()
            .company_tax
            .quarter_payments
            .entry(key)
            .or_default()
            .advances_paid += paid;
    }
}

/// Companies with a frozen assessment at this opening, in stable group order.
pub(crate) fn pending_company_taxpayers(world: &WorldState) -> Vec<i32> {
    let Some(pending) = world
        .try_get::<ContractTable>()
        .and_then(|table| table.company_tax.pending_quarter.as_ref())
    else {
        return Vec::new();
    };
    let mut groups: Vec<_> = pending
        .profits
        .keys()
        .filter_map(|key| match key.taxpayer {
            Account::Group(group) => Some(group),
            _ => None,
        })
        .collect();
    groups.dedup();
    groups
}

/// Assess one pending taxpayer closing in a quarter opening's exits; closure defers the resulting
/// tax payable to V44 rank ④. Returns after-tax profit by original currency, in Q32 coins, for P6.
/// Its retired accruals wait in the ledger for one pass (`CompanyTaxLedger::retire_deferred`), and
/// its final inventory reads only its shelf cells when `services` hold the opening's shelf owner
/// index.
pub(crate) fn assess_closing_company_tax(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    group: i32,
    terms: (bool, bool),
    services: &Services,
) -> Vec<(i32, i128)> {
    let pass = Pass {
        retire: Retire::Defer,
        services: Some(services),
    };
    assess_pending(world, nodes, conversion, group, terms, pass)
}

/// Assess one pending taxpayer that stays in business and pays now. Its accruals stay in the
/// ledger until `settled` retires them.
pub(crate) fn assess_continuing_company_tax(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    group: i32,
    settled: &mut SettledAccruals,
) -> Vec<(i32, i128)> {
    let pass = Pass {
        retire: Retire::Settled(settled),
        services: None,
    };
    assess_pending(world, nodes, conversion, group, (false, false), pass)
}

/// How an assessment retires the taxpayer's accruals of the assessed quarter.
enum Retire<'a> {
    /// Left for the ledger's one retirement pass at the end of a quarter opening's exits.
    Defer,
    /// Left for the continuing companies' batch.
    Settled(&'a mut SettledAccruals),
}

struct Pass<'a> {
    retire: Retire<'a>,
    services: Option<&'a Services>,
}

fn net_of_advances(assessed: i64, advanced: i64) -> i128 {
    i128::from(assessed) - i128::from(advanced)
}

/// What the assessment of the closed quarter would give for a continuing group: tax less the
/// advances paid, by nation and currency. Empty once the group is assessed.
pub(crate) fn pending_assessment(world: &WorldState, group: i32) -> BTreeMap<(i32, i32), i64> {
    let ledger = &world.get::<ContractTable>().company_tax;
    let Some(pending) = &ledger.pending_quarter else {
        return BTreeMap::new();
    };
    let quarter = pending.closing_week / WEEKS_PER_QUARTER;
    let mut due = BTreeMap::<_, i128>::new();
    for (&period, &profit) in &pending.profits {
        if period.taxpayer != Account::Group(group) {
            continue;
        }
        let record = &ledger.periods()[&period];
        let key = TaxQuarterKey { quarter, period };
        let advanced = ledger.quarter_payments.get(&key);
        *due.entry((record.nation, record.currency)).or_default() += net_of_advances(
            ledger.collected(key, profit),
            advanced.map_or(0, |payments| payments.advances_paid),
        );
    }
    due.into_iter()
        .map(|(place, net)| {
            let net = i64::try_from(net).expect("quarter tax payable fits treasury coins");
            (place, net)
        })
        .collect()
}

fn assess_pending(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    group: i32,
    (final_inventory, rank_tax): (bool, bool),
    Pass { retire, services }: Pass,
) -> Vec<(i32, i128)> {
    let rank_tax = rank_tax || is_bankrupt(world, group);
    let taxpayer = Account::Group(group);
    let open_week = world.get::<SimClock>().turn;
    let ledger = &world.get::<ContractTable>().company_tax;
    let Some(pending) = &ledger.pending_quarter else {
        return Vec::new();
    };
    let mut totals: Totals = pending
        .profits
        .iter()
        .filter(|(key, _)| key.taxpayer == taxpayer)
        .map(|(&key, &profit)| (key, profit))
        .collect();
    if totals.is_empty() {
        return Vec::new();
    }
    let week = pending.closing_week;
    debug_assert_eq!(open_week, week + 1);
    let quarter = week / WEEKS_PER_QUARTER;
    if final_inventory {
        world.timed("company_tax/exit_inventory", |world| {
            deduct_final_inventory(world, nodes, (group, services), week, &mut totals)
        });
    }
    let ledger = &mut world.get_mut::<ContractTable>().company_tax;
    let mut funds = BTreeMap::<_, i128>::new();
    let mut parts = BTreeMap::<_, Vec<AssessedPeriod>>::new();
    let mut profits = BTreeMap::<_, i128>::new();
    let scale = i128::from(Fx::ONE_RAW).pow(2);
    for (period, profit) in totals {
        let key = TaxQuarterKey { quarter, period };
        let (record, assessed) = (ledger.periods()[&period], ledger.collected(key, profit));
        let payments = ledger.quarter_payments.entry(key).or_default();
        debug_assert!(payments.assessment.is_none());
        payments.assessment = Some(assessed);
        *profits.entry(record.currency).or_default() += profit - i128::from(assessed) * scale;
        *funds.entry((record.nation, record.currency)).or_insert(0) +=
            net_of_advances(assessed, payments.advances_paid);
        if !ledger.allotment.periods.is_empty() {
            parts
                .entry((record.nation, record.currency))
                .or_default()
                .push(AssessedPeriod {
                    period,
                    assessed,
                    advanced: payments.advances_paid,
                });
        }
    }
    let pending = ledger.pending_quarter.as_mut().unwrap();
    pending.profits.retain(|key, _| key.taxpayer != taxpayer);
    if pending.profits.is_empty() {
        ledger.pending_quarter = None;
    }
    let deferred = matches!(retire, Retire::Defer);
    match retire {
        Retire::Settled(settled) => settled.settle(ledger, taxpayer, week),
        Retire::Defer => ledger.defer_retirement(taxpayer, week),
    }
    if deferred {
        world.probe().count(Counter::ClosingRetirementsDeferred, 1);
    }
    for ((nation, currency), net) in funds {
        let net = i64::try_from(net).expect("quarter tax payable fits treasury coins");
        let key = SettlementKey {
            group,
            week,
            nation,
            currency,
        };
        if let Some(parts) = parts.remove(&(nation, currency)) {
            allotment::settle(world, nodes, key, parts);
        }
        settle_treasury(world, nodes, conversion, key, net, rank_tax);
    }
    profits.into_iter().collect()
}

fn settle_treasury(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    key: SettlementKey,
    net: i64,
    rank_tax: bool,
) {
    let SettlementKey {
        group,
        week,
        nation,
        currency,
    } = key;
    let taxpayer = Account::Group(group);
    let debt = if net > 0 {
        let mut debt = tax_debt(taxpayer, nation, currency, week, net);
        if !rank_tax {
            debt.outstanding -= pay_company_tax(world, nodes, conversion, &debt, Funding::ROWS);
        } else {
            allotment::record_company_tax_payment(world, nodes, &debt, 0);
        }
        debt
    } else if net < 0 {
        let mut debt = Debt {
            debtor: Account::BankReserve(nation),
            creditor: taxpayer,
            currency,
            kind: DebtKind::TaxRefund,
            accrual_turn: week,
            row: None,
            outstanding: -net,
        };
        debt.outstanding -= pay_company_refund(world, nodes, conversion, &debt);
        debt
    } else {
        return;
    };
    if debt.outstanding > 0 {
        world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(debt);
    }
}

fn deduct_final_inventory(
    world: &mut WorldState,
    nodes: &NodeTable,
    (group, services): (i32, Option<&Services>),
    week: i32,
    totals: &mut Totals,
) {
    let ledger = &world.get::<ContractTable>().company_tax;
    let Some(period) = ledger.period_at(Account::Group(group), week) else {
        return;
    };
    let currency = ledger.periods()[&period].currency;
    let deductions = tax_books::take_exit_inventory_in(world, nodes, group, services);
    let rates = world.get::<CurrencyState>();
    for (from, amount) in deductions {
        let rate = rates.rate(from as usize, currency as usize).raw();
        *totals.entry(period).or_default() -= amount.raw() * i128::from(rate);
    }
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
    let released = allotment::release_for_refund(world, debt);
    let paid = pay_company_refund_principal(world, nodes, conversion, debt);
    allotment::record_refund(world, nodes, debt, released, paid);
    paid
}

fn pay_company_refund_principal(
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
mod collection_tests;
#[cfg(test)]
mod founded_tests;
#[cfg(test)]
mod fx_fee_tests;
#[cfg(test)]
mod tests;
