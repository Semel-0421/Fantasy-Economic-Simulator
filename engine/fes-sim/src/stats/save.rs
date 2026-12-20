//! Versioned save payload for aggregates, the active journal and archived source records.
use super::aggregate::{
    Flows, GroupFlows, IntragroupReconciliation, NodeFlows, QuarterStats, Scope, StatsHistory,
};
use super::freight::FreightDelivery;
use super::journal::{ForeignHouseholdSale, MerchantOwnerChange, OwnerChange, RateSpan};
use super::{Account, Accrual, ForeignFlow, GoodsRecord, Journal, Record, Sector, TransferKind};
use crate::agents::{FacilityTable, GroupTable};
use crate::economy::{CurrencyState, MarketStore};
use crate::{SimError, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_save::{RawSection, STATISTICS_SECTION_KEY};
use std::collections::{BTreeMap, VecDeque};
use std::io;

mod deferred;
mod journal_archive;
mod rollback;
mod validation;
pub use journal_archive::{JournalArchive, JournalPeriod};
pub(super) use relocation::{validate_relocation_accounts, validate_relocation_locations};
#[cfg(feature = "testing")]
pub(crate) use replay::{apply_journal_observations, JournalCursor};
pub(crate) use rollback::StatsRollback;
use validation::{in_range, validate};
pub(super) use validation::{validate_merchant_ownership, validate_metadata};

const LEGACY_VERSION: i32 = 18;
const CARRIAGE_LINKS_VERSION: i32 = 19;
const FREIGHT_SERVICES_VERSION: i32 = 20;
const MERCHANT_OWNERSHIP_VERSION: i32 = 21;
const RELOCATION_VERSION: i32 = 22;
// Lane A uses 23 for outside equity.
const METAL_YEARS_VERSION: i32 = 24;
type Reader<'a> = DotNetReader<'a>;
type Writer = DotNetWriter<Vec<u8>>;

fn stats_version(world: &WorldState) -> i32 {
    if !world.metal_years.preempted.is_empty() || !world.metal_years.supply.is_empty() {
        METAL_YEARS_VERSION
    } else if world.journal.has_relocation_evidence() || world.journal_archive.has_relocation() {
        RELOCATION_VERSION
    } else if !world.journal.merchant_ownership.is_empty()
        || world.journal_archive.has_merchant_ownership()
    {
        MERCHANT_OWNERSHIP_VERSION
    } else if !world.journal.freight_services.is_empty()
        || world.journal_archive.has_freight_services()
        || world.production_evidence.has_transport_intermediate()
    {
        FREIGHT_SERVICES_VERSION
    } else if !world.journal.carriage_links.is_empty() || world.journal_archive.has_carriage_links()
    {
        CARRIAGE_LINKS_VERSION
    } else {
        LEGACY_VERSION
    }
}

/// Where a section keeps the archived journal periods.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Periods {
    Stored,
    Live,
}

pub(crate) fn save_section(world: &WorldState) -> RawSection {
    write_section(world, Periods::Stored, None)
}

/// The journal's parts of the section, in section order.
const JOURNAL_PARTS: usize = 6;

fn write_journal_part(
    journal: &Journal,
    version: i32,
    part: usize,
    w: &mut Writer,
) -> io::Result<()> {
    match part {
        0 => journal.write(w),
        1 => write_external_inventory_costs(journal, w),
        2 => journal.quoted_purchases.write(w),
        3 => journal.withheld_resale_fees.write(w),
        4 => journal.player_sale_costs.write(w),
        _ => write_journal_links(journal, version, w),
    }
}

/// The journal as it is written into a section of `version`.
struct JournalParts {
    version: i32,
    parts: [Vec<u8>; JOURNAL_PARTS],
}

impl JournalParts {
    fn capture(world: &WorldState) -> Self {
        let version = stats_version(world);
        let parts = std::array::from_fn(|part| {
            let mut w = Writer::new(Vec::new());
            write_journal_part(&world.journal, version, part, &mut w).expect("writing to Vec");
            w.into_inner()
        });
        Self { version, parts }
    }

    fn bytes(&self) -> usize {
        self.parts.iter().map(Vec::len).sum()
    }
}

