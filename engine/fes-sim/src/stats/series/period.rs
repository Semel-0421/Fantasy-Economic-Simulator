//! Rows summed over a period: the running quarter, four closed quarters and ten years.
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::stats::aggregate::{add_totals, push_year, valid_history, QUARTER_HISTORY};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeriodRows<K: Ord + Copy, V: Copy + Default> {
    pub year: i32,
    /// 1 to 4 for a quarter and 0 for a year.
    pub quarter: u8,
    pub weeks: u32,
    pub rows: BTreeMap<K, V>,
}

// Written out: the derive would ask `K: Default`.
impl<K: Ord + Copy, V: Copy + Default> Default for PeriodRows<K, V> {
    fn default() -> Self {
        Self {
            year: 0,
            quarter: 0,
            weeks: 0,
            rows: BTreeMap::new(),
        }
    }
}

// The first series arrives with the idle log.
#[allow(dead_code)]
impl<K: Ord + Copy, V: Copy + Default> PeriodRows<K, V> {
    fn valid(&self, annual: bool) -> bool {
        let (weeks, quarters) = if annual {
            (WEEKS_PER_YEAR, 0..=0)
        } else {
            (WEEKS_PER_QUARTER, 1..=4)
        };
        (1..=i32::MAX / WEEKS_PER_YEAR + 1).contains(&self.year)
            && quarters.contains(&self.quarter)
            && (1..=weeks as u32).contains(&self.weeks)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeriodSeries<K: Ord + Copy, V: Copy + Default> {
    pub current: PeriodRows<K, V>,
    pub quarters: VecDeque<PeriodRows<K, V>>,
    pub yearly: VecDeque<PeriodRows<K, V>>,
}

impl<K: Ord + Copy, V: Copy + Default> Default for PeriodSeries<K, V> {
    fn default() -> Self {
        Self {
            current: PeriodRows::default(),
            quarters: VecDeque::new(),
            yearly: VecDeque::new(),
        }
    }
}

#[allow(dead_code)]
impl<K: Ord + Copy, V: Copy + Default> PeriodSeries<K, V> {
    /// Counts the week into the running quarter and closes the quarter and the year at their ends.
    pub(crate) fn finish_week(&mut self, clock: &SimClock, add: fn(&mut V, V)) {
        self.current.year = clock.year() + 1;
        self.current.quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
        self.current.weeks += 1;
        if !clock.is_quarter_end() {
            return;
        }
        let closed = std::mem::take(&mut self.current);
        let (year, quarter) = (closed.year, closed.quarter);
        self.quarters.push_back(closed);
        if self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_front();
        }
        if quarter != 4 {
            return;
        }
        let mut annual = PeriodRows {
            year,
            ..Default::default()
        };
        for q in self.quarters.iter().filter(|q| q.year == year) {
            annual.weeks += q.weeks;
            add_totals(&mut annual.rows, &q.rows, add);
        }
        push_year(&mut self.yearly, annual);
    }

    /// A closed quarter, or the closed year with `quarter` 0.
    pub fn period(&self, year: i32, quarter: u8) -> Option<&PeriodRows<K, V>> {
        let periods = if quarter == 0 {
            &self.yearly
        } else {
            &self.quarters
        };
        periods
            .iter()
            .find(|p| (p.year, p.quarter) == (year, quarter))
    }

    pub(crate) fn valid(&self) -> bool {
        let key = |p: &PeriodRows<K, V>| (p.year, p.quarter);
        let current = &self.current;
        let running = (key(current) == (0, 0) && current.weeks == 0)
            || (current.valid(false)
                && current.weeks < WEEKS_PER_QUARTER as u32
                && self.quarters.back().is_none_or(|p| key(p) < key(current)));
        running && valid_history(&self.quarters, &self.yearly, PeriodRows::valid, key)
    }
}
