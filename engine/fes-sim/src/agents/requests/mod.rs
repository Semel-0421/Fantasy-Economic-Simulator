//! `agents.requests`: the public request board (economy-flow spec 6.2, 6.3). A poster that will run
//! short of a good posts a request with an escrowed reward; merchants and the player see the
//! requests within road reach, reserve lots, and are paid from the escrow on delivery.
//!
//! The escrow is real money: it leaves the poster's cash when posted and is counted by the money
//! ledger (`agents::seeding::other_money`), so coins are conserved while a request is open. It goes
//! back to the poster on a refund (deadline, withdrawal) or to the deliverer on `deliver`.
//!
//! Ids: a request's index is stable between sweeps. Entries are only removed in the weekly
//! `settle::sweep` (in the production phase, before merchants and the player act), so an id read
//! during a turn is valid until the next turn's sweep. A request that ends unfilled keeps its
//! entry with `open = reserved = 0` until that sweep.
pub mod flights;
mod lookup;
pub mod lots;
pub mod player;
pub mod post;
pub mod settle;
#[cfg(feature = "testing")]
pub mod tally;
pub mod town;

#[cfg(test)]
mod lookup_tests;

use crate::world::{Component, EditUndo, PartialUndo, RollbackRegion};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::QualityGrade;

pub use flights::Flight;
pub use lots::{Lot, LotEnd, Owed, Payee};
pub use post::RequestSystem;

/// Counts into the study tally (feature `testing`, `tally`); compiles to nothing otherwise.
macro_rules! count_tally {
    ($sink:expr, $method:ident($($arg:expr),*)) => {
        #[cfg(feature = "testing")]
        $sink.$method($($arg),*);
    };
}
pub(crate) use count_tally;

/// Who posted a request and pays its reward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Poster {
    /// A facility (by row), paying from its cash.
    Facility(i32),
    /// A town (by node), paying from the purse of the noble house that holds the node.
    Town(i32),
}

/// One request: `open` units are free to reserve, `reserved` units are held by a taker.
/// Invariant: `escrow == reward * (open + reserved)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub poster: Poster,
    /// Where the goods go (the poster's node).
    pub node: i32,
    /// The good wanted, grade included.
    pub good: i32,
    pub min_grade: QualityGrade,
    pub open: i64,
    pub reserved: i64,
    /// Coins per unit.
    pub reward: i64,
    pub posted: i32,
    pub deadline: i32,
    pub escrow: i64,
    /// The node of the noble house whose purse paid the escrow of a town's request (refunds go back
    /// there, whoever holds the fief by then); -1 for a facility's request.
    pub payer: i32,
    /// Ended without being filled (deadline or withdrawal): the escrow is already refunded and the
    /// event published; the entry waits for the sweep.
    pub closed: bool,
}

/// What a new request is made of (the board sets the escrow from reward and quantity).
#[derive(Clone, Copy, Debug)]
pub struct NewRequest {
    pub poster: Poster,
    pub node: i32,
    pub good: i32,
    pub min_grade: QualityGrade,
    pub quantity: i64,
    pub reward: i64,
    pub posted: i32,
    pub deadline: i32,
}

impl Request {
    /// A new open request; the caller moves `reward * quantity` into escrow.
    pub fn new(n: NewRequest) -> Self {
        Self {
            poster: n.poster,
            node: n.node,
            good: n.good,
            min_grade: n.min_grade,
            open: n.quantity,
            reserved: 0,
            reward: n.reward,
            posted: n.posted,
            deadline: n.deadline,
            escrow: n.reward * n.quantity,
            payer: -1,
            closed: false,
        }
    }

    /// The same request, its escrow paid by the house at `node`.
    pub fn paid_by(mut self, node: i32) -> Self {
        self.payer = node;
        self
    }

    /// Units not yet delivered.
    pub fn outstanding(&self) -> i64 {
        self.open + self.reserved
    }

    /// Nothing left to reserve or deliver.
    pub fn is_done(&self) -> bool {
        self.open == 0 && self.reserved == 0
    }
}

/// Coins that go back to a poster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refund {
    pub poster: Poster,
    /// The paying house of a town's request (see `Request::payer`).
    pub payer: i32,
    pub node: i32,
    pub good: i32,
    pub coins: i64,
    pub units: i64,
}