/// With `journal`, the section holds those journal parts beside the world's other evidence.
fn write_section(
    world: &WorldState,
    periods: Periods,
    journal: Option<&JournalParts>,
) -> RawSection {
    let version = journal.map_or_else(|| stats_version(world), |saved| saved.version);
    let mut w = Writer::new(Vec::new());
    let journal_part = |w: &mut Writer, part: usize| match journal {
        Some(saved) => {
            let mut bytes = std::mem::replace(w, Writer::new(Vec::new())).into_inner();
            bytes.extend_from_slice(&saved.parts[part]);
            *w = Writer::new(bytes);
        }
        None => write_journal_part(&world.journal, version, part, w).expect("writing to Vec"),
    };
    world.stats_history.write(&mut w).expect("writing to Vec");
    journal_part(&mut w, 0);
    world.price_evidence.write(&mut w).expect("writing to Vec");
    world.loss_evidence.write(&mut w).expect("writing to Vec");
    world
        .regional_evidence
        .write(&mut w)
        .expect("writing to Vec");
    world
        .production_evidence
        .write(&mut w)
        .expect("writing to Vec");
    world
        .group_statements
        .rows
        .write(&mut w)
        .expect("writing to Vec");
    world.facility_basis.write(&mut w).expect("writing to Vec");
    world.fraud.write(&mut w).expect("writing to Vec");
    world
        .group_statements
        .reported
        .write(&mut w)
        .expect("writing to Vec");
    world.newspapers.write(&mut w).expect("writing to Vec");
    world.bond_evidence.write(&mut w).expect("writing to Vec");
    if periods == Periods::Stored {
        world.journal_archive.write(&mut w).expect("writing to Vec");
    }
    journal_part(&mut w, 1);
    world.inventory_notes.write(&mut w).expect("writing to Vec");
    journal_part(&mut w, 2);
    journal_part(&mut w, 3);
    world
        .freight_evidence
        .write(&mut w)
        .expect("writing to Vec");
    world
        .merchant_freight
        .write(&mut w)
        .expect("writing to Vec");
    world.venture_freight.write(&mut w).expect("writing to Vec");
    world
        .loss_evidence
        .carrying
        .write(&mut w)
        .expect("writing to Vec");
    journal_part(&mut w, 4);
    world
        .journal_archive
        .reconciliation
        .write(&mut w)
        .expect("writing to Vec");
    journal_part(&mut w, 5);
    if version >= METAL_YEARS_VERSION {
        world.metal_years.write(&mut w).expect("writing to Vec");
    }
    RawSection {
        key: STATISTICS_SECTION_KEY.to_owned(),
        version,
        bytes: w.into_inner(),
    }
}

fn write_journal_links(journal: &Journal, version: i32, w: &mut Writer) -> io::Result<()> {
    if version >= CARRIAGE_LINKS_VERSION || !journal.foreign_household_sales.is_empty() {
        journal.foreign_household_sales.write(w)?;
    }
    if version >= CARRIAGE_LINKS_VERSION {
        journal.carriage_links.write(w)?;
    }
    if version >= FREIGHT_SERVICES_VERSION {
        journal.freight_services.write(w)?;
    }
    if version >= MERCHANT_OWNERSHIP_VERSION {
        journal.merchant_ownership.write(w)?;
    }
    if version >= RELOCATION_VERSION {
        journal.relocation_locations.write(w)?;
    }
    Ok(())
}

fn read_since<T: Wire + Default>(
    r: &mut Reader<'_>,
    version: i32,
    first: i32,
) -> Result<T, SimError> {
    if version >= first {
        T::read(r)
    } else {
        Ok(T::default())
    }
}

pub(crate) fn load_section(
    world: &mut WorldState,
    section: &RawSection<&[u8]>,
) -> Result<(), SimError> {
    read_section(world, section, Periods::Stored)
}

/// Everything a statistics section holds, read and checked before the world takes any of it.
struct SectionParts {
    history: StatsHistory,
    journal: Journal,
    prices: super::prices::PriceEvidence,
    losses: super::losses::LossEvidence,
    regional: super::regional::RegionalEvidence,
    production: super::production_accounts::ProductionEvidence,
    statements: super::statement_history::GroupStatements,
    basis: super::facility_basis::FacilityBasis,
    fraud: super::fraud::FraudState,
    newspapers: super::news::Newspapers,
    bonds: super::bond_evidence::BondEvidence,
    journal_archive: Option<JournalArchive>,
    tail: SectionTail,
}

/// The parts of a section that only later versions carry.
struct SectionTail {
    metals: super::office::MetalYears,
    inventory_notes: super::inventory::InventoryNotes,
    freight: super::freight::FreightEvidence,
    merchant_freight: super::freight::FreightEvidence,
    venture_freight: super::freight::FreightEvidence,
    reconciliation: BTreeMap<i32, BTreeMap<usize, IntragroupReconciliation>>,
}

