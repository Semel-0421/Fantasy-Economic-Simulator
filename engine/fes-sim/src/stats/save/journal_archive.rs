use super::deferred::{Deferred, Meter};
use super::intermediation::validate_foreign_household_sales;
use super::relocation::read_archived_relocation_links;
use super::validation::validate_merchant_ownership;
use super::{
    invalid, read_carriage_links, read_count, validate_external_inventory_costs,
    validate_freight_services, validate_player_sale_costs, validate_quoted_purchases,
    write_external_inventory_costs, write_journal_links, Reader, Wire, Writer,
    CARRIAGE_LINKS_VERSION, FREIGHT_SERVICES_VERSION, MERCHANT_OWNERSHIP_VERSION,
    RELOCATION_VERSION,
};
use crate::agents::{AgentTable, FacilityTable};
use crate::economy::CurrencyState;
use crate::stats::aggregate::IntragroupReconciliation;
use crate::stats::Journal;
use crate::{SimContext, SimError};
use fes_core::Fx;
use flate2::{write::ZlibEncoder, Compression, Decompress, FlushDecompress, Status};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{self, Write};

// An uncompressed period had to fit within the save container's signed section length.
const MAX_RAW_PERIOD_LEN: usize = i32::MAX as usize;
const TAGGED_ARCHIVE_VERSION: i32 = 17;
const DEFLATE_TAG: u8 = 1;
const DEFLATE_WITH_CARRIAGE_LINKS_TAG: u8 = 2;
const DEFLATE_WITH_FREIGHT_SERVICES_TAG: u8 = 3;
const DEFLATE_WITH_MERCHANT_OWNERSHIP_TAG: u8 = 4;
const DEFLATE_WITH_RELOCATION_TAG: u8 = 5;
/// The compression runs inside the hand-over where there are no threads.
const HAND_OVER_TIMER: &str = if cfg!(target_arch = "wasm32") {
    "quarter_close/archive_compress"
} else {
    "quarter_close/archive_hand_over"
};

fn links_version(tag: u8) -> i32 {
    match tag {
        DEFLATE_WITH_RELOCATION_TAG => RELOCATION_VERSION,
        DEFLATE_WITH_MERCHANT_OWNERSHIP_TAG => MERCHANT_OWNERSHIP_VERSION,
        DEFLATE_WITH_FREIGHT_SERVICES_TAG => FREIGHT_SERVICES_VERSION,
        DEFLATE_WITH_CARRIAGE_LINKS_TAG => CARRIAGE_LINKS_VERSION,
        _ => super::LEGACY_VERSION,
    }
}

fn write_archive_links(journal: &Journal, out: &mut Writer) -> u8 {
    let (tag, version) = if journal.has_relocation_evidence() {
        (DEFLATE_WITH_RELOCATION_TAG, RELOCATION_VERSION)
    } else if !journal.merchant_ownership.is_empty() {
        (
            DEFLATE_WITH_MERCHANT_OWNERSHIP_TAG,
            MERCHANT_OWNERSHIP_VERSION,
        )
    } else if !journal.freight_services.is_empty() {
        (DEFLATE_WITH_FREIGHT_SERVICES_TAG, FREIGHT_SERVICES_VERSION)
    } else if !journal.carriage_links.is_empty() {
        (DEFLATE_WITH_CARRIAGE_LINKS_TAG, CARRIAGE_LINKS_VERSION)
    } else {
        (DEFLATE_TAG, super::LEGACY_VERSION)
    };
    write_journal_links(journal, version, out).expect("writing to Vec");
    tag
}

#[derive(PartialEq)]
enum ArchivedPeriod {
    Raw(Vec<u8>),
    Deflate {
        raw_len: usize,
        sha256: [u8; 32],
        bytes: Vec<u8>,
        tag: u8,
    },
}