/// The saved board.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestBoard {
    requests: Vec<Request>,
    /// Derived lookups, never written to a save.
    index: lookup::RequestIndex,
    /// Player-owned facilities (by row, ascending) that post requests. Default: none.
    opted_in: Vec<i32>,
    /// Weeks in a row a market's necessity stayed short, as `(node, good, weeks)` sorted by node
    /// and good; only cells short now are listed (see `town`).
    short_streaks: Vec<(i32, i32, i32)>,
    /// Lots held by merchant groups, sorted by group (see `lots`).
    lots: Vec<Lot>,
    /// Coins the board holds that are not escrow: bonds on their way to a group or a poster.
    owed: Vec<Owed>,
    /// Goods the aggregate flows have on the road to requests, in the order they were sent.
    flights: Vec<Flight>,
    /// The flight bases a closing settlement replaced.
    basis_log: flights::BasisLog,
    /// The study tally's handle, never saved. A clone shares it: a cloned board that runs a turn
    /// counts into the same tally.
    #[cfg(feature = "testing")]
    tally: tally::TallySink,
}

impl RequestBoard {
    pub(crate) fn reward_escrow_mut(&mut self, id: i32) -> &mut i64 {
        let r = self
            .escrow_row(id)
            .expect("escrow account has an active request or a pending settlement");
        &mut self.requests[r].escrow
    }

    /// The last entry whose id is `id`. A packed id names its poster, whose rows the index keeps
    /// in board order, so only that poster's rows are read; a saturated or negative id falls back
    /// to the whole board.
    fn escrow_row(&self, id: i32) -> Option<usize> {
        let matches = |r: usize| request_id(self.requests[r].poster, self.requests[r].good) == id;
        let linear = || (0..self.requests.len()).rev().find(|&r| matches(r));
        if id < 0 || id == i32::MAX {
            return linear();
        }
        let rows = self.index.rows_of(poster_for_request_id(id));
        let indexed = rows.iter().rev().copied().find(|&r| matches(r));
        #[cfg(feature = "testing")]
        assert_eq!(indexed, linear(), "the poster index finds the escrow row");
        // shortcut: trusts good ids below ID_GOODS (true for the catalogue); a larger one could alias another poster.
        indexed.or_else(linear)
    }

    pub fn requests(&self) -> &[Request] {
        &self.requests
    }

    pub fn get(&self, r: usize) -> Option<&Request> {
        self.requests.get(r)
    }

    pub fn len(&self) -> usize {
        self.requests.len()
    }

    pub fn is_empty(&self) -> bool {
        self.requests.is_empty()
    }

    /// Adds a request; returns its index.
    pub fn push(&mut self, request: Request) -> usize {
        count_tally!(
            self.tally,
            units(tally::Units::Posted, request.poster, request.outstanding())
        );
        self.insert(request)
    }

    fn insert(&mut self, request: Request) -> usize {
        let r = self.requests.len();
        self.requests.push(request);
        self.index.update(r, None, Some(request));
        r
    }

    /// The live request of `poster` for `good`, if any (one per poster and good).
    pub fn find(&self, poster: Poster, good: i32) -> Option<usize> {
        self.index.find(poster, good)
    }

    /// The live request with this stable id (see `request_id`), if any.
    pub fn find_id(&self, id: i32) -> Option<usize> {
        self.requests
            .iter()
            .position(|q| !q.closed && !q.is_done() && request_id(q.poster, q.good) == id)
    }

    /// Reserves up to `qty` open units for a taker; returns what was reserved.
    pub fn reserve(&mut self, r: usize, qty: i64) -> i64 {
        let Some(q) = self.requests.get_mut(r) else {
            return 0;
        };
        if q.closed {
            return 0;
        }
        let before = *q;
        let take = qty.max(0).min(q.open);
        q.open -= take;
        q.reserved += take;
        count_tally!(self.tally, units(tally::Units::Reserved, q.poster, take));
        self.index.update(r, Some(before), Some(*q));
        take
    }