fn read_section(
    world: &mut WorldState,
    section: &RawSection<&[u8]>,
    periods: Periods,
) -> Result<(), SimError> {
    if !(1..=RELOCATION_VERSION).contains(&section.version)
        && section.version != METAL_YEARS_VERSION
    {
        return Err(SimError::Invalid(format!(
            "unsupported {STATISTICS_SECTION_KEY} section version {}",
            section.version
        )));
    }
    let mut r = Reader::new(section.bytes);
    let parts = read_parts(&mut r, section.version, world, periods)?;
    parts.validate(world, r.remaining())?;
    parts.install(world);
    Ok(())
}

fn read_parts(
    r: &mut Reader<'_>,
    version: i32,
    world: &WorldState,
    periods: Periods,
) -> Result<SectionParts, SimError> {
    let history = StatsHistory::read(r)?;
    let mut journal = Journal::read(r)?;
    let prices = read_since(r, version, 2)?;
    let mut losses: super::losses::LossEvidence = read_since(r, version, 2)?;
    let regional = read_since(r, version, 2)?;
    let production = read_since(r, version, 2)?;
    let mut statements = if version >= 3 {
        super::statement_history::GroupStatements {
            rows: Vec::read(r)?,
            ..Default::default()
        }
    } else {
        Default::default()
    };
    let basis = if version >= 3 {
        super::facility_basis::FacilityBasis::read(r)?
    } else {
        Default::default()
    };
    let fraud = statement_save::read_fraud(r, version, world, &mut statements)?;
    let newspapers = news_save::read_press(r, version, world)?;
    let bonds = if version >= 6 {
        let evidence = super::bond_evidence::BondEvidence::read(r)?;
        if !evidence.valid_for(world) {
            return Err(invalid("invalid bond principal observations"));
        }
        evidence
    } else {
        Default::default()
    };
    let journal_archive = match periods {
        Periods::Stored => Some(JournalArchive::read_versioned(r, version)?),
        Periods::Live => None,
    };
    let tail = read_tail(r, version, world, (&mut journal, &mut losses))?;
    Ok(SectionParts {
        history,
        journal,
        prices,
        losses,
        regional,
        production,
        statements,
        basis,
        fraud,
        newspapers,
        bonds,
        journal_archive,
        tail,
    })
}

fn read_tail(
    r: &mut Reader<'_>,
    version: i32,
    world: &WorldState,
    (journal, losses): (&mut Journal, &mut super::losses::LossEvidence),
) -> Result<SectionTail, SimError> {
    journal.external_inventory_costs = read_since(r, version, 9)?;
    let inventory_notes = read_since(r, version, 10)?;
    journal.quoted_purchases = read_since(r, version, 11)?;
    journal.withheld_resale_fees = read_since(r, version, 12)?;
    let freight = read_since(r, version, 13)?;
    let merchant_freight = read_since(r, version, 14)?;
    let venture_freight = read_since(r, version, 14)?;
    losses.carrying = read_since(r, version, 14)?;
    journal.player_sale_costs = read_since(r, version, 15)?;
    let reconciliation = read_since(r, version, 16)?;
    if version >= CARRIAGE_LINKS_VERSION || (version >= 18 && r.remaining() != 0) {
        journal.foreign_household_sales = BTreeMap::read(r)?;
    }
    if version >= CARRIAGE_LINKS_VERSION {
        read_active_journal_links(r, journal, world, version)?;
    }
    Ok(SectionTail {
        metals: read_since(r, version, METAL_YEARS_VERSION)?,
        inventory_notes,
        freight,
        merchant_freight,
        venture_freight,
        reconciliation,
    })
}

impl SectionParts {
    fn validate(&self, world: &WorldState, remaining: usize) -> Result<(), SimError> {
        let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
        let tail = &self.tail;
        if !self
            .journal_archive
            .as_ref()
            .unwrap_or(&world.journal_archive)
            .valid_reconciliation(&tail.reconciliation, groups)
        {
            return Err(invalid("invalid archived intragroup reconciliation"));
        }
        if !tail.metals.valid_for(world) {
            return Err(invalid("invalid annual metal observations"));
        }
        if !tail.freight.valid_for(world, false)
            || !tail.merchant_freight.valid_for(world, true)
            || !tail.venture_freight.valid_for(world, true)
        {
            return Err(invalid("invalid freight observations"));
        }
        validate_quoted_purchases(&self.journal)?;
        validate_inventory_notes(world, &tail.inventory_notes)?;
        validate_external_inventory_costs(&self.journal)?;
        if !statement_save::valid_basis(&self.basis, world) {
            return Err(invalid("invalid facility basis vintages"));
        }
        if !self.statements.valid_for(groups) {
            return Err(invalid("invalid group statement history"));
        }
        if remaining != 0 {
            return Err(invalid("trailing bytes"));
        }
        validate(world, &self.history, &self.journal)?;
        self.validate_evidence(world)
    }