impl ArchivedPeriod {
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        match self {
            Self::Raw(bytes) => {
                0u8.write(w)?;
                bytes.len().write(w)?;
                w.write_bytes(bytes)
            }
            Self::Deflate {
                raw_len,
                sha256,
                bytes,
                tag,
            } => {
                tag.write(w)?;
                bytes.len().write(w)?;
                raw_len.write(w)?;
                w.write_bytes(sha256)?;
                w.write_bytes(bytes)
            }
        }
    }

    fn stored_len(&self) -> usize {
        let head = i32::MIN_BYTES + u8::MIN_BYTES + usize::MIN_BYTES;
        match self {
            Self::Raw(bytes) => head + bytes.len(),
            Self::Deflate { sha256, bytes, .. } => {
                head + usize::MIN_BYTES + sha256.len() + bytes.len()
            }
        }
    }

    fn read(r: &mut Reader, version: i32) -> Result<Self, SimError> {
        let tag = if version >= TAGGED_ARCHIVE_VERSION {
            u8::read(r)?
        } else {
            0
        };
        let stored_len = usize::read(r)?;
        match (tag, version) {
            (0, _) => Ok(Self::Raw(r.read_bytes(stored_len)?.to_vec())),
            (DEFLATE_TAG, _)
            | (DEFLATE_WITH_CARRIAGE_LINKS_TAG, CARRIAGE_LINKS_VERSION..)
            | (DEFLATE_WITH_FREIGHT_SERVICES_TAG, FREIGHT_SERVICES_VERSION..)
            | (DEFLATE_WITH_MERCHANT_OWNERSHIP_TAG, MERCHANT_OWNERSHIP_VERSION..)
            | (DEFLATE_WITH_RELOCATION_TAG, RELOCATION_VERSION..) => {
                let raw_len = usize::read(r)?;
                if raw_len == 0 || raw_len > MAX_RAW_PERIOD_LEN || stored_len == 0 {
                    return Err(invalid("invalid DEFLATE journal archive length"));
                }
                let mut sha256 = [0; 32];
                sha256.copy_from_slice(r.read_bytes(32)?);
                Ok(Self::Deflate {
                    raw_len,
                    sha256,
                    bytes: r.read_bytes(stored_len)?.to_vec(),
                    tag,
                })
            }
            _ => Err(invalid("unknown journal archive encoding")),
        }
    }

    /// Starts the compression of `raw`; the slot's readers wait for it.
    fn compress_later(raw: Vec<u8>, tag: u8) -> ArchivedSlot {
        ArchivedSlot {
            pending_tag: tag,
            period: Deferred::start((raw, tag), |(raw, tag)| Self::compress(raw, *tag)),
        }
    }

    fn compress(raw: &[u8], tag: u8) -> Self {
        assert!(
            raw.len() <= MAX_RAW_PERIOD_LEN,
            "journal period exceeds save size limit"
        );
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(raw).expect("writing to Vec");
        Self::Deflate {
            raw_len: raw.len(),
            sha256: Sha256::digest(raw).into(),
            bytes: encoder.finish().expect("writing to Vec"),
            tag,
        }
    }

    fn tag(&self) -> u8 {
        match self {
            Self::Raw(_) => 0,
            Self::Deflate { tag, .. } => *tag,
        }
    }

    fn links_version(&self) -> i32 {
        links_version(self.tag())
    }

    fn raw_bytes(&self) -> Result<Cow<'_, [u8]>, SimError> {
        let (raw_len, sha256, bytes) = match self {
            Self::Raw(bytes) => return Ok(Cow::Borrowed(bytes)),
            Self::Deflate {
                raw_len,
                sha256,
                bytes,
                ..
            } => (*raw_len, sha256, bytes),
        };
        let mut decoder = Decompress::new(true);
        let mut chunk = [0; 32 * 1024];
        let mut raw = Vec::new();
        loop {
            let offset = decoder.total_in() as usize;
            let status = decoder
                .decompress(&bytes[offset..], &mut chunk, FlushDecompress::None)
                .map_err(|_| invalid("invalid DEFLATE journal archive"))?;
            if decoder.total_out() > raw_len as u64 {
                return Err(invalid("archived journal length mismatch"));
            }
            let required = decoder.total_out() as usize;
            let produced = required - raw.len();
            if required > raw.capacity() {
                let capacity = required.max(raw.capacity() * 2).min(raw_len);
                raw.try_reserve_exact(capacity - raw.len())
                    .map_err(|_| invalid("cannot allocate archived journal"))?;
            }
            raw.extend_from_slice(&chunk[..produced]);
            if status == Status::StreamEnd {
                break;
            }
            if produced == 0 && decoder.total_in() as usize == offset {
                return Err(invalid("incomplete DEFLATE journal archive"));
            }
        }
        if decoder.total_in() != bytes.len() as u64 {
            return Err(invalid("trailing DEFLATE journal archive bytes"));
        }
        if raw.len() != raw_len {
            return Err(invalid("archived journal length mismatch"));
        }
        if Sha256::digest(&raw)[..] != sha256[..] {
            return Err(invalid("archived journal SHA-256 mismatch"));
        }
        Ok(Cow::Owned(raw))
    }
}

