//! Opt-in turn profiling (cargo feature `probe`, off by default).
//!
//! `TurnPipeline::advance_clocked` opens a session with the caller's clock; for its duration
//! `timer`/`time` add labelled rows and `count`/`set` fill per-turn counters. Nothing here reads
//! or writes the RNG or saved state, and the tables live in a thread-local, not in the world.
//! Without the feature every helper is an empty inline function and `Timer` is a unit struct.
//!
//! Labels: top-level rows are `begin:*` and `finish:*`; sub-timers contain a `/` and are nested
//! inside a top-level row or a system row, so a profiler sums only labels without `/`.
use crate::context::SimContext;

macro_rules! counters {
    ($($variant:ident => $label:literal,)*) => {
        /// A per-turn probe counter; `label` is its name in `Simulation::probe_counters`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[cfg_attr(not(feature = "probe"), allow(dead_code))]
        pub(crate) enum Counter {
            $($variant,)*
        }

        #[cfg_attr(not(feature = "probe"), allow(dead_code))]
        impl Counter {
            pub(crate) const ALL: &'static [Counter] = &[$(Counter::$variant,)*];

            pub(crate) const fn label(self) -> &'static str {
                match self {
                    $(Counter::$variant => $label,)*
                }
            }
        }
    };
}

counters! {
    PlanDirectLots => "plan_direct.lots",
    PlanDirectRows => "plan_direct.candidate_rows",
    PlanDirectDestinations => "plan_direct.destinations",
    DirectTrip => "direct_trip.calls",
    DirectTripZeroCapacity => "direct_trip.zero_capacity",
    LicensedForLoad => "licensed_for_load.calls",
    NegotiationNew => "negotiation_new.calls",
    ProspectiveCost => "prospective_cost.calls",
    GroupUtilisation => "group_utilisation.calls",
    CalendarRebuild => "company_calendar_rebuild.calls",
    FundGroupCashScan => "fund_group_cash.full_scans",
    PayableWithoutReserveScan => "payable_without_reserve_limit.scans",
    CargoFind => "cargo.find_calls",
    CargoRowsVisited => "cargo.rows_visited",
    CargoQuantityOf => "cargo.quantity_of_calls",
    NpcLoanFind => "npc_loan.find_calls",
    CheckpointCapture => "open_quarter.checkpoint_captures",
    CheckpointBytes => "open_quarter.checkpoint_bytes",
    CheckpointRestore => "open_quarter.checkpoint_restores",
    OpeningApplyRounds => "open_quarter.apply_rounds",
    OpeningRoleCandidates => "open_quarter.role_candidates",
    CarriageProgress => "merchants.carriage_progress_len",
    Agents => "size.agents",
    Facilities => "size.facilities",
    Groups => "size.groups",
    CargoRows => "size.cargo_rows",
    Contracts => "size.contracts",
    Loans => "size.loans",
    NpcLoans => "size.npc_loans",
    JournalRecords => "journal.records",
    JournalGoods => "journal.goods",
    JournalAccruals => "journal.accruals",
    JournalForeign => "journal.foreign",
    JournalRateSpans => "journal.rate_spans",
    JournalOwnership => "journal.ownership",
}

#[cfg(feature = "probe")]
mod active {
    use super::Counter;
    use std::cell::RefCell;