    fn validate_evidence(&self, world: &WorldState) -> Result<(), SimError> {
        if !self.prices.valid_for(world.try_get::<MarketStore>()) {
            return Err(invalid("invalid price observations"));
        }
        let losses = &self.losses;
        if !losses.valid_for(world.try_get::<MarketStore>()) || !losses.carrying.valid_for(world) {
            return Err(invalid("invalid inventory loss observations"));
        }
        if !self.regional.valid_for(world) {
            return Err(invalid("invalid historic money or employment observations"));
        }
        if !self.production.valid_for(world) {
            return Err(invalid("invalid production observations"));
        }
        Ok(())
    }

    fn install(self, world: &mut WorldState) {
        let tail = self.tail;
        world.bond_evidence = self.bonds;
        world.freight_evidence = tail.freight;
        world.merchant_freight = tail.merchant_freight;
        world.venture_freight = tail.venture_freight;
        world.metal_years = tail.metals;
        world.newspapers = self.newspapers;
        world.fraud = self.fraud;
        world.facility_basis = self.basis;
        world.group_statements = self.statements;
        world.production_evidence = self.production;
        world.stats_history = self.history;
        world.journal = self.journal;
        if let Some(archive) = self.journal_archive {
            world.journal_archive = archive;
        }
        world.journal_archive.reconciliation = tail.reconciliation;
        world.inventory_notes = tail.inventory_notes;
        world.price_evidence = self.prices;
        world.loss_evidence = self.losses;
        world.regional_evidence = self.regional;
    }
}

fn read_active_journal_links(
    r: &mut Reader<'_>,
    journal: &mut Journal,
    world: &WorldState,
    version: i32,
) -> Result<(), SimError> {
    read_carriage_links(r, journal)?;
    if version >= FREIGHT_SERVICES_VERSION {
        journal.freight_services = BTreeMap::read(r)?;
        let currencies = world
            .try_get::<CurrencyState>()
            .map_or(0, CurrencyState::continent_count);
        let nodes = world
            .try_get::<MarketStore>()
            .map_or(0, MarketStore::market_count);
        validate_freight_services(journal, currencies, nodes)?;
    }
    journal.merchant_ownership = read_since(r, version, MERCHANT_OWNERSHIP_VERSION)?;
    if version >= RELOCATION_VERSION {
        relocation::read_relocation_links(r, journal)?;
    }
    Ok(())
}

fn validate_freight_services(
    journal: &Journal,
    currencies: usize,
    nodes: usize,
) -> Result<(), SimError> {
    if journal.freight_services.iter().any(|(&index, delivery)| {
        delivery.contract < 0
            || delivery.dispatch < 0
            || delivery.currency as usize >= currencies
            || delivery.destination as usize >= nodes
            || journal.accruals().get(index).is_none_or(|entry| {
                entry.kind != TransferKind::CarriageFreight
                    || !matches!(entry.payee, Account::Group(_))
                    || entry.payer == entry.payee
                    || entry.amount <= 0
                    || !(0..=entry.amount).contains(&delivery.unallocated_fee)
            })
    }) {
        return Err(invalid("invalid freight service evidence"));
    }
    Ok(())
}

fn read_carriage_links(r: &mut Reader<'_>, journal: &mut Journal) -> Result<(), SimError> {
    journal.carriage_links = BTreeMap::read(r)?;
    if journal.carriage_links.iter().any(|(&posting, ids)| {
        posting >= journal.records.len()
            || ids.is_empty()
            || ids
                .iter()
                .any(|&(contract, dispatch)| contract < 0 || dispatch < 0)
            || ids.windows(2).any(|pair| pair[0] >= pair[1])
    }) {
        return Err(invalid("invalid carriage posting links"));
    }
    Ok(())
}

fn invalid(reason: &str) -> SimError {
    SimError::Invalid(format!("{STATISTICS_SECTION_KEY}: {reason}"))
}

