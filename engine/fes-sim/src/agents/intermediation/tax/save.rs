use super::{
    taxable_actor, CompanyTaxLedger, NationalTaxRate, TaxJurisdictionPeriod, TaxPeriodKey,
};
use crate::agents::intermediation::state::{Reader, Wire, Writer};
use crate::clock::WEEKS_PER_QUARTER;
use fes_core::io::IoError;
use std::collections::BTreeMap;

impl CompanyTaxLedger {
    pub(crate) fn write_extension(&self, writer: &mut Writer) {
        self.rates.write(writer);
        self.periods.write(writer);
        if self.has_deferred_retirement() {
            let kept: Vec<_> = self.kept_accruals().collect();
            i32::try_from(kept.len())
                .expect("saved obligations count")
                .write(writer);
            for entry in kept {
                entry.write(writer);
            }
        } else {
            self.accruals.write(writer);
        }
        self.vehicle_books.write(writer);
        self.quarter_payments.write(writer);
        self.settled_week.write(writer);
        self.pending_fx_fees.write(writer);
        self.pending_quarter.write(writer);
        if self.has_allotment_state() {
            self.allotment.write(writer);
        }
    }

    pub(crate) fn write_parts(&self, writer: &mut Writer) {
        self.parts.write(writer);
    }

    /// Follows the extension since version 17 of the contracts, first `in_millionths`.
    pub(crate) fn read_parts(
        &mut self,
        reader: &mut Reader,
        in_millionths: bool,
    ) -> Result<(), IoError> {
        self.parts = Wire::read(reader)?;
        if in_millionths {
            let parts = self.parts.values_mut();
            parts.for_each(|part| *part = part.in_billionths());
        }
        let sound = self.parts.iter().all(|(key, part)| {
            key.quarter >= 0 && self.periods.contains_key(&key.period) && part.is_sound()
        });
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }

    pub(crate) fn read_extension(reader: &mut Reader, allotment: bool) -> Result<Self, IoError> {
        let ledger = Self {
            rates: Wire::read(reader)?,
            periods: Wire::read(reader)?,
            accruals: Wire::read(reader)?,
            vehicle_books: Wire::read(reader)?,
            quarter_payments: Wire::read(reader)?,
            parts: Default::default(),
            capitalized: Default::default(),
            settled_week: Wire::read(reader)?,
            pending_fx_fees: Wire::read(reader)?,
            pending_quarter: Wire::read(reader)?,
            allotment: if allotment {
                super::allotment::AllotmentLedger::read(reader)?
            } else {
                Default::default()
            },
            retiring: Default::default(),
        };
        if ledger.valid_wire() && ledger.has_allotment_state() == allotment {
            Ok(ledger)
        } else {
            Err(IoError::InvalidLength)
        }
    }

    fn valid_wire(&self) -> bool {
        self.settled_week.is_none_or(|week| week >= 0)
            && self.allotment.valid(self)
            && self.valid_pending_quarter()
            && self.pending_fx_fees.iter().all(|fee| {
                taxable_actor(fee.payer)
                    && fee.week >= 0
                    && (fee.currency as usize) < fee.reference_rates.len()
                    && fee.reference_rates.iter().all(|&rate| rate > 0)
                    && fee.amount > 0
            })
            && valid_schedules(&self.rates)
            && valid_periods(&self.periods)
            && self.accruals.iter().all(|entry| {
                self.valid_entry(entry) && entry.links.windows(2).all(|pair| pair[0] < pair[1])
            })
            && self.valid_books()
            && self.quarter_payments.iter().all(|(key, payments)| {
                key.quarter >= 0
                    && self.periods.contains_key(&key.period)
                    && payments.advances_paid >= 0
                    && payments.assessment.is_none_or(|assessed| assessed >= 0)
            })
    }

    fn valid_pending_quarter(&self) -> bool {
        let Some(pending) = &self.pending_quarter else {
            return true;
        };
        let week = pending.closing_week;
        let first = week - week % WEEKS_PER_QUARTER;
        week >= 0
            && week % WEEKS_PER_QUARTER == WEEKS_PER_QUARTER - 1
            && self.settled_week == Some(week)
            && !pending.profits.is_empty()
            && pending.profits.keys().all(|key| {
                key.start_turn <= week
                    && self
                        .periods
                        .get(key)
                        .is_some_and(|period| period.end_turn.is_none_or(|end| end > first))
            })
    }

    fn valid_books(&self) -> bool {
        self.vehicle_books
            .iter()
            .all(|(&row, book)| row >= 0 && book.is_valid())
    }
}

fn valid_schedules(rates: &BTreeMap<i32, Vec<NationalTaxRate>>) -> bool {
    rates.iter().all(|(&nation, schedule)| {
        nation >= 0
            && !schedule.is_empty()
            && schedule.iter().all(|rate| rate.is_valid())
            && schedule.windows(2).all(|pair| pair[1].follows(pair[0]))
    })
}

fn valid_periods(periods: &BTreeMap<TaxPeriodKey, TaxJurisdictionPeriod>) -> bool {
    let mut previous: Option<(TaxPeriodKey, TaxJurisdictionPeriod)> = None;
    for (&key, &period) in periods {
        if !key.is_valid() || !period.is_valid(key) {
            return false;
        }
        if previous.is_some_and(|(past_key, past)| {
            past_key.taxpayer == key.taxpayer
                && past.end_turn.is_none_or(|end| end > key.start_turn)
        }) {
            return false;
        }
        previous = Some((key, period));
    }
    true
}
