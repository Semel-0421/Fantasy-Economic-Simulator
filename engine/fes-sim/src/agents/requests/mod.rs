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
mod facility_rows;
pub mod flights;
pub mod least;
mod lookup;
pub mod lots;
pub mod makers;
pub mod player;
pub mod post;
pub mod purse;
pub mod settle;
pub mod tally;
pub mod town;

#[cfg(test)]
mod lookup_tests;
#[cfg(test)]
mod tax_tests;

use crate::stats::{Account, TransferKind};
use crate::world::{Component, EditUndo, PartialUndo, RollbackRegion};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::QualityGrade;

pub use flights::Flight;
pub use lookup::Take;
pub use lots::{Lot, LotEnd, Owed, Payee};
pub use post::RequestSystem;

/// Who posted a request and pays its reward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Poster {
    /// A facility (by row), paying from its cash.
    Facility(i32),
    /// A town (by node): its households pay, and for a necessity the noble house that holds it.
    Town(i32),
    /// A building site (by its number): its builder pays (`BuildingState::orderer`).
    Site(i32),
}

impl Poster {
    /// Its number in a save and in a request id, and its own id.
    pub(crate) fn parts(self) -> (i32, i32) {
        match self {
            Self::Facility(f) => (0, f),
            Self::Town(node) => (1, node),
            Self::Site(site) => (2, site),
        }
    }

    pub(super) fn from_parts(kind: i32, id: i32) -> Option<Self> {
        match kind {
            0 => Some(Self::Facility(id)),
            1 => Some(Self::Town(id)),
            2 => Some(Self::Site(id)),
            _ => None,
        }
    }

    /// Who buys: the facility, the noble house that pays for a town or else the town's households,
    /// or the `builder` of a site.
    pub(crate) fn account(self, payer: i32, builder: impl FnOnce(i32) -> Account) -> Account {
        match self {
            Self::Facility(f) => Account::Facility(f),
            Self::Town(_) if payer >= 0 => Account::Noble(payer),
            Self::Town(node) => Account::Households(node),
            Self::Site(site) => builder(site),
        }
    }

    /// How its account pays for goods.
    pub(crate) fn pays_as(self) -> TransferKind {
        match self {
            Self::Site(_) => TransferKind::SiteGoods,
            Self::Facility(_) | Self::Town(_) => TransferKind::Purchase,
        }
    }
}

/// One request: `open` units are free to reserve, `reserved` units are held by a taker.
/// Invariant: `escrow == reward * (open + reserved)`, less the units on the road (`flights`), which
/// are paid when they set off.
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
    /// The node of the noble house that pays for a town's request (its part goes back there, whoever
    /// holds the fief by then); -1 when no house does.
    pub payer: i32,
    /// The coins of the escrow that came from the purse of the households.
    pub purse_part: i64,
    /// The coins of the escrow that came from the chest for the poor.
    pub chest_part: i64,
    /// The guild that received the entry (`least::open_entry`); -1 for none.
    pub guild: i32,
    /// The last week in which only the members of that guild take it; 0: open to all.
    pub members_until: i32,
    /// Ended without being filled (deadline or withdrawal): the escrow is already refunded and the
    /// event published; the entry waits for the sweep.
    pub closed: bool,
}