#[cfg(test)]
#[test]
fn carriage_links_reject_invalid_posting_or_ids() {
    let mut journal = Journal::default();
    journal.records.push(Record {
        payer: Account::Genesis,
        payee: Account::Households(0),
        amount: 1,
        kind: TransferKind::CarriageFreight,
        turn: 0,
    });
    for (posting, ids) in [
        (1usize, vec![(0i32, 0i32)]),
        (0, vec![]),
        (0, vec![(0, -1)]),
        (0, vec![(1, 0), (0, 0)]),
        (0, vec![(0, 0), (0, 0)]),
    ] {
        let mut w = Writer::new(Vec::new());
        BTreeMap::from([(posting, ids)]).write(&mut w).unwrap();
        let bytes = w.into_inner();
        let result = read_carriage_links(&mut Reader::new(&bytes), &mut journal);
        assert!(matches!(result, Err(SimError::Invalid(_))));
    }
}

#[cfg(test)]
#[test]
fn v1_keeps_original_flows_and_starts_new_observations_at_load() {
    let mut sim = super::journal_tests::fixture();
    for _ in 0..7 {
        sim.step().unwrap();
    }
    let world = &mut sim.context_mut().world;
    let history = world.stats_history.clone();
    let mut bytes = Writer::new(Vec::new());
    history.write(&mut bytes).unwrap();
    world.journal.write(&mut bytes).unwrap();
    let bytes = bytes.into_inner();
    let old = RawSection {
        key: STATISTICS_SECTION_KEY.to_string(),
        version: 1,
        bytes: bytes.as_slice(),
    };
    load_section(world, &old).unwrap();
    assert_eq!(world.stats_history, history);
    assert_eq!(world.price_evidence, Default::default());
    assert_eq!(world.facility_basis, Default::default());
    for _ in 7..13 {
        sim.step().unwrap();
    }
    assert_eq!(sim.world().price_evidence.quarters.back().unwrap().weeks, 6);
    assert!(sim.world().price_evidence.first_quarter.is_none());
    assert!(!sim
        .world()
        .regional_evidence
        .quarters
        .back()
        .unwrap()
        .complete());
}

#[cfg(test)]
#[test]
fn freight_channels_round_trip_and_version_thirteen_preserves_the_gap() {
    use super::freight::{FreightEvidence, UNKNOWN_SOURCE};
    let mut sim = super::journal_tests::seeded_fixture();
    let ctx = sim.context_mut();
    ctx.world.get_mut::<crate::SimClock>().turn = 1;
    let world = &mut ctx.world;
    world.freight_evidence.record(0, 0, 1, 0, 3);
    world.merchant_freight.record(0, 0, 1, 0, 5);
    world.venture_freight.record(0, UNKNOWN_SOURCE, 1, 0, 7);
    let saved = save_section(world);
    world.merchant_freight = Default::default();
    world.venture_freight = Default::default();
    load_section(
        world,
        &RawSection {
            key: STATISTICS_SECTION_KEY.to_owned(),
            version: saved.version,
            bytes: saved.bytes.as_slice(),
        },
    )
    .unwrap();
    assert_eq!(
        world.merchant_freight.quarter(1, 1).unwrap().delivered[&(0, 1, 0)],
        5
    );
    assert_eq!(
        world.venture_freight.quarter(1, 1).unwrap().delivered[&(UNKNOWN_SOURCE, 1, 0)],
        7
    );

    world.merchant_freight = Default::default();
    world.venture_freight = Default::default();
    let mut legacy = save_section(world).bytes;
    legacy.truncate(
        legacy.len()
            - 2 * FreightEvidence::MIN_BYTES
            - 2 * usize::MIN_BYTES
            - super::losses::CarryingLossEvidence::MIN_BYTES,
    );
    load_section(
        world,
        &RawSection {
            key: STATISTICS_SECTION_KEY.to_owned(),
            version: 13,
            bytes: legacy.as_slice(),
        },
    )
    .unwrap();
    assert_eq!(
        world.freight_evidence.quarter(1, 1).unwrap().delivered[&(0, 1, 0)],
        3
    );
    assert!(world.merchant_freight.quarter(1, 1).is_none());
    assert!(world.venture_freight.quarter(1, 1).is_none());
}

