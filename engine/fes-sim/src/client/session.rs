//! Single-owner session. A committed advance stays locked until its batch is acknowledged.
//! Transport adapters serialize mutations and use fresh host-issued IDs for replacement.
use super::journal::{Direction, QuoteKey, Receipt};
use super::orders::{Order, OrderPreview, Outcome};
use crate::agents::PlayerState;
use crate::economy::{markets::dealer_offer, MarketStore};
use crate::world::NodeTable;
use crate::{Simulation, TurnReport};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    SessionChanged,
    RefConflict,
    StaleRevision,
    StaleWeek,
    StaleSlot,
    StaleSnapshot,
    InvalidSlot,
    InvalidRequest,
    StaleQuote,
    Busy,
    Unknown,
    Quarantined,
    ModeForbidden,
    Rejected(String),
}
use Fault::*;
type Result<T> = std::result::Result<T, Fault>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Submission {
    Queued(usize),
    Trade(Receipt),
    Other(Box<Outcome>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Advance {
    pub reference: u64,
    pub turn: i32,
    pub revision: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Pending,
    Committed(i32),
    FailedNoCommit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub session: u32,
    pub serial: u64,
    pub revision: u32,
    pub turn: i32,
    pub key: QuoteKey,
    pub price: i32,
}

#[derive(Debug)]
pub struct View<'a> {
    pub turn: i32,
    pub revision: u32,
    pub report: Option<&'a TurnReport>,
    pub receipts: &'a [Receipt],
}

pub struct Session {
    id: u32,
    sim: Simulation,
    revision: u32,
    retired: bool,
    quarantined: bool,
    calls: BTreeSet<u32>,
    orders: BTreeMap<u64, (Order, Result<Submission>)>,
    advances: BTreeMap<u64, (Advance, Result<Progress>)>,
    advancing: Option<u64>,
    syncing: bool,
    report: Option<TurnReport>,
    draft: Option<Order>,
    serial: u64,
    issued: BTreeMap<u64, Token>,
    confirmed: BTreeMap<u64, Token>,
    confirming: Option<Token>,
    writes: BTreeMap<u64, (Write, SaveState)>,
    pending: Option<Record>,
}
impl Session {
    pub fn new(id: u32, sim: Simulation) -> Self {
        Self {
            id,
            sim,
            revision: 0,
            retired: false,
            quarantined: false,
            calls: BTreeSet::new(),
            orders: BTreeMap::new(),
            advances: BTreeMap::new(),
            advancing: None,
            syncing: false,
            report: None,
            draft: None,
            serial: 0,
            issued: BTreeMap::new(),
            confirmed: BTreeMap::new(),
            confirming: None,
            writes: BTreeMap::new(),
            pending: None,
        }
    }
    pub fn id(&self) -> u32 {
        self.id
    }
    pub fn revision(&self) -> u32 {
        self.revision
    }
    #[cfg(feature = "testing")]
    pub fn sim(&self) -> &Simulation {
        &self.sim
    }
    #[cfg(all(feature = "scenario", feature = "testing"))]
    pub fn reserved_rewards(&self) -> i64 {
        self.sim.world().contract_cash.values().sum()
    }
    fn check(&self, id: u32) -> Result<()> {
        if self.retired || id != self.id {
            return Err(SessionChanged);
        }
        Ok(())
    }
    fn healthy(&self, id: u32) -> Result<()> {
        self.check(id)?;
        if self.quarantined {
            return Err(Quarantined);
        }
        Ok(())
    }
    fn ready(&self, id: u32) -> Result<()> {
        self.healthy(id)?;
        if self.pending.is_some()
            || self.advancing.is_some()
            || self.syncing
            || self.confirming.is_some()
        {
            return Err(Busy);
        }
        if self.revision >= u32::MAX - 1 {
            return Err(InvalidRequest);
        }
        Ok(())
    }
    fn idle(&self, id: u32) -> Result<()> {
        self.ready(id)?;
        if self.draft.is_some() || !self.sim.context().commands.is_empty() {
            return Err(Busy);
        }
        Ok(())
    }
    fn bump(&mut self) {
        self.revision += 1;
        self.issued.clear();
    }
    /// Reserve a transport call separately from any retryable business reference.
    pub fn claim_call(&mut self, id: u32, call: u32) -> Result<()> {
        self.check(id)?;
        if !self.calls.insert(call) {
            return Err(RefConflict);
        }
        Ok(())
    }
    pub fn preview(&mut self, id: u32, order: Order) -> Result<OrderPreview> {
        self.ready(id)?;
        let preview = order
            .preview(&mut self.sim, u64::from(id), 1)
            .map_err(Rejected)?;
        self.draft = preview.position.error.is_none().then_some(order);
        Ok(preview)
    }
    pub fn cancel_draft(&mut self, id: u32) -> Result<()> {
        self.ready(id)?;
        self.draft = None;
        Ok(())
    }
    pub fn order_status(&self, id: u32, r: u64) -> Result<Submission> {
        self.check(id)?;
        self.orders.get(&r).ok_or(Unknown)?.1.clone()
    }
    pub fn submit(&mut self, id: u32, order: Order) -> Result<Submission> {
        self.healthy(id)?;
        if order.session != u64::from(id) {
            return Err(SessionChanged);
        }
        let r = order.reference;
        if let Some((old, answer)) = self.orders.get(&r) {
            if old != &order {
                return Err(RefConflict);
            }
            return answer.clone();
        }
        self.ready(id)?;
        if self.sim.history().contains(r) {
            return Err(RefConflict);
        }
        // Order::submit runs an authoritative preview before queueing any fresh intent.
        let answer = order
            .clone()
            .submit(&mut self.sim, u64::from(id), 1)
            .map(|a| Submission::Queued(a.revision))
            .map_err(|f| match f.reason.as_str() {
                "SESSION_CHANGED" => SessionChanged,
                "STALE_WEEK" => StaleWeek,
                "STALE_REVISION" => StaleRevision,
                "REF_CONFLICT" => RefConflict,
                _ => Rejected(f.reason),
            });
        if answer.is_ok() {
            self.draft = None;
            self.bump()
        }
        self.orders.insert(r, (order, answer.clone()));
        answer
    }
    pub fn receipt(&self, id: u32, r: u64) -> Result<&Receipt> {
        self.check(id)?;
        self.sim
            .history()
            .page(0, usize::MAX)
            .iter()
            .find(|row| row.reference == r)
            .ok_or(Unknown)
    }
    pub fn advance_status(&self, id: u32, r: u64) -> Result<Progress> {
        self.check(id)?;
        self.advances.get(&r).ok_or(Unknown)?.1.clone()
    }
    pub fn begin_next(&mut self, id: u32, n: Advance) -> Result<Progress> {
        self.begin_checked(id, n, self.sim.context().commands.len())
    }
    fn begin_checked(&mut self, id: u32, n: Advance, revision: usize) -> Result<Progress> {
        self.check(id)?;
        if let Some((old, answer)) = self.advances.get(&n.reference) {
            if n != *old {
                return Err(RefConflict);
            }
            return answer.clone();
        }
        self.ready(id)?;
        if self.draft.is_some() {
            return Err(Busy);
        }
        if n.turn != self.sim.turn() {
            return Err(StaleWeek);
        }
        if n.revision != revision {
            return Err(StaleRevision);
        }
        self.advancing = Some(n.reference);
        self.advances
            .insert(n.reference, (n, Ok(Progress::Pending)));
        Ok(Progress::Pending)
    }
    pub fn next(&mut self, id: u32, n: Advance) -> Result<Progress> {
        self.check(id)?;
        let known = self.advances.contains_key(&n.reference);
        let status = self.begin_next(id, n)?;
        if known {
            return Ok(status);
        }
        self.finish_next(id, n.reference)
    }
    /// Only the owner may abort an advance that has not entered Simulation::step.
    pub fn abort_before_step(&mut self, id: u32, r: u64) -> Result<Progress> {
        self.healthy(id)?;
        if self.advancing != Some(r) {
            return self.advance_status(id, r);
        }
        self.complete(r, Ok(Progress::FailedNoCommit))
    }
    fn complete(&mut self, r: u64, result: Result<Progress>) -> Result<Progress> {
        self.advancing = None;
        self.advances.get_mut(&r).ok_or(Unknown)?.1 = result.clone();
        result
    }
    fn quarantine(&mut self, r: u64) -> Result<Progress> {
        self.quarantined = true;
        self.complete(r, Err(Quarantined))
    }
    pub fn finish_next(&mut self, id: u32, r: u64) -> Result<Progress> {
        self.healthy(id)?;
        if self.advancing != Some(r) {
            return self.advance_status(id, r);
        }
        let before = self.sim.history().page(0, usize::MAX).len();
        let Ok(report) = self.sim.step() else {
            return self.quarantine(r);
        };
        let rows = self.sim.history().page(before, usize::MAX);
        for outcome in self.sim.context().commands.outcomes() {
            let reference = outcome.order.reference;
            if let Some((_, reply)) = self.orders.get_mut(&reference) {
                *reply = Ok(match rows.iter().find(|v| v.reference == reference) {
                    Some(row) => Submission::Trade(row.clone()),
                    None => Submission::Other(Box::new(outcome.clone())),
                });
            }
        }
        self.report = Some(report);
        self.syncing = true;
        self.bump();
        self.complete(r, Ok(Progress::Committed(self.sim.turn())))
    }
    /// A failed or dropped batch read does not release the advance lock.
    pub fn batch(&self, id: u32, turn: i32) -> Result<View<'_>> {
        self.healthy(id)?;
        if self.sim.turn() != turn {
            return Err(StaleWeek);
        }
        Ok(View {
            turn,
            revision: self.revision,
            report: self.report.as_ref(),
            receipts: self.sim.history().page(0, usize::MAX),
        })
    }
    pub fn ack_batch(&mut self, id: u32, revision: u32) -> Result<()> {
        self.healthy(id)?;
        if revision != self.revision {
            return Err(StaleRevision);
        }
        self.syncing = false;
        Ok(())
    }
    pub fn accept_contract(&mut self, id: u32, key: &str) -> Result<()> {
        self.ready(id)?;
        self.sim
            .accept_contract(key)
            .map_err(|e| Rejected(e.to_string()))?;
        self.bump();
        Ok(())
    }

    pub fn local_quote(&mut self, id: u32, key: QuoteKey) -> Result<Token> {
        self.ready(id)?;
        let ctx = self.sim.context();
        let player = ctx.world.get::<PlayerState>();
        if player.node != key.site
            || player.is_travelling()
            || key.site < 0
            || ctx
                .services
                .get::<NodeTable>()
                .continent
                .get(key.site as usize)
                != Some(&key.currency)
        {
            return Err(StaleQuote);
        }
        let markets = ctx.world.get::<MarketStore>();
        let cell = markets
            .try_find_cell(key.site as usize, key.good)
            .ok_or(StaleQuote)?;
        let retail = markets.price[cell];
        let price = match key.side {
            Direction::Buy => retail,
            Direction::Sell => dealer_offer(retail),
            _ => return Err(StaleQuote),
        };
        if price <= 0 {
            return Err(StaleQuote);
        }
        self.serial = self.serial.checked_add(1).ok_or(InvalidRequest)?;
        let t = Token {
            session: id,
            serial: self.serial,
            revision: self.revision,
            turn: self.sim.turn(),
            key,
            price,
        };
        self.issued.insert(t.serial, t);
        Ok(t)
    }
    pub fn begin_confirmation(&mut self, id: u32, t: Token) -> Result<()> {
        self.ready(id)?;
        if self.issued.get(&t.serial) != Some(&t) {
            return Err(StaleQuote);
        }
        self.confirming = Some(t);
        Ok(())
    }
    /// Replaying an acknowledged token is a read, even after the view changes.
    pub fn confirm(&mut self, id: u32, t: Token) -> Result<i32> {
        self.healthy(id)?;
        if let Some(prior) = self.confirmed.get(&t.serial) {
            return if prior == &t {
                Ok(prior.turn)
            } else {
                Err(StaleQuote)
            };
        }
        if self.confirming.is_none() {
            self.begin_confirmation(id, t)?
        }
        if self.confirming != Some(t) {
            return Err(StaleQuote);
        }
        self.confirming = None;
        self.issued.remove(&t.serial);
        self.sim
            .confirm_quote(t.key, t.price)
            .map_err(|_| StaleQuote)?;
        self.confirmed.insert(t.serial, t);
        self.bump();
        Ok(t.turn)
    }
    pub fn exit(&mut self, id: u32) -> Result<()> {
        self.check(id)?;
        if self.pending.is_some() {
            return Err(Busy);
        }
        self.retired = true;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Slot {
    Auto,
    Manual1,
    Manual2,
    Manual3,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    pub slot: Slot,
    pub reference: u64,
    pub expected: u64,
    pub turn: i32,
    pub revision: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveState {
    Pending,
    Saved { generation: u64, turn: i32 },
    FailedNoWrite,
}

/// Metadata and payload are a single publication unit. The digest detects corruption.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub session: u32,
    pub write: Write,
    pub generation: u64,
    pub bytes: Vec<u8>,
    pub digest: [u8; 32],
}
impl Record {
    fn checksum(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.session.to_le_bytes());
        h.update([self.write.slot as u8]);
        h.update(self.write.reference.to_le_bytes());
        h.update(self.write.expected.to_le_bytes());
        h.update(self.generation.to_le_bytes());
        h.update(self.write.turn.to_le_bytes());
        h.update(self.write.revision.to_le_bytes());
        h.update(&self.bytes);
        h.finalize().into()
    }
    fn verify(&self, slot: Slot) -> Result<()> {
        if self.write.slot != slot
            || self.write.expected.checked_add(1) != Some(self.generation)
            || self.checksum() != self.digest
        {
            return Err(InvalidSlot);
        }
        Ok(())
    }
}
/// Reference storage owner for the single-threaded engine. Backends must provide
/// the same compare-and-publish and fencing semantics in one storage transaction.
#[derive(Default)]
pub struct Slots {
    records: BTreeMap<Slot, Record>,
    fenced: BTreeSet<u32>,
    #[cfg(feature = "testing")]
    pub fail_fence: bool,
}
impl Slots {
    pub fn get(&self, slot: Slot) -> Option<&Record> {
        self.records.get(&slot)
    }
    pub fn generation(&self, slot: Slot) -> u64 {
        self.get(slot).map_or(0, |r| r.generation)
    }
    fn fence(&mut self, id: u32) -> Result<()> {
        #[cfg(feature = "testing")]
        if self.fail_fence {
            return Err(Busy);
        }
        self.fenced.insert(id);
        Ok(())
    }
    fn commit(&mut self, r: Record) -> Result<()> {
        if self.fenced.contains(&r.session) {
            return Err(SessionChanged);
        }
        let slot = r.write.slot;
        r.verify(slot)?;
        if let Some(old) = self.get(slot) {
            old.verify(slot)?;
        }
        if self.generation(slot) != r.write.expected {
            return Err(StaleSlot);
        }
        self.records.insert(slot, r);
        Ok(())
    }
    #[cfg(feature = "testing")]
    pub fn corrupt(&mut self, slot: Slot) {
        self.records.get_mut(&slot).unwrap().bytes[0] ^= 1;
    }
}

impl Session {
    pub fn snapshot(&self, id: u32) -> Result<Vec<u8>> {
        self.idle(id)?;
        if self.sim.is_scenario() {
            return Err(ModeForbidden);
        }
        Ok(self.sim.save())
    }
    pub fn save_status(&self, id: u32, r: u64) -> Result<SaveState> {
        self.check(id)?;
        Ok(self.writes.get(&r).ok_or(Unknown)?.1)
    }
    pub fn begin_save(&mut self, id: u32, w: Write) -> Result<SaveState> {
        self.healthy(id)?;
        if let Some((old, state)) = self.writes.get(&w.reference) {
            return if *old == w {
                Ok(*state)
            } else {
                Err(RefConflict)
            };
        }
        self.idle(id)?;
        if w.turn != self.sim.turn() || w.revision != self.revision {
            return Err(StaleSnapshot);
        }
        let generation = w.expected.checked_add(1).ok_or(StaleSlot)?;
        let mut r = Record {
            session: id,
            write: w,
            generation,
            bytes: self.snapshot(id)?,
            digest: [0; 32],
        };
        r.digest = r.checksum();
        self.pending = Some(r);
        self.writes.insert(w.reference, (w, SaveState::Pending));
        Ok(SaveState::Pending)
    }
    pub fn pending_record(&self, id: u32, r: u64) -> Result<&Record> {
        self.healthy(id)?;
        self.pending
            .as_ref()
            .filter(|p| p.write.reference == r)
            .ok_or(Unknown)
    }
    /// Only a definitive storage abort can release the lock without publishing.
    pub fn abort_write(&mut self, id: u32, r: u64) -> Result<SaveState> {
        self.check(id)?;
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.write.reference == r)
        {
            self.pending = None;
            self.writes.get_mut(&r).ok_or(Unknown)?.1 = SaveState::FailedNoWrite;
        }
        self.save_status(id, r)
    }
    pub fn publish(&mut self, id: u32, r: u64, db: &mut Slots) -> Result<SaveState> {
        self.healthy(id)?;
        let state = self.save_status(id, r)?;
        if state != SaveState::Pending {
            return Ok(state);
        }
        let pending = self.pending_record(id, r)?;
        if pending.write.turn != self.sim.turn() || pending.write.revision != self.revision {
            self.abort_write(id, r)?;
            return Err(StaleSnapshot);
        }
        let state = SaveState::Saved {
            generation: pending.generation,
            turn: pending.write.turn,
        };
        let record = self.pending.take().ok_or(Unknown)?;
        let entry = self.writes.get_mut(&r).ok_or(Unknown)?;
        if let Err(e) = db.commit(record) {
            entry.1 = SaveState::FailedNoWrite;
            return Err(e);
        }
        entry.1 = state;
        Ok(state)
    }

    fn candidate(&self, db: &Slots, slot: Slot, new_id: u32, branch: u64) -> Result<Self> {
        if new_id <= self.id || db.fenced.contains(&new_id) {
            return Err(SessionChanged);
        }
        let record = db.get(slot).ok_or(InvalidSlot)?;
        record.verify(slot)?;
        let s = &self.sim.context().services;
        let mut sim = Simulation::load((*s.database).clone(), (*s.map).clone(), &record.bytes)
            .map_err(|_| InvalidSlot)?;
        if sim.turn() != record.write.turn {
            return Err(InvalidSlot);
        }
        sim.fork(branch).map_err(|_| RefConflict)?;
        Ok(Self::new(new_id, sim))
    }
    pub fn load(
        &mut self,
        id: u32,
        db: &Slots,
        slot: Slot,
        new_id: u32,
        branch: u64,
    ) -> Result<()> {
        self.check(id)?;
        if self.pending.is_some() {
            return Err(Busy);
        }
        self.idle(id)?;
        *self = self.candidate(db, slot, new_id, branch)?;
        Ok(())
    }
    /// Recovery never replays a command. Fence the previous owner before reading the slot.
    pub fn recover(
        &mut self,
        id: u32,
        db: &mut Slots,
        slot: Slot,
        new_id: u32,
        branch: u64,
    ) -> Result<()> {
        self.check(id)?;
        if !self.quarantined && self.pending.is_none() && self.advancing.is_none() && !self.syncing
        {
            return Err(InvalidRequest);
        }
        self.quarantined = true;
        db.fence(id)?;
        if let Some(pending) = self.pending.take() {
            let w = pending.write;
            let state = match db.get(w.slot) {
                Some(saved) if saved == &pending => SaveState::Saved {
                    generation: saved.generation,
                    turn: w.turn,
                },
                _ => SaveState::FailedNoWrite,
            };
            self.writes.get_mut(&w.reference).ok_or(Unknown)?.1 = state;
        }
        *self = self.candidate(db, slot, new_id, branch)?;
        Ok(())
    }

    #[cfg(feature = "testing")]
    pub fn inject_partial(&mut self, id: u32, r: u64) -> Result<Progress> {
        self.healthy(id)?;
        if self.advances.contains_key(&r) {
            return Err(RefConflict);
        }
        let n = Advance {
            reference: r,
            turn: self.sim.turn(),
            revision: self.sim.context().commands.len(),
        };
        self.advances.insert(r, (n, Ok(Progress::Pending)));
        let c = crate::commands::support::local_continent(self.sim.context());
        // Leave one posted debit in the damaged session before quarantining it.
        crate::stats::transfer(
            &mut self.sim.context_mut().world,
            crate::stats::Account::Player(c as i32),
            crate::stats::Account::Genesis,
            1,
            crate::stats::TransferKind::WriteOff,
        );
        self.quarantine(r)
    }
}

#[cfg(feature = "testing")]
impl Session {
    pub fn stage_turn(&mut self, turn: i32) {
        self.sim.context_mut().clock_mut().turn = turn;
        self.bump();
    }
    pub fn stage_visit(&mut self, k: QuoteKey, price: i32) {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<PlayerState>().node = k.site;
        let markets = ctx.world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(k.site as usize, k.good).unwrap();
        markets.price[cell] = price;
        self.bump();
    }
}

#[cfg(feature = "scenario")]
#[path = "transport.rs"]
pub mod transport;
