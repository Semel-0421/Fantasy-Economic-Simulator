//! H5: what every facility did with its week, summed by region and facility definition.
use super::PeriodSeries;
use crate::clock::WEEKS_PER_YEAR;

/// How a facility's week ended. The job tests the reasons in this order.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Level 0 or closed: no capacity week.
    NoCapacity = 0,
    Ran = 1,
    MissingInput = 2,
    /// An input was missing and the inputs cost no less than the output is worth.
    Unprofitable = 3,
    NoCash = 4,
    /// No room for the output, or a plan of zero.
    NoDemand = 5,
    /// The business may not produce, or the mine has nothing to dig.
    Blocked = 6,
}

/// The idle reasons, `MissingInput` first.
pub const REASONS: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdleTotals {
    pub capacity_weeks: i64,
    pub run_weeks: i64,
    /// `MissingInput` to `Blocked`.
    pub idle_weeks: [i64; REASONS],
    /// Output units at capacity, and those made.
    pub capacity_units: i64,
    pub made_units: i64,
}

impl IdleTotals {
    pub(crate) fn add(into: &mut Self, row: Self) {
        into.capacity_weeks += row.capacity_weeks;
        into.run_weeks += row.run_weeks;
        for (weeks, more) in into.idle_weeks.iter_mut().zip(row.idle_weeks) {
            *weeks += more;
        }
        into.capacity_units = into.capacity_units.saturating_add(row.capacity_units);
        into.made_units = into.made_units.saturating_add(row.made_units);
    }

    /// One facility's week; `outcome` is an `Outcome` as the job wrote it.
    pub(crate) fn record(&mut self, outcome: u8, capacity: i64, made: i64) {
        // The week's spread or a higher grade can make a unit where the capacity rounds to none.
        let outcome = if made > 0 {
            Outcome::Ran as u8
        } else {
            outcome
        };
        self.made_units = self.made_units.saturating_add(made);
        let Some(idle) = outcome.checked_sub(Outcome::Ran as u8) else {
            return;
        };
        self.capacity_weeks += 1;
        self.capacity_units = self.capacity_units.saturating_add(capacity);
        match idle.checked_sub(1) {
            None => self.run_weeks += 1,
            Some(reason) => self.idle_weeks[usize::from(reason)] += 1,
        }
    }

    fn idle(&self) -> i64 {
        self.idle_weeks.iter().sum()
    }

    /// Run weeks of a thousand capacity weeks. A facility whose capacity rounds to none counts
    /// only in the weeks it made something, so it reads 1000 and lifts a row it shares.
    pub fn utilisation_permille(&self) -> Option<i64> {
        (self.capacity_weeks > 0).then(|| self.run_weeks * 1000 / self.capacity_weeks)
    }

    /// Each reason's share of the idle weeks. The shares sum to 1000: the last reason that has
    /// weeks takes what the rounding leaves.
    pub fn idle_permille(&self) -> Option<[i64; REASONS]> {
        let idle = self.idle();
        let last = self.idle_weeks.iter().rposition(|&weeks| weeks > 0)?;
        let mut shares = self.idle_weeks.map(|weeks| weeks * 1000 / idle);
        shares[last] += 1000 - shares.iter().sum::<i64>();
        Some(shares)
    }

    /// A row holds many facilities.
    pub(crate) fn valid(&self) -> bool {
        // Leaves room for the annual sum and the permille.
        const MOST: i64 = i64::MAX / 1000 / WEEKS_PER_YEAR as i64;
        let mut counts = [self.capacity_weeks, self.run_weeks]
            .into_iter()
            .chain(self.idle_weeks);
        let idle: i128 = self.idle_weeks.into_iter().map(i128::from).sum();
        counts.all(|count| (0..=MOST).contains(&count))
            && i128::from(self.capacity_weeks) == i128::from(self.run_weeks) + idle
            && self.capacity_units >= 0
            && self.made_units >= 0
            && (self.run_weeks > 0 || self.made_units == 0)
            && (self.capacity_weeks > 0 || self.capacity_units == 0)
    }
}

/// The week's log by facility, written by the production job. Nothing is decided from it.
#[derive(Debug, PartialEq, Eq)]
pub struct IdleWeek {
    /// `Outcome` of each facility.
    pub outcome: Vec<u8>,
    /// Output units at capacity, a blocked facility's too.
    pub capacity: Vec<i64>,
    pub made: Vec<i64>,
}

impl IdleWeek {
    pub fn new(facilities: usize) -> Self {
        Self {
            outcome: vec![Outcome::NoCapacity as u8; facilities],
            capacity: vec![0; facilities],
            made: vec![0; facilities],
        }
    }

    /// Starts a facility's line: blocked until it is let run.
    pub(crate) fn open(&mut self, f: usize, capacity: i64) {
        self.capacity[f] = capacity;
        self.made[f] = 0;
        self.outcome[f] = if capacity == 0 {
            Outcome::NoCapacity
        } else {
            Outcome::Blocked
        } as u8;
    }

    /// How the week of a facility with capacity ended.
    pub(crate) fn close(&mut self, f: usize, outcome: Outcome) {
        if self.capacity[f] != 0 {
            self.outcome[f] = outcome as u8;
        }
    }
}

/// By (region, facility definition); a node without a region stands for itself.
pub type IdleLog = PeriodSeries<(i32, i32), IdleTotals>;

/// `mid_turn`: production may have logged a week that is not counted yet.
pub(crate) fn valid_for(log: &IdleLog, nodes: usize, mid_turn: bool) -> bool {
    let rows_valid = |period: &super::PeriodRows<(i32, i32), IdleTotals>, open: bool| {
        let weeks = period.weeks + u32::from(open);
        (weeks > 0 || period.rows.is_empty())
            && period.rows.iter().all(|(&(place, definition), row)| {
                (0..nodes as i64).contains(&i64::from(place)) && definition >= 0 && row.valid()
            })
    };
    log.valid()
        && rows_valid(&log.current, mid_turn)
        && log
            .quarters
            .iter()
            .chain(&log.yearly)
            .all(|period| rows_valid(period, false))
}