/// What a new request is made of (`least::open_entry` takes its escrow from the payers).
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
    pub(super) fn new(n: NewRequest) -> Self {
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
            purse_part: 0,
            chest_part: 0,
            guild: -1,
            members_until: 0,
            closed: false,
        }
    }

    /// Units not yet delivered.
    pub fn outstanding(&self) -> i64 {
        self.open + self.reserved
    }

    /// Nothing left to reserve or deliver.
    pub fn is_done(&self) -> bool {
        self.open == 0 && self.reserved == 0
    }

    /// Still to be filled.
    pub fn is_live(&self) -> bool {
        !self.closed && !self.is_done()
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
    /// The coins of these that go to the households (see `Request::purse_part`).
    pub purse_part: i64,
    /// The coins of these that go to the chest for the poor.
    pub chest_part: i64,
    pub units: i64,
    /// Only the player's reservation, retained until upkeep announces its refunds.
    pub player_lot: Option<(Lot, PlayerRequestStatus)>,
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
    tally: tally::OrderTally,
    /// The flight bases a closing settlement replaced.
    basis_log: flights::BasisLog,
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

    /// Adds a paid request (`least::open_entry`, or a save being read); returns its index.
    pub(super) fn push(&mut self, request: Request) -> usize {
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
            .position(|q| q.is_live() && request_id(q.poster, q.good) == id)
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
        let held = self.get(r).map_or(0, |q| qty.clamp(0, q.reserved));
        self.pay_out(r, held, qty - held)
    }

    /// `deliver` of goods nobody reserved: what takers hold stays theirs.
    pub(crate) fn deliver_open(&mut self, r: usize, qty: i64) -> i64 {
        self.pay_out(r, 0, qty)
    }

    fn pay_out(&mut self, r: usize, from_reserved: i64, from_open: i64) -> i64 {
        let Some(q) = self.requests.get_mut(r) else {
            return 0;
        };
        let before = *q;
        let from_open = from_open.clamp(0, q.open);
        q.reserved -= from_reserved;
        q.open -= from_open;
        let coins = ((from_reserved + from_open) * q.reward).min(q.escrow);
        q.take_out(coins);
        let filled = before.unpaid() - q.unpaid();
        self.tally.units(q.guild, tally::FILLED, filled);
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
            let player_lot = if has {
                self.drop_lots_of(r, true)
            } else {
                #[cfg(feature = "testing")]
                assert!(
                    self.lots.iter().all(|lot| lot.request != r),
                    "request {r} skipped lot drop but holds a lot"
                );
                None
            };
            if q.unpaid() > 0 {
                self.tally.entry(q.guild, tally::RAN_OUT);
            }
            out.push(Refund {
                player_lot,
                ..self.end_entry(r)
            });
        }
        out
    }

    /// Ends the entry unfilled; the caller pays back what its escrow held.
    fn end_entry(&mut self, r: usize) -> Refund {
        let q = self.requests[r];
        self.tally.entry(q.guild, tally::ENDED);
        self.tally.units(q.guild, tally::LEFT, q.unpaid());
        self.update_request(r, |q| {
            let units = q.outstanding();
            let refund = Refund {
                units,
                ..q.give_back(q.escrow)
            };
            (q.open, q.reserved) = (0, 0);
            q.closed = true;
            refund
        })
    }

    /// Withdraws every request of `poster`: the whole escrow comes back, reservations end.
    pub(crate) fn withdraw(&mut self, poster: Poster) -> Vec<Refund> {
        let mut out = Vec::new();
        for r in self.index.rows_of(poster).to_vec() {
            if self.requests[r].is_live() {
                out.push(Refund {
                    player_lot: self.drop_lots_of(r, false),
                    ..self.end_entry(r)
                });
            }
        }
        out
    }

    /// Removes the entries with nothing left; returns the ones that were filled (not closed).
    pub(crate) fn compact(&mut self) -> Vec<Request> {
        let mut filled = Vec::new();
        let keep: Vec<bool> = self.requests.iter().map(|q| !q.is_done()).collect();
        for (q, &kept) in self.requests.iter().zip(&keep) {
            if !kept && !q.closed {
                self.tally.entry(q.guild, tally::ENDED);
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

    /// Moves a request's deadline (scenarios and tests).
    pub fn set_deadline(&mut self, r: usize, deadline: i32) {
        self.requests[r].deadline = deadline;
    }

    pub(crate) fn update_request<T>(
        &mut self,
        r: usize,
        update: impl FnOnce(&mut Request) -> T,
    ) -> T {
        let before = self.requests[r];
        let done = update(&mut self.requests[r]);
        self.index.update(r, Some(before), Some(self.requests[r]));
        done
    }

    /// The coins a facility has in escrow: its own money, held by the board.
    pub fn escrow_of(&self, facility: i32) -> i64 {
        self.held_for(Poster::Facility(facility))
    }

    /// Whether an entry, goods on the road or coins it owes name the poster.
    pub(crate) fn knows(&self, poster: Poster) -> bool {
        !self.index.rows_of(poster).is_empty()
            || self.flights.iter().any(|flight| flight.poster == poster)
            || self.owed_posters().any(|(to, _)| to == poster)
    }

    /// The coins in the accounts of a poster.
    pub(crate) fn held_for(&self, poster: Poster) -> i64 {
        let rows = self.index.rows_of(poster).iter();
        rows.map(|&r| self.requests[r].escrow).sum()
    }

    /// Each request's node and the coins the board holds for it (escrow, bonds, coins owed), for
    /// the money ledger.
    pub fn escrow_by_node(&self) -> impl Iterator<Item = (i32, i64)> + '_ {
        self.requests
            .iter()
            .map(|q| (q.node, q.escrow))
            .chain(self.pending_coins_by_node())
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
const POSTER_KINDS: i64 = 3;

/// The id the player sees for a request: it comes from the poster and the good, so it holds
/// across sweeps (which shift entries) and saves, and no field has to be saved. A poster has at
/// most one live request per good, so a live request's id is unique.
pub fn request_id(poster: Poster, good: i32) -> i32 {
    let (kind, id) = poster.parts();
    let packed = (i64::from(id) * POSTER_KINDS + i64::from(kind)) * ID_GOODS + i64::from(good);
    i32::try_from(packed).unwrap_or(i32::MAX)
}

pub(crate) fn poster_for_request_id(id: i32) -> Poster {
    let packed = i64::from(id) / ID_GOODS;
    let (kind, owner) = (packed % POSTER_KINDS, packed / POSTER_KINDS);
    Poster::from_parts(kind as i32, owner as i32).expect("one of the kinds")
}

fn read_poster(r: &mut DotNetReader, version: i32) -> Result<Poster, IoError> {
    let (kind, id) = (r.read_i32()?, r.read_i32()?);
    poster_of_save(kind, id, version)
}

/// No site was a poster before version 8.
fn poster_of_save(kind: i32, id: i32, version: i32) -> Result<Poster, IoError> {
    let poster = Poster::from_parts(kind, id);
    let poster = poster.filter(|poster| version >= 8 || !matches!(poster, Poster::Site(_)));
    poster.ok_or(IoError::InvalidLength)
}

impl Component for RequestBoard {
    fn key(&self) -> &'static str {
        "agents.requests"
    }

    fn version(&self) -> i32 {
        9
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.requests.len() as i32);
        for q in &self.requests {
            let (kind, id) = q.poster.parts();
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
            let _ = w.write_i32(q.guild);
            let _ = w.write_i64(q.purse_part);
            let _ = w.write_i32(q.members_until);
            let _ = w.write_i64(q.chest_part);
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
        self.tally.write(w);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let count = r.read_i32()?;
        if count < 0 {
            return Err(IoError::InvalidLength);
        }
        self.requests.clear();
        self.index = lookup::RequestIndex::default();
        for _ in 0..count {
            let poster = read_poster(r, version)?;
            let node = r.read_i32()?;
            let good = r.read_i32()?;
            let grade = QualityGrade::from_u8(r.read_u8()?).ok_or(IoError::InvalidLength)?;
            self.push(Request {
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
                payer: match poster {
                    _ if version >= 2 => r.read_i32()?,
                    Poster::Town(node) => node,
                    Poster::Facility(_) | Poster::Site(_) => -1,
                },
                guild: if version >= 6 { r.read_i32()? } else { -1 },
                purse_part: if version >= 6 { r.read_i64()? } else { 0 },
                members_until: if version >= 6 { r.read_i32()? } else { 0 },
                chest_part: if version >= 9 { r.read_i64()? } else { 0 },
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
            self.read_lots(r, version)?;
        }
        self.flights.clear();
        if version >= 4 {
            self.read_flights(r, version)?;
        }
        self.tally = tally::OrderTally::default();
        if version >= 6 {
            self.tally.read(r)?;
        }
        self.check_loaded()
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PlayerRequestStatus {
    Delivered,
    Expired,
    Withdrawn,
}

/// The player's lot ended, even if other units of the request are still open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerRequestSettled {
    /// Stable request id, independent of the board's weekly compaction.
    pub request: i32,
    pub node: i32,
    pub good: i32,
    pub currency: i32,
    /// Units actually delivered, or the cancelled reservation.
    pub units: i64,
    /// Escrow paid before tax, excluding the bond.
    pub gross: i64,
    pub tax: i64,
    pub returned: i64,
    pub forfeited: i64,
    pub turn: i32,
    pub status: PlayerRequestStatus,
}