#[test]
fn version_six_delivery_rows_keep_their_original_meaning() {
    use super::production_accounts::{ProductionClass, ProductionTotals};
    let mut sim = super::journal_tests::seeded_fixture();
    let world = &mut sim.context_mut().world;
    let facility = world.get::<FacilityTable>();
    let node = facility.node[0];
    let industry = facility.def_index[0];
    let history = &mut world.production_evidence.current;
    // Version-six wire tags for delivered offer, pooled cash and bill face.
    for (tag, amount) in [(12, 75), (13, 30), (14, 10)] {
        history.totals.insert(
            (node, industry, 0, tag),
            ProductionTotals {
                quantity: 1,
                local_value: amount,
                reference_q16: amount * i128::from(Fx::ONE_RAW),
                ..Default::default()
            },
        );
    }
    let mut bytes = save_section(world).bytes;
    // The legacy fixture predates the archive and transaction-evidence counts.
    bytes.truncate(
        bytes.len() - 10 * usize::MIN_BYTES - super::losses::CarryingLossEvidence::MIN_BYTES,
    );
    world.production_evidence = Default::default();
    load_section(
        world,
        &RawSection {
            key: STATISTICS_SECTION_KEY.to_owned(),
            version: 6,
            bytes: bytes.as_slice(),
        },
    )
    .unwrap();
    assert_eq!(world.journal_archive.closing_turns().count(), 0);
    let rows = &world.production_evidence.current.totals;
    for (class, value) in [
        (ProductionClass::DeliveredOffer, 75),
        (ProductionClass::DeliveryFloatCoins, 30),
        (ProductionClass::DeliveryBillFace, 10),
    ] {
        assert_eq!(rows[&(node, industry, 0, class as u8)].local_value, value);
    }
    assert!(!rows.contains_key(&(node, industry, 0, ProductionClass::ConsignedOutput as u8)));
}

trait Wire: Sized {
    const MIN_BYTES: usize;

    fn write(&self, w: &mut Writer) -> io::Result<()>;
    fn read(r: &mut Reader) -> Result<Self, SimError>;
}

macro_rules! wire_primitive {
    ($type:ty, $bytes:literal, $write:ident, $read:ident) => {
        impl Wire for $type {
            const MIN_BYTES: usize = $bytes;

            fn write(&self, w: &mut Writer) -> io::Result<()> {
                w.$write(*self)
            }

            fn read(r: &mut Reader) -> Result<Self, SimError> {
                Ok(r.$read()?)
            }
        }
    };
}

wire_primitive!(u8, 1, write_u8, read_u8);
wire_primitive!(u32, 4, write_u32, read_u32);
wire_primitive!(i32, 4, write_i32, read_i32);
wire_primitive!(i64, 8, write_i64, read_i64);

impl Wire for i128 {
    const MIN_BYTES: usize = 16;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        w.write_u64(*self as u64)?;
        w.write_i64((*self >> 64) as i64)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        let low = i128::from(r.read_u64()?);
        Ok((i128::from(r.read_i64()?) << 64) | low)
    }
}

impl Wire for usize {
    const MIN_BYTES: usize = 4;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        w.write_u32(u32::try_from(*self).expect("statistics count or index exceeds u32"))
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(r.read_u32()? as usize)
    }
}

impl Wire for Fx {
    const MIN_BYTES: usize = i64::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.raw().write(w)
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(Fx::from_raw(i64::read(r)?))
    }
}

macro_rules! wire_struct {
    ($type:ty { $($field:tt: $field_type:ty),+ $(,)? } $(defaulting $($transient:ident),+)?) => {
        impl Wire for $type {
            const MIN_BYTES: usize = 0 $(+ <$field_type as Wire>::MIN_BYTES)+;

            fn write(&self, w: &mut Writer) -> io::Result<()> {
                $(self.$field.write(w)?;)+
                Ok(())
            }

            fn read(r: &mut Reader) -> Result<Self, SimError> {
                Ok(Self {
                    $($field: <$field_type as Wire>::read(r)?),+,
                    $($($transient: Default::default(),)+)?
                })
            }
        }
    };
}

mod metal_year;

wire_struct!(Record {
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
    turn: i32
});
wire_struct!(GoodsRecord {
    seller: Account,
    buyer: Account,
    good: i32,
    qty: i64,
    value: i64,
    turn: i32
});
wire_struct!(Accrual {
    week: i32,
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind
});
wire_struct!(ForeignFlow { origin: i32, destination: i32, paid: Vec<usize>, received: Vec<usize> });
wire_struct!(ForeignHouseholdSale {
    goods: usize,
    first_charge: usize,
    fee: i64
});
wire_struct!(FreightDelivery {
    contract: i32,
    dispatch: i32,
    destination: i32,
    currency: i32,
    unallocated_fee: i64
});
wire_struct!(RateSpan { cash: usize, goods: usize, accruals: usize, rates: Vec<Fx> });
wire_struct!(OwnerChange {
    facility: i32,
    previous: i32,
    cash: usize,
    accruals: usize
});
wire_struct!(MerchantOwnerChange {
    merchant: i32,
    turn: i32,
    previous: i32,
    receiving: i32,
    cash: usize,
    accruals: usize,
    goods: usize,
});
wire_struct!(Journal {
    records: Vec<Record>,
    goods: Vec<GoodsRecord>,
    accruals: Vec<Accrual>,
    foreign: Vec<ForeignFlow>,
    rate_spans: Vec<RateSpan>,
    ownership: Vec<OwnerChange>,
    goods_currencies: BTreeMap<usize, i32>,
} defaulting player_consignments, external_inventory_costs, player_sale_costs, quoted_purchases, withheld_resale_fees, foreign_household_sales, carriage_links, freight_services, merchant_ownership, relocation_locations, relocation_cash_posted, week);