/// A closed period whose bytes may still be compressing. The tag is fixed before the compression
/// starts, so reading it never waits; `get` is the only way to the bytes.
struct ArchivedSlot {
    pending_tag: u8,
    period: Deferred<ArchivedPeriod>,
}

impl ArchivedSlot {
    fn ready(period: ArchivedPeriod) -> Self {
        Self {
            pending_tag: period.tag(),
            period: Deferred::ready(period),
        }
    }

    fn get(&self, meter: &Meter) -> &ArchivedPeriod {
        self.period.get(meter)
    }

    fn links_version(&self) -> i32 {
        links_version(self.period.peek().map_or(self.pending_tag, |p| p.tag()))
    }
}

/// Closed periods stay encoded until an audit requests a specific closing turn.
#[derive(Default)]
pub struct JournalArchive {
    periods: BTreeMap<i32, ArchivedSlot>,
    meter: Meter,
    pub(super) reconciliation: BTreeMap<i32, BTreeMap<usize, IntragroupReconciliation>>,
}

pub struct JournalPeriod {
    pub closing_turn: i32,
    pub journal: Journal,
    /// Fallbacks for postings after the last recorded rate or ownership change.
    pub closing_rates: Vec<Fx>,
    pub facility_groups: Vec<i32>,
    pub merchant_groups: Vec<i32>,
    /// Closing positions keyed by group and settlement currency.
    pub closing_inventory: Vec<(i32, i32, crate::stats::inventory::MarketInventory)>,
}

impl JournalArchive {
    pub(crate) fn close(
        ctx: &mut SimContext,
        reconciliation: BTreeMap<usize, IntragroupReconciliation>,
    ) {
        let mark = ctx.world.probe().timer();
        let turn = ctx.turn();
        let world = &mut ctx.world;
        let ser = world.probe().timer();
        let mut out = Writer::new(Vec::new());
        world.journal.write(&mut out).expect("writing to Vec");
        world
            .get::<CurrencyState>()
            .exchange_rate
            .write(&mut out)
            .expect("writing to Vec");
        let facilities = world
            .try_get::<FacilityTable>()
            .map_or(&[][..], |table| table.group.as_slice());
        let merchants = world
            .try_get::<AgentTable>()
            .map_or(&[][..], |table| table.group.as_slice());
        for groups in [facilities, merchants] {
            groups.len().write(&mut out).expect("writing to Vec");
            for group in groups {
                group.write(&mut out).expect("writing to Vec");
            }
        }
        write_external_inventory_costs(&world.journal, &mut out).expect("writing to Vec");
        let inv = world.probe().timer();
        let inventory: Vec<_> = crate::stats::inventory::group_inventory(
            world,
            ctx.services.get::<crate::world::NodeTable>(),
        )
        .into_iter()
        .map(|((group, currency), totals)| (group, currency, totals))
        .collect();
        world.probe().stop("quarter_close/archive_inventory", inv);
        inventory.write(&mut out).expect("writing to Vec");
        world
            .journal
            .quoted_purchases
            .write(&mut out)
            .expect("writing to Vec");
        world
            .journal
            .withheld_resale_fees
            .write(&mut out)
            .expect("writing to Vec");
        world
            .journal
            .player_sale_costs
            .write(&mut out)
            .expect("writing to Vec");
        let tag = write_archive_links(&world.journal, &mut out);
        world.probe().stop("quarter_close/archive_serialise", ser);
        crate::stats::inventory::close_notes(
            &mut world.inventory_notes,
            turn,
            &inventory,
            &world.journal,
        );
        world.journal_archive.settled().for_each(drop);
        let zip = world.probe().timer();
        let period = ArchivedPeriod::compress_later(out.into_inner(), tag);
        world.probe().stop(HAND_OVER_TIMER, zip);
        world.journal_archive.periods.insert(turn, period);
        if reconciliation.is_empty() {
            world.journal_archive.reconciliation.remove(&turn);
        } else {
            world
                .journal_archive
                .reconciliation
                .insert(turn, reconciliation);
        }
        world.journal.clear();
        world.probe().stop("quarter_close/archive", mark);
    }