    /// Ends a reservation of up to `qty` units: they go back to open.
    pub fn release(&mut self, r: usize, qty: i64) {
        let Some(q) = self.requests.get_mut(r) else {
            return;
        };
        let before = *q;
        let back = qty.max(0).min(q.reserved);
        q.reserved -= back;
        q.open += back;
        self.index.update(r, Some(before), Some(*q));
    }

    /// Delivers up to `qty` units: reserved units first, then open ones (a fill with no lot, as the
    /// aggregate flows do). Returns the coins paid out of the escrow; the caller credits them to
    /// the deliverer and moves the goods (`settle::deliver_to_poster` does both for a facility).
    /// Zero when the request is gone, withdrawn or already filled. The units delivered are
    /// `coins / reward`.
    pub fn deliver(&mut self, r: usize, qty: i64) -> i64 {
        let Some(q) = self.requests.get_mut(r) else {
            return 0;
        };
        let before = *q;
        let units = qty.max(0).min(q.outstanding());
        let from_reserved = units.min(q.reserved);
        q.reserved -= from_reserved;
        q.open -= units - from_reserved;
        let coins = (units * q.reward).min(q.escrow);
        q.escrow -= coins;
        count_tally!(self.tally, units(tally::Units::Delivered, q.poster, units));
        self.index.update(r, Some(before), Some(*q));
        coins
    }

    /// The weeks in a row the necessity `good` has been short at `node`.
    pub fn short_weeks(&self, node: i32, good: i32) -> i32 {
        self.short_streaks
            .binary_search_by_key(&(node, good), |&(n, g, _)| (n, g))
            .map_or(0, |i| self.short_streaks[i].2)
    }

    /// Replaces the streaks (sorted by node and good).
    pub(crate) fn set_short_streaks(&mut self, streaks: Vec<(i32, i32, i32)>) {
        self.short_streaks = streaks;
    }

    /// Whether a player-owned facility posts requests.
    pub fn is_opted_in(&self, facility: i32) -> bool {
        self.opted_in.binary_search(&facility).is_ok()
    }

    /// Turns posting on or off for a player-owned facility.
    pub fn set_opted_in(&mut self, facility: i32, on: bool) {
        match self.opted_in.binary_search(&facility) {
            Ok(at) if !on => {
                self.opted_in.remove(at);
            }
            Err(at) if on => self.opted_in.insert(at, facility),
            _ => {}
        }
    }

    /// Ends every request that is past its deadline with units open or reserved: the escrow of
    /// all its outstanding units is refunded, the reservations end (the takers keep their goods)
    /// and the bonds go to the poster.
    pub(crate) fn expire_due(&mut self, turn: i32) -> Vec<Refund> {
        let mut out = Vec::new();
        // Dropping lots scans every lot; most expiring requests hold none.
        let mut has_lot = vec![false; self.requests.len()];
        for lot in &self.lots {
            if let Some(flag) = has_lot.get_mut(lot.request) {
                *flag = true;
            }
        }
        for (r, &has) in has_lot.iter().enumerate() {
            let q = self.requests[r];
            if turn < q.deadline || q.is_done() {
                continue;
            }
            if has {
                self.drop_lots_of(r, true);
            } else {
                #[cfg(feature = "testing")]
                assert!(
                    self.lots.iter().all(|lot| lot.request != r),
                    "request {r} skipped lot drop but holds a lot"
                );
            }
            let q = &mut self.requests[r];
            let before = *q;
            let units = q.outstanding();
            let coins = q.escrow;
            q.escrow = 0;
            q.open = 0;
            q.reserved = 0;
            q.closed = true;
            count_tally!(self.tally, units(tally::Units::Expired, q.poster, units));
            out.push(Refund {
                poster: q.poster,
                payer: q.payer,
                node: q.node,
                good: q.good,
                coins,
                units,
            });
            self.index.update(r, Some(before), Some(*q));
        }
        out
    }