mod intermediation;
#[cfg(feature = "testing")]
mod replay;
use intermediation::{
    validate_external_inventory_costs, validate_inventory_notes, validate_player_sale_costs,
    validate_quoted_purchases, write_external_inventory_costs,
};

mod freight;
#[path = "price_save.rs"]
mod price_save;
mod relocation;
#[path = "statement_save.rs"]
mod statement_save;

wire_struct!(Flows {
    cash: BTreeMap<(Sector, Sector, TransferKind), i64>,
    accruals: BTreeMap<(Sector, Sector, TransferKind), i64>,
    goods: BTreeMap<(i32, Sector, Sector), i64>,
});
wire_struct!(NodeFlows {
    cash_received: BTreeMap<TransferKind, i64>,
    cash_paid: BTreeMap<TransferKind, i64>,
    accrued_income: BTreeMap<TransferKind, i64>,
    accrued_expense: BTreeMap<TransferKind, i64>,
});
wire_struct!(GroupFlows { by_node: BTreeMap<i32, NodeFlows> });
wire_struct!(QuarterStats {
    year: i32,
    quarter: u8,
    by_scope: BTreeMap<Scope, Flows>,
    by_group: Vec<GroupFlows>,
});

impl<A: Wire, B: Wire, C: Wire> Wire for (A, B, C) {
    const MIN_BYTES: usize = A::MIN_BYTES + B::MIN_BYTES + C::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.0.write(w)?;
        self.1.write(w)?;
        self.2.write(w)
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok((A::read(r)?, B::read(r)?, C::read(r)?))
    }
}

fn read_count(r: &mut Reader, min_bytes: usize) -> Result<usize, SimError> {
    let count = usize::read(r)?;
    if count > r.remaining() / min_bytes {
        return Err(IoError::InvalidLength.into());
    }
    Ok(count)
}

impl<T: Wire> Wire for Vec<T> {
    const MIN_BYTES: usize = usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.len().write(w)?;
        for value in self {
            value.write(w)?;
        }
        Ok(())
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        let count = read_count(r, T::MIN_BYTES)?;
        // A count alone cannot trigger a large allocation before elements have been validated.
        let mut values = Vec::new();
        for _ in 0..count {
            values.push(T::read(r)?);
        }
        Ok(values)
    }
}

impl<K: Wire + Ord, V: Wire> Wire for BTreeMap<K, V> {
    const MIN_BYTES: usize = usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.len().write(w)?;
        for (key, value) in self {
            key.write(w)?;
            value.write(w)?;
        }
        Ok(())
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        let count = read_count(r, K::MIN_BYTES + V::MIN_BYTES)?;
        let mut map = BTreeMap::new();
        for _ in 0..count {
            let key = K::read(r)?;
            if map.last_key_value().is_some_and(|(prev, _)| &key <= prev) {
                return Err(invalid("map keys out of order or duplicated"));
            }
            map.insert(key, V::read(r)?);
        }
        Ok(map)
    }
}

fn history(r: &mut Reader, max: usize, annual: bool) -> Result<VecDeque<QuarterStats>, SimError> {
    let count = read_count(r, QuarterStats::MIN_BYTES)?;
    if count > max {
        return Err(invalid("history exceeds retention"));
    }
    let mut rows: VecDeque<QuarterStats> = VecDeque::with_capacity(count);
    for _ in 0..count {
        let row = QuarterStats::read(r)?;
        let valid_quarter = if annual {
            row.quarter == 0
        } else {
            (1..=4).contains(&row.quarter)
        };
        if row.year <= 0
            || !valid_quarter
            || rows
                .back()
                .is_some_and(|prev| (prev.year, prev.quarter) >= (row.year, row.quarter))
        {
            return Err(invalid("invalid or out-of-order history period"));
        }
        rows.push_back(row);
    }
    Ok(rows)
}

