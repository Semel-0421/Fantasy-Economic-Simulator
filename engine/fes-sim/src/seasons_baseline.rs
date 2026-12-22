//! Scratch recording for the seasons sold-out base line (seasons plan, Task 0 Step 5).
//!
//! Recording only: the engine writes here and never reads it back. The record lives in a process
//! static outside the world, so it is no world component, no saved section and no part of the
//! world hash. It stays off (every write is a no-op) until a test calls [`enable`].
//! Throwaway code on `claude/seasons-baseline`; Task 9 builds the real `economy.week_demand`.
use std::sync::Mutex;

/// Per market cell, what was wanted this week (Task 9's `WeekDemand`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeekDemand {
    /// Units short input lines needed (aids excluded), counted before `bid_for_inputs`' guard.
    pub bid: Vec<i64>,
    /// The same need where the bid was really placed: after the guard (output worth the inputs,
    /// cash covers them).
    pub placed: Vec<i64>,
    /// Household demand still unmet after the ancestors' shelves (`buy_up_chain`).
    pub unmet: Vec<i64>,
    /// Per facility, whether it made goods in the last production run (`output_wage > 0`).
    pub ran: Vec<bool>,
    /// `(facility, cell, placed)` per bid of this week; a bid's cell may be in another node's market.
    pub bidders: Vec<(usize, usize, bool)>,
}

static RECORD: Mutex<Option<WeekDemand>> = Mutex::new(None);

fn with(f: impl FnOnce(&mut WeekDemand)) {
    let mut guard = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(week) = guard.as_mut() {
        f(week);
    }
}

fn sized(v: &mut Vec<i64>, cells: usize) {
    v.clear();
    v.resize(cells, 0);
}

/// Starts recording with an empty week.
pub fn enable() {
    *RECORD.lock().unwrap_or_else(|e| e.into_inner()) = Some(WeekDemand::default());
}

/// Stops recording.
pub fn disable() {
    *RECORD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The week recorded so far, if recording.
pub fn snapshot() -> Option<WeekDemand> {
    RECORD.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Zeroes both columns (the test calls this after reading a turn).
pub fn clear(cells: usize) {
    with(|w| {
        sized(&mut w.bid, cells);
        sized(&mut w.placed, cells);
        sized(&mut w.unmet, cells);
    });
}

/// Start of `run_production`.
pub(crate) fn zero_bid(cells: usize) {
    with(|w| {
        sized(&mut w.bid, cells);
        sized(&mut w.placed, cells);
        w.bidders.clear();
    });
}

/// `bid_for_inputs` (and its survey twin): a short input line's need, after the guard.
pub(crate) fn add_placed(cells: usize, f: usize, cell: usize, need: i64) {
    with(|w| {
        w.bidders.push((f, cell, true));
        if w.placed.len() != cells {
            sized(&mut w.placed, cells);
        }
        w.placed[cell] = w.placed[cell].saturating_add(need);
    });
}

/// End of `run_production`: which facilities made goods.
pub(crate) fn set_ran(output_wage: &[i64]) {
    with(|w| w.ran = output_wage.iter().map(|&x| x > 0).collect());
}

/// `bid_for_inputs` (and its survey twin): a short input line's need, before the guard.
pub(crate) fn add_bid(cells: usize, f: usize, cell: usize, need: i64) {
    with(|w| {
        w.bidders.push((f, cell, false));
        if w.bid.len() != cells {
            sized(&mut w.bid, cells);
        }
        w.bid[cell] = w.bid[cell].saturating_add(need);
    });
}

/// Start of `PricingSystem::execute`.
pub(crate) fn zero_unmet(cells: usize) {
    with(|w| sized(&mut w.unmet, cells));
}

/// `buy_up_chain`: the household units still unmet in `cell`.
pub(crate) fn set_unmet(cells: usize, cell: usize, units: i64) {
    with(|w| {
        if w.unmet.len() != cells {
            sized(&mut w.unmet, cells);
        }
        w.unmet[cell] = units;
    });
}

/// Task 9: `bid[cell] > 0 || unmet[cell] > 0`, read at the end of a turn.
pub fn wanted(week: &WeekDemand, cell: usize) -> bool {
    week.bid.get(cell).copied().unwrap_or(0) > 0 || week.unmet.get(cell).copied().unwrap_or(0) > 0
}

/// Task 9: the longest run of `true`.
pub fn longest_sold_out(weeks: &[bool]) -> usize {
    let (mut best, mut run) = (0, 0);
    for &w in weeks {
        run = if w { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}
