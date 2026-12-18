//! Actual unloads by transport channel. Quarter keys count from the first simulated week.
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::WorldState;
use std::collections::BTreeMap;

const COMPLETE: u32 = (1 << WEEKS_PER_QUARTER) - 1;
const QUARTERS_PER_YEAR: i32 = WEEKS_PER_YEAR / WEEKS_PER_QUARTER;
pub(crate) const UNKNOWN_SOURCE: i32 = -1;

/// Delivery evidence for a freight-service accrual (the journal entry names the parties).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreightDelivery {
    pub contract: i32,
    pub dispatch: i32,
    pub destination: i32,
    pub currency: i32,
    /// Freight newly earned on allowed or compensated losses, with no lot to capitalize.
    pub unallocated_fee: i64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FreightEvidence {
    pub(crate) quarters: BTreeMap<i32, FreightQuarter>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FreightQuarter {
    pub(crate) observed_weeks: u32,
    /// Physical units by (loading market, actual unloading node, good including grade).
    /// Equal endpoint IDs identify goods unloaded back at the shipping market.
    pub delivered: BTreeMap<(i32, i32, i32), i64>,
}

impl FreightQuarter {
    pub fn complete(&self) -> bool {
        self.observed_weeks == COMPLETE
    }
}

impl FreightEvidence {
    /// Missing quarters precede collection or are outside the retained window.
    pub fn quarter(&self, year: i32, quarter: u8) -> Option<&FreightQuarter> {
        if year < 1 || !(1..=QUARTERS_PER_YEAR as u8).contains(&quarter) {
            return None;
        }
        let index = (year - 1)
            .checked_mul(QUARTERS_PER_YEAR)?
            .checked_add(i32::from(quarter - 1))?;
        self.quarters.get(&index)
    }

    pub(crate) fn observe_week(&mut self, turn: i32) {
        let index = turn / WEEKS_PER_QUARTER;
        let oldest = index - super::aggregate::QUARTER_HISTORY as i32;
        self.quarters.retain(|&quarter, _| quarter >= oldest);
        self.quarters.entry(index).or_default().observed_weeks |= 1 << (turn % WEEKS_PER_QUARTER);
    }

    pub(crate) fn record(&mut self, turn: i32, source: i32, destination: i32, good: i32, qty: i64) {
        if qty > 0 {
            let quarter = self.quarters.entry(turn / WEEKS_PER_QUARTER).or_default();
            quarter.observed_weeks |= 1 << (turn % WEEKS_PER_QUARTER);
            *quarter
                .delivered
                .entry((source, destination, good))
                .or_default() += qty;
        }
    }

    pub(crate) fn valid_for(&self, world: &WorldState, allow_unknown_source: bool) -> bool {
        if self.quarters.is_empty() {
            return true;
        }
        let markets = world.get::<MarketStore>();
        let turn = world.get::<SimClock>().turn - 1;
        if turn < 0 {
            return false;
        }
        let index = turn / WEEKS_PER_QUARTER;
        self.quarters.iter().all(|(&key, quarter)| {
            let observed = if key == index {
                (1 << (turn % WEEKS_PER_QUARTER + 1)) - 1
            } else {
                COMPLETE
            };
            key >= (index - super::aggregate::QUARTER_HISTORY as i32).max(0)
                && key <= index
                && quarter.observed_weeks != 0
                && quarter.observed_weeks & !observed == 0
                && quarter
                    .delivered
                    .iter()
                    .all(|(&(source, destination, good), &qty)| {
                        (allow_unknown_source && source == UNKNOWN_SOURCE
                            || (source as usize) < markets.market_count())
                            && (destination as usize) < markets.market_count()
                            && (good as usize) < markets.good_base_demand.len()
                            && qty > 0
                    })
        })
    }
}