    /// Every period with its bytes, waiting for the ones still compressing.
    fn settled(&self) -> impl Iterator<Item = (i32, &ArchivedPeriod)> {
        let periods = self.periods.iter();
        periods.map(|(&turn, slot)| (turn, slot.get(&self.meter)))
    }

    fn period(&self, closing_turn: i32) -> Option<&ArchivedPeriod> {
        Some(self.periods.get(&closing_turn)?.get(&self.meter))
    }

    #[cfg(test)]
    fn period_mut(&mut self, closing_turn: i32) -> Option<&mut ArchivedPeriod> {
        Some(
            self.periods
                .get_mut(&closing_turn)?
                .period
                .get_mut(&self.meter),
        )
    }

    /// The byte length `write` produces for the periods.
    #[cfg(feature = "testing")]
    pub(super) fn stored_len(&self) -> usize {
        let periods = self.settled().map(|(_, period)| period.stored_len());
        usize::MIN_BYTES + periods.sum::<usize>()
    }

    /// `stored_len` without the periods no reader has waited for yet. It follows the readers on
    /// this thread, never the worker's progress.
    pub(super) fn settled_len(&self) -> usize {
        let periods = self.periods.values().filter_map(|slot| slot.period.peek());
        usize::MIN_BYTES + periods.map(ArchivedPeriod::stored_len).sum::<usize>()
    }

    /// Moves the time spent compressing, and waiting for it, into the turn's probe rows.
    pub(crate) fn report(&self, probe: &crate::probe::Probe) {
        probe.add_with("quarter_close/archive_compress", || {
            self.meter.take_worked_ms()
        });
        probe.add_with("quarter_close/archive_resolve_wait", || {
            self.meter.take_waited_ms()
        });
        probe.count_with(crate::probe::Counter::ArchiveResolveWaits, || {
            self.meter.take_waits()
        });
    }