    type Clock = *mut (dyn FnMut() -> f64 + 'static);

    #[derive(Default)]
    pub(super) struct State {
        clock: Option<Clock>,
        pub(super) rows: Vec<(&'static str, f64, u64)>,
        pub(super) counters: Vec<u64>,
    }

    thread_local! {
        pub(super) static STATE: RefCell<State> = RefCell::new(State::default());
    }

    /// Reads the session clock; `None` outside a session (e.g. `Simulation::step`).
    pub(super) fn read() -> Option<f64> {
        let clock = STATE.with(|s| s.borrow().clock)?;
        // SAFETY: `install` stores the pointer only while the caller's `&mut` clock is lent to
        // the session, and `Installed::drop` clears it before that borrow ends (also on unwind).
        // The session's code reads the clock only through this pointer, never the `&mut`.
        Some(unsafe { (*clock)() })
    }

    pub(super) fn active() -> bool {
        STATE.with(|s| s.borrow().clock.is_some())
    }

    pub(super) struct Installed;

    impl Drop for Installed {
        fn drop(&mut self) {
            STATE.with(|s| s.borrow_mut().clock = None);
        }
    }

    pub(super) fn install(now: &mut dyn FnMut() -> f64) -> Option<Installed> {
        if active() {
            return None;
        }
        let ptr: *mut (dyn FnMut() -> f64 + '_) = now;
        // SAFETY: only the lifetime bound is erased; see `read`.
        let ptr: Clock = unsafe { std::mem::transmute(ptr) };
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.clock = Some(ptr);
            s.rows.clear();
            s.counters.clear();
            s.counters.resize(Counter::ALL.len(), 0);
        });
        Some(Installed)
    }

    pub(super) fn record(label: &'static str, ms: f64) {
        STATE.with(|s| record_in(&mut s.borrow_mut().rows, label, ms));
    }

    fn record_in(rows: &mut Vec<(&'static str, f64, u64)>, label: &'static str, ms: f64) {
        let Some(row) = rows.iter_mut().find(|row| row.0 == label) else {
            rows.push((label, ms, 1));
            return;
        };
        row.1 += ms;
        row.2 += 1;
    }

    pub(super) fn add(counter: Counter, n: u64, replace: bool) {
        STATE.with(|s| s.borrow_mut().add(counter, n, replace));
    }

    impl State {
        fn add(&mut self, counter: Counter, n: u64, replace: bool) {
            if self.clock.is_none() {
                return;
            }
            let slot = &mut self.counters[counter as usize];
            *slot = if replace { n } else { *slot + n };
        }
    }
}

/// Times a scope: the row is recorded when the guard drops.
#[cfg(feature = "probe")]
pub(crate) struct Timer {
    label: &'static str,
    start: Option<f64>,
}

#[cfg(feature = "probe")]
impl Drop for Timer {
    fn drop(&mut self) {
        if let (Some(start), Some(end)) = (self.start, active::read()) {
            active::record(self.label, end - start);
        }
    }
}

/// Times a scope: the row is recorded when the guard drops.
#[cfg(not(feature = "probe"))]
pub(crate) struct Timer;

/// Starts a scope timer; keep it in a named binding (`let _t = probe::timer(..)`).
#[inline(always)]
#[must_use]
pub(crate) fn timer(label: &'static str) -> Timer {
    #[cfg(feature = "probe")]
    {
        Timer {
            label,
            start: active::read(),
        }
    }
    #[cfg(not(feature = "probe"))]
    {
        let _ = label;
        Timer
    }
}

/// Runs `f` under a timer row named `label`.
#[inline(always)]
pub(crate) fn time<R>(label: &'static str, f: impl FnOnce() -> R) -> R {
    let _t = timer(label);
    f()
}

/// Adds `n` to a counter during a session.
#[inline(always)]
pub(crate) fn count(counter: Counter, n: u64) {
    #[cfg(feature = "probe")]
    active::add(counter, n, false);
    #[cfg(not(feature = "probe"))]
    let _ = (counter, n);
}

/// Sets a counter (a size or a length) during a session.
#[inline(always)]
pub(crate) fn set(counter: Counter, n: u64) {
    #[cfg(feature = "probe")]
    active::add(counter, n, true);
    #[cfg(not(feature = "probe"))]
    let _ = (counter, n);
}

/// Runs `f` with the caller clock installed as the probe clock; `f` must read time only through
/// the clock it is given. Returns the timer rows (milliseconds) recorded during `f`; empty without
/// the feature or when a session is already open.
#[inline(always)]
pub(crate) fn session<R>(
    now: &mut dyn FnMut() -> f64,
    f: impl FnOnce(&mut dyn FnMut() -> f64) -> R,
) -> (R, Vec<(&'static str, f64)>) {
    #[cfg(feature = "probe")]
    {
        let Some(installed) = active::install(now) else {
            return (f(now), Vec::new());
        };
        let result = f(&mut || active::read().expect("probe clock"));
        drop(installed);
        let rows = active::STATE.with(|s| s.borrow().rows.iter().map(|r| (r.0, r.1)).collect());
        (result, rows)
    }
    #[cfg(not(feature = "probe"))]
    {
        (f(now), Vec::new())
    }
}

/// Records table sizes and journal lane lengths at the end of a probed turn.
#[inline(always)]
pub(crate) fn record_sizes(ctx: &SimContext) {
    #[cfg(feature = "probe")]
    {
        use crate::agents::{
            AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable, LoanTable,
            NpcLoanTable,
        };
        let w = &ctx.world;
        let size = |counter, n: Option<usize>| set(counter, n.unwrap_or(0) as u64);
        size(
            Counter::Agents,
            w.try_get::<AgentTable>().map(|t| t.count()),
        );
        size(
            Counter::Facilities,
            w.try_get::<FacilityTable>().map(|t| t.count()),
        );
        size(
            Counter::Groups,
            w.try_get::<GroupTable>().map(|t| t.count()),
        );
        size(
            Counter::CargoRows,
            w.try_get::<CargoTable>().map(|t| t.count()),
        );
        size(
            Counter::Contracts,
            w.try_get::<ContractTable>().map(|t| t.count()),
        );
        size(Counter::Loans, w.try_get::<LoanTable>().map(|t| t.count()));
        size(
            Counter::NpcLoans,
            w.try_get::<NpcLoanTable>().map(|t| t.count()),
        );
        for (counter, len) in crate::stats::probe_lanes(&w.journal) {
            set(counter, len as u64);
        }
    }
    #[cfg(not(feature = "probe"))]
    let _ = ctx;
}

/// The counters of the last probed turn on this thread, in declaration order.
#[cfg(feature = "probe")]
pub(crate) fn counters() -> Vec<(&'static str, u64)> {
    active::STATE.with(|s| {
        let s = s.borrow();
        Counter::ALL
            .iter()
            .map(|&c| (c.label(), s.counters.get(c as usize).copied().unwrap_or(0)))
            .collect()
    })
}

/// How many times each timer row ran in the last probed turn on this thread.
#[cfg(feature = "probe")]
pub(crate) fn calls() -> Vec<(&'static str, u64)> {
    active::STATE.with(|s| s.borrow().rows.iter().map(|r| (r.0, r.2)).collect())
}
