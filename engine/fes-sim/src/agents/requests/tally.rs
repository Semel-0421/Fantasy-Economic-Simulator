//! Request-board diagnostics for studies (feature `testing`): units by poster kind, from posting to
//! delivery or refund, and why merchant groups took or passed requests. The counts live in one cell
//! the simulation owns (`Simulation::request_tally`); the board holds a handle to it that is never
//! saved, compared or hashed, and nothing in the simulation reads it.
use super::Poster;
use std::sync::{Arc, Mutex, PoisonError};

/// One result at a merchant's decision point or of one weighed request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestOutcome {
    HasCargo,
    /// No budget, abroad or an empty board.
    NoBudget,
    /// Past the deadline, abroad or unlicensed.
    Barred,
    PosterFull,
    NoSource,
    NoRoad,
    UnderFixedCost,
    NoLot,
    NoProfit,
    LostToTrade,
    Taken,
}

impl RequestOutcome {
    pub const COUNT: usize = 11;
    /// The refusals of one weighed request, in the order they are checked.
    pub const REFUSALS: [RequestOutcome; 7] = [
        Self::Barred,
        Self::PosterFull,
        Self::NoSource,
        Self::NoRoad,
        Self::UnderFixedCost,
        Self::NoLot,
        Self::NoProfit,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PosterKind {
    Town,
    Facility,
}

impl PosterKind {
    pub fn of(poster: Poster) -> Self {
        match poster {
            Poster::Town(_) => Self::Town,
            Poster::Facility(_) => Self::Facility,
        }
    }
}

/// Unit counts are indexed by `PosterKind as usize`, `decisions` by `RequestOutcome as usize`.
/// `expired` covers every refund (deadline or withdrawal); `lost` covers units a lot loses on the
/// road that do not go back on the board (none under today's rules: an undelivered lot's units go
/// back to open).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequestTally {
    pub decisions: [u64; RequestOutcome::COUNT],
    pub weighed: u64,
    pub picks: u64,
    pub posted: [i64; 2],
    pub topped_up: [i64; 2],
    pub reserved: [i64; 2],
    pub delivered: [i64; 2],
    pub expired: [i64; 2],
    pub lost: [i64; 2],
}

impl RequestTally {
    pub fn decision(&self, outcome: RequestOutcome) -> u64 {
        self.decisions[outcome as usize]
    }

    /// Weighed requests refused, over every refusal.
    pub fn refusals(&self) -> u64 {
        RequestOutcome::REFUSALS
            .iter()
            .map(|&o| self.decision(o))
            .sum()
    }
}

/// A unit count of the tally.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Units {
    Posted,
    ToppedUp,
    Reserved,
    Delivered,
    Expired,
}

/// The board's handle on the simulation's tally; empty for a board no simulation owns.
#[derive(Clone, Default)]
pub struct TallySink(Option<Arc<Mutex<RequestTally>>>);

impl TallySink {
    pub(crate) fn new() -> Self {
        Self(Some(Arc::default()))
    }

    pub(crate) fn snapshot(&self) -> RequestTally {
        self.0.as_ref().map_or_else(RequestTally::default, |cell| {
            *cell.lock().unwrap_or_else(PoisonError::into_inner)
        })
    }

    fn add(&self, count: impl FnOnce(&mut RequestTally)) {
        if let Some(cell) = &self.0 {
            count(&mut cell.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }

    pub(crate) fn units(&self, what: Units, poster: Poster, n: i64) {
        if n == 0 {
            return;
        }
        self.add(|t| {
            let column = match what {
                Units::Posted => &mut t.posted,
                Units::ToppedUp => &mut t.topped_up,
                Units::Reserved => &mut t.reserved,
                Units::Delivered => &mut t.delivered,
                Units::Expired => &mut t.expired,
            };
            column[PosterKind::of(poster) as usize] += n;
        });
    }

    pub(crate) fn decide(&self, outcome: RequestOutcome) {
        self.add(|t| t.decisions[outcome as usize] += 1);
    }

    /// One weighed request: a pick, or its first refusal.
    pub(crate) fn weighed(&self, refusal: Option<RequestOutcome>) {
        self.add(|t| {
            t.weighed += 1;
            match refusal {
                Some(outcome) => t.decisions[outcome as usize] += 1,
                None => t.picks += 1,
            }
        });
    }
}

/// Diagnostics never make two boards differ.
impl PartialEq for TallySink {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for TallySink {}

impl std::fmt::Debug for TallySink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TallySink")
    }
}