    pub fn closing_turns(&self) -> impl Iterator<Item = i32> + '_ {
        self.periods.keys().copied()
    }

    pub(super) fn has_carriage_links(&self) -> bool {
        self.periods
            .values()
            .any(|period| period.links_version() >= CARRIAGE_LINKS_VERSION)
    }

    pub(super) fn has_freight_services(&self) -> bool {
        self.periods
            .values()
            .any(|period| period.links_version() >= FREIGHT_SERVICES_VERSION)
    }

    pub(super) fn has_merchant_ownership(&self) -> bool {
        self.periods
            .values()
            .any(|period| period.links_version() >= MERCHANT_OWNERSHIP_VERSION)
    }

    pub(super) fn has_relocation(&self) -> bool {
        self.periods
            .values()
            .any(|period| period.links_version() >= RELOCATION_VERSION)
    }

    pub(crate) fn reconciliation(
        &self,
        turn: i32,
        group: usize,
    ) -> Option<IntragroupReconciliation> {
        self.reconciliation.get(&turn)?.get(&group).copied()
    }

    /// Whether `reconciliation` names only archived periods and real findings.
    pub(super) fn valid_reconciliation(
        &self,
        reconciliation: &BTreeMap<i32, BTreeMap<usize, IntragroupReconciliation>>,
        groups: usize,
    ) -> bool {
        reconciliation.iter().all(|(turn, rows)| {
            self.periods.contains_key(turn)
                && !rows.is_empty()
                && rows.iter().all(|(&group, row)| {
                    group < groups && (row.unmatched > 0 || row.missing_basis > 0)
                })
        })
    }

    /// Decode this period only. No raw rows are decoded during ordinary save loading.
    pub fn read_period(&self, closing_turn: i32) -> Result<Option<JournalPeriod>, SimError> {
        let Some(archived) = self.period(closing_turn) else {
            return Ok(None);
        };
        let bytes = archived.raw_bytes()?;
        let mut r = Reader::new(bytes.as_ref());
        let mut period = JournalPeriod {
            closing_turn,
            journal: Journal::read(&mut r)?,
            closing_rates: Vec::read(&mut r)?,
            facility_groups: Vec::read(&mut r)?,
            merchant_groups: Vec::read(&mut r)?,
            closing_inventory: Vec::new(),
        };
        if r.remaining() != 0 {
            period.journal.external_inventory_costs = Vec::read(&mut r)?;
            validate_external_inventory_costs(&period.journal)?;
            period.closing_inventory = Vec::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.quoted_purchases = Vec::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.withheld_resale_fees = BTreeMap::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.player_sale_costs = BTreeMap::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.foreign_household_sales = BTreeMap::read(&mut r)?;
        }
        let links_version = archived.links_version();
        if links_version >= CARRIAGE_LINKS_VERSION {
            read_carriage_links(&mut r, &mut period.journal)?;
            if links_version == CARRIAGE_LINKS_VERSION && period.journal.carriage_links.is_empty() {
                return Err(invalid("missing archived carriage posting links"));
            }
        }
        if links_version >= FREIGHT_SERVICES_VERSION {
            period.journal.freight_services = BTreeMap::read(&mut r)?;
            if links_version == FREIGHT_SERVICES_VERSION
                && period.journal.freight_services.is_empty()
            {
                return Err(invalid("missing archived freight service evidence"));
            }
            validate_freight_services(
                &period.journal,
                period.closing_rates.len(),
                i32::MAX as usize,
            )?;
        }
        if links_version >= MERCHANT_OWNERSHIP_VERSION {
            period.journal.merchant_ownership = Vec::read(&mut r)?;
            if links_version == MERCHANT_OWNERSHIP_VERSION
                && period.journal.merchant_ownership.is_empty()
            {
                return Err(invalid("missing archived merchant ownership changes"));
            }
            validate_merchant_ownership(
                &period.journal,
                &period.merchant_groups,
                i32::MAX as usize,
                closing_turn,
            )?;
        }
        if links_version >= RELOCATION_VERSION {
            read_archived_relocation_links(&mut r, &mut period)?;
        }
        validate_player_sale_costs(&period.journal, period.closing_rates.len())?;
        validate_quoted_purchases(&period.journal)?;
        validate_foreign_household_sales(&period.journal)?;
        if r.remaining() != 0 {
            return Err(invalid("trailing archived journal bytes"));
        }
        Ok(Some(period))
    }
}

impl Wire for JournalArchive {
    const MIN_BYTES: usize = usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.periods.len().write(w)?;
        for (turn, period) in self.settled() {
            turn.write(w)?;
            period.write(w)?;
        }
        Ok(())
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Self::read_periods(r, RELOCATION_VERSION)
    }
}

impl JournalArchive {
    pub(super) fn read_versioned(r: &mut Reader, version: i32) -> Result<Self, SimError> {
        match version {
            1..=7 => Ok(Self::default()),
            8..RELOCATION_VERSION => Self::read_periods(r, version),
            _ => Self::read(r),
        }
    }

    fn read_periods(r: &mut Reader, version: i32) -> Result<Self, SimError> {
        let tagged = usize::from(version >= TAGGED_ARCHIVE_VERSION);
        let count = read_count(r, i32::MIN_BYTES + usize::MIN_BYTES + tagged)?;
        let mut periods = BTreeMap::new();
        for _ in 0..count {
            let turn = i32::read(r)?;
            if turn < 0
                || periods
                    .last_key_value()
                    .is_some_and(|(&previous, _)| previous >= turn)
            {
                return Err(invalid("invalid journal archive closing turn"));
            }
            periods.insert(turn, ArchivedSlot::ready(ArchivedPeriod::read(r, version)?));
        }
        Ok(Self {
            periods,
            ..Self::default()
        })
    }
}

