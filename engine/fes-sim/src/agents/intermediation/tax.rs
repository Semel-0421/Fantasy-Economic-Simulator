//! Company tax records shared by weekly accrual and asset accounting.

mod allotment;
mod pruning;
mod records;
mod retirement;
mod retiring;
mod save;
mod scope;
mod severance;

use crate::agents::contracts::FacilityRefs;

fn accrual_refs(entry: &TaxAccrual, refs: &mut FacilityRefs<'_>) {
    let TaxAccrual {
        actor,
        week: _,
        period: TaxPeriodKey {
            taxpayer,
            start_turn: _,
        },
        currency: _,
        to_jurisdiction_raw: _,
        kind: _,
        amount: _,
        links: _,
    } = entry;
    refs.account(*actor, "company_tax.accruals.actor");
    refs.account(*taxpayer, "company_tax.accruals.period");
}

fn pending_refs(pending: &PendingTaxQuarter, refs: &mut FacilityRefs<'_>) {
    let PendingTaxQuarter {
        closing_week: _,
        profits,
    } = pending;
    for &TaxPeriodKey {
        taxpayer,
        start_turn: _,
    } in profits.keys()
    {
        refs.account(taxpayer, "company_tax.pending_quarter.profits");
    }
}

impl CompanyTaxLedger {
    pub(crate) fn visit_facility_refs(&self, refs: &mut FacilityRefs<'_>) {
        let Self {
            rates: _, // National policy.
            periods,
            accruals,
            vehicle_books,
            quarter_payments,
            parts,
            capitalized: _, // Transient journal positions, not accounts.
            settled_week: _,
            pending_fx_fees,
            pending_quarter,
            allotment,
            retiring,
        } = self;
        for (
            &TaxPeriodKey {
                taxpayer,
                start_turn: _,
            },
            period,
        ) in periods
        {
            let TaxJurisdictionPeriod {
                nation: _,
                currency: _,
                rate_permille: _,
                end_turn,
            } = period;
            // A closed period survives while evidence or an unsettled portion names it.
            if end_turn.is_none() {
                refs.account(taxpayer, "company_tax.periods.taxpayer");
            }
        }
        for entry in retiring::kept(accruals, retiring) {
            accrual_refs(entry, refs);
        }
        for book in vehicle_books.values() {
            let TaxVehicleBook {
                taxpayer,
                currency: _,
                purchase_turn: _,
                life_weeks: _,
                basis: _,
                depreciated: _,
            } = book;
            refs.account(*taxpayer, "company_tax.vehicle_books.taxpayer");
        }
        for (&TaxQuarterKey { quarter: _, period }, payments) in quarter_payments {
            let TaxQuarterPayments {
                advances_paid: _,
                assessment,
            } = payments;
            if assessment.is_none() {
                refs.account(period.taxpayer, "company_tax.quarter_payments.period");
            }
        }
        for &TaxQuarterKey { quarter: _, period } in parts.keys() {
            refs.account(period.taxpayer, "company_tax.parts.period");
        }
        for fee in pending_fx_fees {
            let PendingTaxFxFee {
                payer,
                week: _,
                currency: _,
                amount: _,
                reference_rates: _,
            } = fee;
            refs.account(*payer, "company_tax.pending_fx_fees.payer");
        }
        if let Some(pending) = pending_quarter {
            pending_refs(pending, refs);
        }
        allotment.visit_facility_refs(refs);
    }
}

#[cfg(test)]
mod tests;
mod undo;
mod weekly;

pub(crate) use allotment::{
    discard_company_tax_allotment, pass_company_tax_allotment, record_company_tax_payment,
};
pub use records::*;
pub(crate) use retirement::SettledAccruals;
pub(crate) use retiring::RetiringAccruals;
pub(crate) use scope::{
    close_entering_facility_annual_windows, facility_groups_returning_to_annual,
    prepare_company_tax_periods, prepare_opening_company_tax_periods, quarterly_taxpayer,
    update_facility_tax_regimes,
};
pub(crate) use severance::settle_severance;
pub(crate) use undo::LedgerUndo;
pub(crate) use weekly::{
    assess_closing_company_tax, assess_continuing_company_tax, assess_final_company_tax,
    defer_tax_fx_fee, pay_company_refund, pay_company_tax, pending_assessment,
    pending_company_taxpayers, retire_closings, settle_weekly_company_tax,
};