impl Wire for StatsHistory {
    const MIN_BYTES: usize = 2 * usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        for rows in [&self.quarters, &self.yearly] {
            rows.len().write(w)?;
            for stats in rows {
                stats.write(w)?;
            }
        }
        Ok(())
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(Self {
            quarters: history(r, super::aggregate::QUARTER_HISTORY, false)?,
            yearly: history(r, super::aggregate::YEAR_HISTORY, true)?,
        })
    }
}

macro_rules! wire_enum {
    ($type:ty { $($tag:literal => $variant:ident $(($id:ident))?),+ $(,)? }) => {
        impl Wire for $type {
            const MIN_BYTES: usize = u8::MIN_BYTES;

            fn write(&self, w: &mut Writer) -> io::Result<()> {
                match self {
                    $(Self::$variant $(($id))? => {
                        ($tag as u8).write(w)?;
                        $($id.write(w)?;)?
                    })+
                }
                Ok(())
            }

            fn read(r: &mut Reader) -> Result<Self, SimError> {
                match u8::read(r)? {
                    $($tag => Ok(Self::$variant $( (wire_enum!(@id r, $id)?) )?)),+,
                    _ => Err(invalid(concat!("unknown ", stringify!($type), " tag"))),
                }
            }
        }
    };
    (@id $r:ident, $id:ident) => { i32::read($r) };
}

#[path = "news_save.rs"]
mod news_save;

wire_enum!(Account {
    0 => Households(id), 1 => Merchant(id), 2 => Facility(id), 3 => Group(id),
    4 => Venture(id), 5 => Noble(id), 6 => Player(id), 7 => Float(id),
    8 => BankReserve(id), 9 => InternationalReserve(id), 10 => RequestEscrow(id), 11 => Genesis,
    12 => ContractEscrow(id), 13 => CompanyTaxHold(id), 14 => RelocationCash(id),
    15 => NationalCustody(id), 16 => BankVault(id), 17 => BankTerm(id), 18 => BankFund(id),
    19 => BankGuarantee(id), 20 => PostalTransit(id),
});
wire_enum!(Scope { 0 => World, 1 => Continent(id), 2 => Nation(id), 3 => Region(id) });
wire_enum!(Sector { 0 => S2, 1 => S11, 2 => S12, 3 => S13, 4 => S14, 5 => S15 });
wire_enum!(TransferKind {
    0 => Purchase, 1 => Wage, 2 => Rent, 3 => Tax, 4 => Subsidy, 5 => Interest,
    6 => Dividend, 7 => ShareIssue, 8 => BondIssue, 9 => BondRedeem, 10 => Loan, 11 => Repay,
    12 => Deposit, 13 => Withdraw, 14 => Premium, 15 => Claim, 16 => Fee, 17 => Seizure,
    18 => Transfer, 19 => Seeding, 20 => Mint, 21 => WriteOff, 22 => Construction, 23 => StorageFee, 24 => MarketCommission, 25 => FxFee,
    26 => ShipperToll, 27 => LobbyFee, 28 => RouteFee, 29 => EscortFee, 30 => Upkeep, 31 => SurplusLevy,
    32 => WeeklyWage, 33 => StolenCash, 34 => CollateralSeizure, 35 => InternalFunding,
    36 => CarriageFreight, 37 => CarriageDamages, 38 => DelayPenalty,
    39 => CompanyTax, 40 => CompanyTaxRefund,
    41 => AgencyCommission, 42 => AgencyPenalty, 43 => StorageReimbursement,
    44 => CompanyTaxDistribution, 45 => MiningRight, 46 => MetalPurchase,
});

#[cfg(feature = "testing")]
impl Account {
    pub(crate) fn write_snapshot(self, w: &mut Writer) {
        self.write(w).unwrap();
    }
    pub(crate) fn read_snapshot(r: &mut Reader) -> Result<Self, SimError> {
        Self::read(r)
    }
}

/// The journal's account and transfer-kind codes, shared with the receipt book.
pub(crate) fn write_account_code(account: Account, w: &mut Writer) {
    account.write(w).expect("in-memory write");
}

pub(crate) fn read_account_code(r: &mut Reader) -> Result<Account, IoError> {
    Account::read(r).map_err(|_| IoError::InvalidLength)
}

pub(crate) fn write_kind_code(kind: TransferKind, w: &mut Writer) {
    kind.write(w).expect("in-memory write");
}

pub(crate) fn read_kind_code(r: &mut Reader) -> Result<TransferKind, IoError> {
    TransferKind::read(r).map_err(|_| IoError::InvalidLength)
}