#[cfg(test)]
#[test]
fn carriage_links_survive_active_save_and_archive_without_extra_postings() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..12 {
        sim.step().unwrap();
    }
    let closing_turn = sim.turn();
    assert_eq!(super::save_section(sim.world()).version, 18);
    let record = crate::stats::Record {
        kind: crate::stats::TransferKind::CarriageFreight,
        ..sim.world().journal.records()[0]
    };
    let mut buffered = Journal::default();
    let (mut payer, mut payee) = (record.amount, 0);
    assert_eq!(
        buffered.transfer_buffered(record, &mut payer, &mut payee),
        record.amount
    );
    buffered.link_carriage(0..1, &[(7, 12), (1, 3), (7, 12)]);
    buffered.link_carriage(0..1, &[(5, 4), (1, 3)]);
    let journal = &mut sim.context_mut().world.journal;
    let index = journal.records().len();
    journal.append(buffered);
    assert_eq!(journal.records().len(), index + 1);
    let expected = BTreeMap::from([(index, vec![(1, 3), (5, 4), (7, 12)])]);
    assert_eq!(journal.carriage_links(), &expected);
    assert_eq!(super::save_section(sim.world()).version, 19);

    fn reload(sim: &crate::Simulation) -> crate::Simulation {
        let services = &sim.context().services;
        crate::Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &sim.save(),
        )
        .unwrap()
    }

    let mut loaded = reload(&sim);
    assert_eq!(
        loaded.world().journal.records(),
        sim.world().journal.records()
    );
    assert_eq!(loaded.world().journal.carriage_links(), &expected);
    loaded.step().unwrap();
    assert!(loaded.world().journal.carriage_links().is_empty());
    assert_eq!(super::save_section(loaded.world()).version, 19);
    let loaded = reload(&loaded);
    let period = loaded
        .world()
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(period.journal.records()[index], record);
    assert_eq!(period.journal.carriage_links(), &expected);
}

#[cfg(test)]
#[test]
fn freight_service_stays_distinct_from_escrow_cash_through_active_and_archived_saves() {
    use crate::stats::freight::FreightDelivery;
    use crate::stats::{Account, Accrual, TransferKind};

    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..12 {
        sim.step().unwrap();
    }
    let week = sim.turn();
    let entry = Accrual {
        week,
        payer: Account::Group(0),
        payee: Account::Group(1),
        amount: 20,
        kind: TransferKind::CarriageFreight,
    };
    let delivery = FreightDelivery {
        contract: 7,
        dispatch: 12,
        destination: 0,
        currency: 1,
        unallocated_fee: 3,
    };
    let journal = &mut sim.context_mut().world.journal;
    let cash = journal.records().len();
    journal.accrue_freight(entry, delivery);
    assert_eq!(journal.records().len(), cash);
    assert_eq!(super::save_section(sim.world()).version, 20);

    let reload = |sim: &crate::Simulation| {
        let services = &sim.context().services;
        crate::Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &sim.save(),
        )
        .unwrap()
    };
    let mut loaded = reload(&sim);
    assert_eq!(
        loaded
            .world()
            .journal
            .freight_services()
            .collect::<Vec<_>>(),
        [(&entry, &delivery)]
    );
    loaded.step().unwrap();
    let loaded = reload(&loaded);
    assert_eq!(super::save_section(loaded.world()).version, 20);
    assert_eq!(loaded.world().journal.freight_services().count(), 0);
    let period = loaded
        .world()
        .journal_archive
        .read_period(week)
        .unwrap()
        .unwrap();
    assert_eq!(
        period.journal.freight_services().collect::<Vec<_>>(),
        [(&entry, &delivery)]
    );
}

#[cfg(test)]
fn reloaded(sim: &crate::Simulation) -> crate::Simulation {
    let services = &sim.context().services;
    crate::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap()
}

#[cfg(test)]
fn assert_corrupt_quarter_fails(sim: &mut crate::Simulation, closing_turn: i32) {
    let later = sim
        .context_mut()
        .world
        .journal_archive
        .period_mut(closing_turn + 13)
        .unwrap();
    let ArchivedPeriod::Deflate { sha256, .. } = later else {
        panic!("new quarter must be compressed");
    };
    sha256[0] ^= 1;
    let loaded = reloaded(sim);
    let archive = &loaded.world().journal_archive;
    assert!(archive.read_period(closing_turn).unwrap().is_some());
    let Err(error) = archive.read_period(closing_turn + 13) else {
        panic!("corrupt quarter must fail when requested");
    };
    assert!(error.to_string().contains("SHA-256 mismatch"));
}