use crate::agents::discontent::TaxPart;
use crate::stats::Account;
use crate::world::UndoList;
use fes_core::Fx;
use std::collections::BTreeMap;

/// A taxable amount in Q16 coins. Cash moves only in whole coins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaxAmount(i128);

impl TaxAmount {
    pub const fn from_coins(coins: i64) -> Self {
        Self(coins as i128 * Fx::ONE_RAW as i128)
    }

    pub const fn from_raw(raw: i128) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> i128 {
        self.0
    }
}

/// Apply an exact integer permille rate to positive taxable profit, flooring once.
pub fn assess_company_tax(profit: TaxAmount, rate_permille: i32) -> i64 {
    assess_scaled_profit(profit.raw(), i128::from(Fx::ONE_RAW), rate_permille)
}

fn assess_scaled_profit(raw_profit: i128, scale: i128, rate_permille: i32) -> i64 {
    assert!(valid_rate(rate_permille));
    let raw = raw_profit.max(0);
    let denominator = scale * 1_000;
    let rate = i128::from(rate_permille);
    let coins = (raw / denominator) * rate + (raw % denominator) * rate / denominator;
    i64::try_from(coins).expect("company assessment fits whole treasury coins")
}

/// Saved tax evidence. Cash and the outstanding tax and refund claims stay in the
/// existing journal and debt records.
#[derive(Clone, Debug, Default)]
pub struct CompanyTaxLedger {
    rates: BTreeMap<i32, Vec<NationalTaxRate>>,
    periods: BTreeMap<TaxPeriodKey, TaxJurisdictionPeriod>,
    accruals: UndoList<TaxAccrual>,
    pub vehicle_books: BTreeMap<i32, TaxVehicleBook>,
    pub quarter_payments: BTreeMap<TaxQuarterKey, TaxQuarterPayments>,
    /// What is collected of the tax of a quarter, fixed in its first week with books.
    parts: BTreeMap<TaxQuarterKey, TaxPart>,
    /// This week's postings already carried in a lot's cost basis. Transient, never saved.
    pub(crate) capitalized: super::tax_books::CapitalizedPostings,
    /// The last week whose books were read. Its payments of arrears and advances follow.
    settled_week: Option<i32>,
    pending_fx_fees: Vec<PendingTaxFxFee>,
    pub(in crate::agents::intermediation) pending_quarter: Option<PendingTaxQuarter>,
    allotment: allotment::AllotmentLedger,
    /// Closings' accruals waiting for one retirement pass. Transient, never saved.
    retiring: RetiringAccruals,
}

/// Equality reads the accruals as saved: entries a closing retired are left out.
impl PartialEq for CompanyTaxLedger {
    fn eq(&self, other: &Self) -> bool {
        self.rates == other.rates
            && self.periods == other.periods
            && self.kept_accruals().eq(other.kept_accruals())
            && self.vehicle_books == other.vehicle_books
            && self.quarter_payments == other.quarter_payments
            && self.parts == other.parts
            && self.capitalized == other.capitalized
            && self.settled_week == other.settled_week
            && self.pending_fx_fees == other.pending_fx_fees
            && self.pending_quarter == other.pending_quarter
            && self.allotment == other.allotment
    }
}

impl Eq for CompanyTaxLedger {}

impl CompanyTaxLedger {
    pub(crate) fn deferred_rates_match_currencies(&self, currencies: usize) -> bool {
        self.pending_fx_fees
            .iter()
            .all(|fee| fee.reference_rates.len() == currencies)
    }