    /// Withdraws every request of `poster`: the whole escrow comes back, reservations end.
    pub(crate) fn withdraw(&mut self, poster: Poster) -> Vec<Refund> {
        let mut out = Vec::new();
        for r in self.index.rows_of(poster).to_vec() {
            let q = self.requests[r];
            if q.closed || q.is_done() {
                continue;
            }
            self.drop_lots_of(r, false);
            let q = &mut self.requests[r];
            let before = *q;
            let units = q.outstanding();
            let coins = q.escrow;
            q.open = 0;
            q.reserved = 0;
            q.escrow = 0;
            q.closed = true;
            count_tally!(self.tally, units(tally::Units::Expired, q.poster, units));
            out.push(Refund {
                poster: q.poster,
                payer: q.payer,
                node: q.node,
                good: q.good,
                coins,
                units,
            });
            self.index.update(r, Some(before), Some(*q));
        }
        out
    }

    /// Removes the entries with nothing left; returns the ones that were filled (not closed).
    pub(crate) fn compact(&mut self) -> Vec<Request> {
        let mut filled = Vec::new();
        let keep: Vec<bool> = self.requests.iter().map(|q| !q.is_done()).collect();
        for (q, &kept) in self.requests.iter().zip(&keep) {
            if !kept && !q.closed {
                filled.push(*q);
            }
        }
        self.remap_lots(&keep);
        self.remap_flights(&keep);
        let mut i = 0;
        self.requests.retain(|_| {
            i += 1;
            keep[i - 1]
        });
        self.index = lookup::RequestIndex::build(&self.requests);
        filled
    }

    /// A new shortfall raises the open quantity of a poster's live request; the caller moves the
    /// reward of the added units into escrow.
    pub fn top_up(&mut self, r: usize, quantity: i64) {
        self.update_request(r, |entry| entry.open += quantity);
        count_tally!(
            self.tally,
            units(tally::Units::ToppedUp, self.requests[r].poster, quantity)
        );
    }

    /// Moves a request's deadline (scenarios and tests).
    pub fn set_deadline(&mut self, r: usize, deadline: i32) {
        self.requests[r].deadline = deadline;
    }

    pub(crate) fn update_request(&mut self, r: usize, update: impl FnOnce(&mut Request)) {
        let before = self.requests[r];
        update(&mut self.requests[r]);
        self.index.update(r, Some(before), Some(self.requests[r]));
    }

    /// The coins a facility has in escrow: its own money, held by the board.
    pub fn escrow_of(&self, facility: i32) -> i64 {
        self.index
            .rows_of(Poster::Facility(facility))
            .iter()
            .map(|&r| self.requests[r].escrow)
            .sum()
    }

    /// Each request's node and the coins the board holds for it (escrow, bonds, coins owed), for
    /// the money ledger.
    pub fn escrow_by_node(&self) -> impl Iterator<Item = (i32, i64)> + '_ {
        self.requests
            .iter()
            .map(|q| (q.node, q.escrow))
            .chain(self.pending_coins_by_node())
    }

    /// Hands the board the simulation's study tally.
    #[cfg(feature = "testing")]
    pub(crate) fn attach_tally(&mut self, sink: tally::TallySink) {
        self.tally = sink;
    }

    #[cfg(feature = "testing")]
    pub(crate) fn tally(&self) -> &tally::TallySink {
        &self.tally
    }

    pub(crate) fn pending_coins_by_node(&self) -> impl Iterator<Item = (i32, i64)> + '_ {
        let lots = self
            .lots
            .iter()
            .map(|l| (self.requests[l.request].node, l.bond));
        let owed = self.owed.iter().map(|o| (o.node, o.coins));
        lots.chain(owed)
    }
}

/// Goods a stable request id leaves room for (good ids are far fewer).
const ID_GOODS: i64 = 4096;

/// The id the player sees for a request: it comes from the poster and the good, so it holds
/// across sweeps (which shift entries) and saves, and no field has to be saved. A poster has at
/// most one live request per good, so a live request's id is unique.
pub fn request_id(poster: Poster, good: i32) -> i32 {
    let (kind, id) = poster_parts(poster);
    let packed = (i64::from(id) * 2 + i64::from(kind)) * ID_GOODS + i64::from(good);
    i32::try_from(packed).unwrap_or(i32::MAX)
}

pub(crate) fn poster_for_request_id(id: i32) -> Poster {
    let packed = i64::from(id) / ID_GOODS;
    let owner = (packed / 2) as i32;
    if packed % 2 == 0 {
        Poster::Facility(owner)
    } else {
        Poster::Town(owner)
    }
}