#[cfg(test)]
fn assert_same_period(period: &JournalPeriod, original: &JournalPeriod) {
    assert_eq!(period.journal.records(), original.journal.records());
    assert_eq!(period.journal.goods(), original.journal.goods());
    assert_eq!(period.journal.accruals(), original.journal.accruals());
    assert_eq!(
        period.journal.foreign_flows(),
        original.journal.foreign_flows()
    );
    assert_eq!(period.closing_rates, original.closing_rates);
    assert_eq!(period.facility_groups, original.facility_groups);
    assert_eq!(period.merchant_groups, original.merchant_groups);
}

#[cfg(test)]
#[test]
#[ignore = "long gate: steps 26 turns across two quarter closes"]
fn closed_journal_survives_save_without_entering_the_next_quarter() {
    let mut sim = crate::stats::journal_tests::fixture();
    for _ in 0..12 {
        sim.step().unwrap();
    }
    let closing_turn = sim.turn();
    let first = *sim.world().journal.records().first().unwrap();
    let posted_before_close = sim.world().journal.records().len();
    sim.step().unwrap();
    assert!(sim.world().journal.records().is_empty());
    for _ in 0..14 {
        sim.step().unwrap();
    }
    let loaded = reloaded(&sim);
    let archive = &loaded.world().journal_archive;
    assert_eq!(
        archive.closing_turns().collect::<Vec<_>>(),
        [closing_turn, closing_turn + 13]
    );
    let period = archive.read_period(closing_turn).unwrap().unwrap();
    assert_eq!(period.journal.records()[0], first);
    assert!(period.journal.records().len() >= posted_before_close);
    let original = sim
        .world()
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_same_period(&period, &original);
    assert!(archive.read_period(closing_turn + 1).unwrap().is_none());
    assert!(loaded
        .world()
        .journal
        .records()
        .iter()
        .all(|r| r.turn > closing_turn + 13));

    assert_corrupt_quarter_fails(&mut sim, closing_turn);
}

#[cfg(test)]
#[test]
fn deflate_period_rejects_wrong_length_and_incomplete_stream() {
    let original = vec![42; 96 * 1024];
    let mut period = ArchivedPeriod::compress(&original, DEFLATE_TAG);
    assert_eq!(&*period.raw_bytes().unwrap(), original);
    assert!(
        matches!(&period, ArchivedPeriod::Deflate { bytes, .. } if bytes.len() < original.len())
    );
    for length in [original.len() - 1, original.len() + 1] {
        let ArchivedPeriod::Deflate { raw_len, .. } = &mut period else {
            unreachable!();
        };
        *raw_len = length;
        assert!(period
            .raw_bytes()
            .unwrap_err()
            .to_string()
            .contains("length mismatch"));
    }
    let ArchivedPeriod::Deflate { raw_len, bytes, .. } = &mut period else {
        unreachable!();
    };
    *raw_len = original.len();
    bytes.push(0);
    assert!(period
        .raw_bytes()
        .unwrap_err()
        .to_string()
        .contains("trailing DEFLATE"));
    let ArchivedPeriod::Deflate { bytes, .. } = &mut period else {
        unreachable!();
    };
    bytes.truncate(bytes.len() - 2);
    assert!(period.raw_bytes().is_err());
}

#[cfg(test)]
#[test]
#[ignore = "long gate: steps 26 turns of a seeded world"]
fn legacy_statistics_section_preserves_quarter_in_mixed_save() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    while sim.turn() < 13 {
        sim.step().unwrap();
    }
    let closing_turn = 12i32;
    let archive = &mut sim.context_mut().world.journal_archive;
    let encoded = archive.period_mut(closing_turn).unwrap();
    let raw = encoded.raw_bytes().unwrap().into_owned();
    *encoded = ArchivedPeriod::Raw(raw.clone());

    let mut section = super::save_section(sim.world());
    let mut pattern = Writer::new(Vec::new());
    1usize.write(&mut pattern).unwrap();
    closing_turn.write(&mut pattern).unwrap();
    0u8.write(&mut pattern).unwrap();
    raw.len().write(&mut pattern).unwrap();
    pattern.write_bytes(&raw[..32]).unwrap();
    let pattern = pattern.into_inner();
    let mut matches = section
        .bytes
        .windows(pattern.len())
        .enumerate()
        .filter_map(|(index, bytes)| (bytes == pattern).then_some(index));
    let index = matches.next().unwrap();
    assert!(matches.next().is_none());
    // Version 16 uses the same enclosing layout, without a per-quarter encoding tag.
    section
        .bytes
        .remove(index + usize::MIN_BYTES + i32::MIN_BYTES);
    let legacy = fes_save::RawSection {
        key: section.key,
        version: 16,
        bytes: section.bytes.as_slice(),
    };
    super::load_section(&mut sim.context_mut().world, &legacy).unwrap();
    while sim.turn() < 26 {
        sim.step().unwrap();
    }
    let services = &sim.context().services;
    let loaded = crate::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    let archive = &loaded.world().journal_archive;
    assert!(
        matches!(archive.period(closing_turn), Some(ArchivedPeriod::Raw(bytes)) if bytes == &raw)
    );
    assert!(matches!(
        archive.period(25),
        Some(ArchivedPeriod::Deflate { .. })
    ));
    assert!(archive.read_period(closing_turn).unwrap().is_some());
    assert!(archive.read_period(25).unwrap().is_some());
}