    /// Closes the quarter of `week` with a profit whose tax is `coins`, still to be assessed.
    #[cfg(test)]
    pub(crate) fn owe_quarter(&mut self, week: i32, period: TaxPeriodKey, coins: i64) {
        let rate = i64::from(self.periods[&period].rate_permille);
        let profit = TaxAmount::from_coins(coins * 1000 / rate).raw();
        self.settled_week = Some(week);
        self.pending_quarter = Some(PendingTaxQuarter {
            closing_week: week,
            profits: [(period, profit * i128::from(fes_core::Fx::ONE_RAW))].into(),
        });
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.rates.is_empty()
            && self.periods.is_empty()
            && self.kept_accruals().next().is_none()
            && self.vehicle_books.is_empty()
            && self.quarter_payments.is_empty()
            && self.parts.is_empty()
            && self.settled_week.is_none()
            && self.pending_fx_fees.is_empty()
            && self.pending_quarter.is_none()
            && self.allotment.is_empty()
    }

    /// Append a scheduled national rate. Periods retain the rate they were opened with.
    pub fn announce_rate(&mut self, nation: i32, rate: NationalTaxRate) -> bool {
        if nation < 0 || !rate.is_valid() {
            return false;
        }
        let schedule = self.rates.entry(nation).or_default();
        if schedule.last().is_some_and(|&past| !rate.follows(past)) {
            return false;
        }
        schedule.push(rate);
        true
    }

    pub fn national_rates(&self) -> &BTreeMap<i32, Vec<NationalTaxRate>> {
        &self.rates
    }

    /// Use the V35 fallback before the first effective announcement.
    pub fn rate_at(&self, nation: i32, turn: i32, initial_permille: i32) -> i32 {
        self.rates
            .get(&nation)
            .map_or(initial_permille, |schedule| {
                let effective = schedule.partition_point(|rate| rate.effective_turn <= turn);
                schedule[..effective]
                    .last()
                    .map_or(initial_permille, |rate| rate.rate_permille)
            })
    }

    /// Open the next non-overlapping period for a taxpayer.
    pub fn open_period(&mut self, key: TaxPeriodKey, period: TaxJurisdictionPeriod) -> bool {
        if !key.is_valid() || !period.is_valid(key) || period.end_turn.is_some() {
            return false;
        }
        if self
            .last_period_before(key.taxpayer, i32::MAX)
            .is_some_and(|(_, past)| past.end_turn.is_none_or(|end| key.start_turn < end))
        {
            return false;
        }
        self.periods.insert(key, period);
        true
    }

    /// Close an interval at an exclusive boundary without changing existing accruals.
    pub fn close_period(&mut self, key: TaxPeriodKey, end_turn: i32) -> bool {
        let Some(period) = self.periods.get_mut(&key) else {
            return false;
        };
        if period.end_turn.is_some()
            || end_turn < key.start_turn
            || retiring::kept(&self.accruals, &self.retiring)
                .any(|entry| entry.period == key && entry.week >= end_turn)
        {
            return false;
        }
        if end_turn == key.start_turn {
            self.periods.remove(&key);
            self.allotment.periods.remove(&key);
            return true;
        }
        period.end_turn = Some(end_turn);
        true
    }

    #[cfg(feature = "probe")]
    pub(crate) fn census(&self, census: &mut crate::probe::census::Census) {
        let open = self.periods.values().filter(|p| p.end_turn.is_none());
        census.split("company_tax.periods", self.periods.len(), open.count());
        census.room::<TaxAccrual>(
            "company_tax.accruals",
            self.accruals.len(),
            self.accruals.capacity(),
        );
        census.count("company_tax.vehicle_books", self.vehicle_books.len());
        census.count("company_tax.quarter_payments", self.quarter_payments.len());
        census.count(
            "company_tax.allotment_periods",
            self.allotment.periods.len(),
        );
        let rates = self.rates.values().map(Vec::len);
        census.count("company_tax.rates", rates.sum());
    }

    pub fn period_at(&self, taxpayer: Account, turn: i32) -> Option<TaxPeriodKey> {
        let (key, period) = self.last_period_before(taxpayer, turn)?;
        period.covers(key, turn).then_some(key)
    }