pub(crate) fn poster_parts(p: Poster) -> (i32, i32) {
    match p {
        Poster::Facility(f) => (0, f),
        Poster::Town(n) => (1, n),
    }
}

impl Component for RequestBoard {
    fn key(&self) -> &'static str {
        "agents.requests"
    }

    fn version(&self) -> i32 {
        5
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.requests.len() as i32);
        for q in &self.requests {
            let (kind, id) = poster_parts(q.poster);
            let _ = w.write_i32(kind);
            let _ = w.write_i32(id);
            let _ = w.write_i32(q.node);
            let _ = w.write_i32(q.good);
            let _ = w.write_u8(q.min_grade as u8);
            let _ = w.write_i64(q.open);
            let _ = w.write_i64(q.reserved);
            let _ = w.write_i64(q.reward);
            let _ = w.write_i32(q.posted);
            let _ = w.write_i32(q.deadline);
            let _ = w.write_i64(q.escrow);
            let _ = w.write_u8(u8::from(q.closed));
            let _ = w.write_i32(q.payer);
        }
        let _ = w.write_i32(self.opted_in.len() as i32);
        for &f in &self.opted_in {
            let _ = w.write_i32(f);
        }
        let _ = w.write_i32(self.short_streaks.len() as i32);
        for &(node, good, weeks) in &self.short_streaks {
            let _ = w.write_i32(node);
            let _ = w.write_i32(good);
            let _ = w.write_i32(weeks);
        }
        self.write_lots(w);
        self.write_flights(w);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let count = r.read_i32()?;
        if count < 0 {
            return Err(IoError::InvalidLength);
        }
        self.requests.clear();
        self.index = lookup::RequestIndex::default();
        for _ in 0..count {
            let kind = r.read_i32()?;
            let id = r.read_i32()?;
            let poster = match kind {
                0 => Poster::Facility(id),
                1 => Poster::Town(id),
                _ => return Err(IoError::InvalidLength),
            };
            let node = r.read_i32()?;
            let good = r.read_i32()?;
            let grade = QualityGrade::from_u8(r.read_u8()?).ok_or(IoError::InvalidLength)?;
            self.insert(Request {
                poster,
                node,
                good,
                min_grade: grade,
                open: r.read_i64()?,
                reserved: r.read_i64()?,
                reward: r.read_i64()?,
                posted: r.read_i32()?,
                deadline: r.read_i32()?,
                escrow: r.read_i64()?,
                closed: r.read_u8()? != 0,
                payer: if version >= 2 { r.read_i32()? } else { -1 },
            });
        }
        let opted = r.read_i32()?;
        if opted < 0 {
            return Err(IoError::InvalidLength);
        }
        self.opted_in.clear();
        for _ in 0..opted {
            self.opted_in.push(r.read_i32()?);
        }
        self.short_streaks.clear();
        if version >= 2 {
            let streaks = r.read_i32()?;
            if streaks < 0 {
                return Err(IoError::InvalidLength);
            }
            for _ in 0..streaks {
                self.short_streaks
                    .push((r.read_i32()?, r.read_i32()?, r.read_i32()?));
            }
        }
        self.lots.clear();
        self.owed.clear();
        if version >= 3 {
            self.read_lots(r)?;
        }
        self.flights.clear();
        if version >= 4 {
            self.read_flights(r, version)?;
        }
        Ok(())
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        EditUndo::begin(self, region)
    }
}

/// A new request was posted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RequestPosted {
    pub poster: Poster,
    pub node: i32,
    pub good: i32,
    pub quantity: i64,
    pub reward: i64,
    pub deadline: i32,
    pub turn: i32,
}

/// A request was delivered in full and left the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RequestFilled {
    pub poster: Poster,
    pub node: i32,
    pub good: i32,
    pub reward: i64,
    pub turn: i32,
}

/// A request ended unfilled (deadline or withdrawal): `refunded` coins went back to the poster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RequestExpired {
    pub poster: Poster,
    pub node: i32,
    pub good: i32,
    pub units: i64,
    pub refunded: i64,
    pub turn: i32,
}