#[cfg(test)]
#[test]
fn ownership_at_each_posting_survives_save_and_quarter_close() {
    use crate::agents::GroupTable;
    use crate::clock::WEEKS_PER_QUARTER;
    use crate::stats::{finish_turn, set_facility_group, transfer, Account, Accrual, TransferKind};
    use crate::{SimClock, Simulation};

    let mut sim = crate::stats::journal_tests::fixture();
    let db = (*sim.context().services.database).clone();
    let map = (*sim.context().services.map).clone();
    let facility = Account::Facility(0);
    let prior_group = Account::Group(0);
    let node = facility.node(sim.world());
    let closing_turn = WEEKS_PER_QUARTER - 1;
    let world = &mut sim.context_mut().world;
    world.get_mut::<SimClock>().turn = closing_turn - 1;
    world.get_mut::<GroupTable>().node[0] = node;
    transfer(
        world,
        Account::Genesis,
        prior_group,
        100,
        TransferKind::Seeding,
    );
    set_facility_group(world, 0, 0);
    world.journal.clear();
    let post_trade = |world: &mut crate::WorldState, cash, interest| {
        assert_eq!(
            transfer(world, prior_group, facility, cash, TransferKind::Purchase),
            cash
        );
        world.journal.accrue(Accrual {
            week: world.get::<SimClock>().turn,
            payer: prior_group,
            payee: facility,
            amount: interest,
            kind: TransferKind::Interest,
        });
    };
    post_trade(world, 50, 5);
    set_facility_group(world, 0, 1);

    let mut resumed = Simulation::load(db.clone(), map.clone(), &sim.save()).unwrap();
    let ctx = resumed.context_mut();
    ctx.world.get_mut::<SimClock>().advance();
    post_trade(&mut ctx.world, 40, 4);
    finish_turn(ctx);
    ctx.world.get_mut::<SimClock>().advance();

    let mut reloaded = Simulation::load(db, map, &resumed.save()).unwrap();
    let world = reloaded.world();
    let quarter = world.stats_history.quarters.back().unwrap();
    let seller = &quarter.by_group[1].by_node[&node];
    let buyer = &quarter.by_group[0].by_node[&node];
    assert_eq!(seller.cash_received[&TransferKind::Purchase], 40);
    assert_eq!(buyer.cash_paid[&TransferKind::Purchase], 40);
    assert_eq!(seller.accrued_income[&TransferKind::Interest], 4);
    assert_eq!(buyer.accrued_expense[&TransferKind::Interest], 4);
    let archived = world
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(archived.facility_groups[0], 1);
    assert_eq!(archived.journal.records().len(), 2);
    assert_eq!(archived.journal.accruals().len(), 2);
    assert_eq!(archived.journal.records()[0].amount, 50);
    assert_eq!(archived.journal.records()[1].amount, 40);
    assert!(world.journal.records().is_empty());
    assert!(world.journal.accruals().is_empty());

    let ctx = reloaded.context_mut();
    ctx.world.get_mut::<SimClock>().turn += WEEKS_PER_QUARTER - 1;
    finish_turn(ctx);
    assert!(ctx.world.stats_history.quarters.back().unwrap().by_group[1]
        .by_node
        .is_empty());
}

#[cfg(test)]
mod pending_tests;