    fn last_period_before(
        &self,
        taxpayer: Account,
        turn: i32,
    ) -> Option<(TaxPeriodKey, &TaxJurisdictionPeriod)> {
        if turn < 0 {
            return None;
        }
        let first = TaxPeriodKey {
            taxpayer,
            start_turn: 0,
        };
        let last = TaxPeriodKey {
            taxpayer,
            start_turn: turn,
        };
        self.periods
            .range(first..=last)
            .next_back()
            .map(|(&key, period)| (key, period))
    }

    pub fn periods(&self) -> &BTreeMap<TaxPeriodKey, TaxJurisdictionPeriod> {
        &self.periods
    }

    /// Book one taxable event. Shared dispatch links are evidence on that single entry.
    pub fn accrue(&mut self, mut entry: TaxAccrual) -> bool {
        if !self.valid_entry(&entry) {
            return false;
        }
        entry.links.sort_unstable();
        entry.links.dedup();
        self.accruals.push(entry);
        true
    }

    pub fn accruals(&self) -> &[TaxAccrual] {
        #[cfg(feature = "testing")]
        assert!(
            self.retiring.is_empty(),
            "accruals are read by position only after deferred retirements"
        );
        &self.accruals
    }

    /// Retire entries once their quarter is fixed and reproducible from the settlement.
    pub fn retain_accruals(&mut self, keep: impl FnMut(&TaxAccrual) -> bool) {
        self.retire_deferred();
        self.accruals.retain(keep);
    }

    fn valid_entry(&self, entry: &TaxAccrual) -> bool {
        let Some(period) = self.periods.get(&entry.period) else {
            return false;
        };
        taxable_actor(entry.actor)
            && period.covers(entry.period, entry.week)
            && entry.currency >= 0
            && entry.to_jurisdiction_raw > 0
            && (entry.currency != period.currency || entry.to_jurisdiction_raw == Fx::ONE_RAW)
            && entry.amount.raw() > 0
            && entry
                .links
                .iter()
                .all(|&(contract, dispatch)| contract >= 0 && dispatch >= 0)
    }
}

impl TaxVehicleBook {
    pub fn remaining_book_value(self) -> TaxAmount {
        TaxAmount::from_raw(self.basis.raw() - self.depreciated.raw())
    }

    /// Apply one periodic increment within the saved book's remaining value.
    pub fn record_depreciation(&mut self, amount: TaxAmount) -> bool {
        if !self.is_valid()
            || amount.raw() < 0
            || amount > self.remaining_book_value()
            || self.life_weeks.is_none() && amount.raw() != 0
        {
            return false;
        }
        self.depreciated = TaxAmount::from_raw(self.depreciated.raw() + amount.raw());
        true
    }

    fn is_valid(self) -> bool {
        taxable_actor(self.taxpayer)
            && self.currency >= 0
            && self.purchase_turn >= 0
            && self.life_weeks.is_none_or(|life| life > 0)
            && self.depreciated.raw() >= 0
            && self.depreciated <= self.basis
            && (self.life_weeks.is_some() || self.depreciated.raw() == 0)
    }
}

impl NationalTaxRate {
    fn is_valid(self) -> bool {
        self.announced_turn >= 0
            && self.effective_turn >= self.announced_turn
            && valid_rate(self.rate_permille)
    }

    fn follows(self, past: Self) -> bool {
        self.announced_turn >= past.announced_turn && self.effective_turn > past.effective_turn
    }
}

impl TaxPeriodKey {
    fn is_valid(self) -> bool {
        taxable_actor(self.taxpayer) && self.start_turn >= 0
    }
}

impl TaxJurisdictionPeriod {
    fn is_valid(self, key: TaxPeriodKey) -> bool {
        self.nation >= 0
            && self.currency >= 0
            && valid_rate(self.rate_permille)
            && self.end_turn.is_none_or(|end| end > key.start_turn)
    }

    fn covers(self, key: TaxPeriodKey, turn: i32) -> bool {
        turn >= key.start_turn && self.end_turn.is_none_or(|end| turn < end)
    }
}

fn taxable_actor(account: Account) -> bool {
    matches!(account, Account::Group(id) | Account::Facility(id) | Account::Merchant(id) if id >= 0)
}

fn valid_rate(rate_permille: i32) -> bool {
    rate_permille >= 0
}
