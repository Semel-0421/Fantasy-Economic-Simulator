//! Versioned save payload for aggregates, the active journal and archived source records.
use super::aggregate::{
    Flows, GroupFlows, IntragroupReconciliation, NodeFlows, QuarterStats, Scope, StatsHistory,
};
use super::facility_basis::FacilityBasis;
use super::freight::FreightEvidence;
use super::journal::{OwnerChange, RateSpan};
use super::statement_history::GroupStatements;
use super::{Account, Accrual, ForeignFlow, GoodsRecord, Journal, Record, Sector, TransferKind};
use crate::agents::requests::{poster_for_request_id, request_id, Poster};
use crate::agents::{AgentTable, BankState, FacilityTable, GroupTable, PurseState, VentureTable};
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::{SimError, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_save::{RawSection, STATISTICS_SECTION_KEY};
use std::collections::{BTreeMap, VecDeque};
use std::io;

mod journal_archive;
pub use journal_archive::{JournalArchive, JournalPeriod};

const VERSION: i32 = 17;
type Reader<'a> = DotNetReader<'a>;
type Writer = DotNetWriter<Vec<u8>>;

pub(crate) fn save_section(world: &WorldState) -> RawSection {
    let mut w = Writer::new(Vec::new());
    world.stats_history.write(&mut w).expect("writing to Vec");
    world.journal.write(&mut w).expect("writing to Vec");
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
    world.journal_archive.write(&mut w).expect("writing to Vec");
    world
        .journal
        .external_inventory_costs
        .write(&mut w)
        .expect("writing to Vec");
    world.inventory_notes.write(&mut w).expect("writing to Vec");
    world
        .journal
        .quoted_purchases
        .write(&mut w)
        .expect("writing to Vec");
    world
        .journal
        .withheld_resale_fees
        .write(&mut w)
        .expect("writing to Vec");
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
    world
        .journal
        .player_sale_costs
        .write(&mut w)
        .expect("writing to Vec");
    world
        .journal_archive
        .reconciliation
        .write(&mut w)
        .expect("writing to Vec");
    RawSection {
        key: STATISTICS_SECTION_KEY.to_owned(),
        version: VERSION,
        bytes: w.into_inner(),
    }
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
    if !(1..=VERSION).contains(&section.version) {
        return Err(SimError::Invalid(format!(
            "unsupported {STATISTICS_SECTION_KEY} section version {}",
            section.version
        )));
    }
    let mut r = Reader::new(section.bytes);
    let history = StatsHistory::read(&mut r)?;
    let mut journal = Journal::read(&mut r)?;
    let prices: super::prices::PriceEvidence = read_since(&mut r, section.version, 2)?;
    let mut losses: super::losses::LossEvidence = read_since(&mut r, section.version, 2)?;
    let regional: super::regional::RegionalEvidence = read_since(&mut r, section.version, 2)?;
    let production: super::production_accounts::ProductionEvidence =
        read_since(&mut r, section.version, 2)?;
    let (mut statements, basis) = read_statement_data(&mut r, section.version)?;
    let fraud = statement_save::read_fraud(&mut r, section.version, world, &mut statements)?;
    let newspapers = news_save::read_press(&mut r, section.version, world)?;
    let bonds: super::bond_evidence::BondEvidence = read_since(&mut r, section.version, 6)?;
    if section.version >= 6 && !bonds.valid_for(world) {
        return Err(invalid("invalid bond principal observations"));
    }
    let mut journal_archive = JournalArchive::read_versioned(&mut r, section.version)?;
    journal.external_inventory_costs = read_since(&mut r, section.version, 9)?;
    let inventory_notes =
        read_since::<super::inventory::InventoryNotes>(&mut r, section.version, 10)?;
    journal.quoted_purchases = read_since(&mut r, section.version, 11)?;
    journal.withheld_resale_fees = read_since(&mut r, section.version, 12)?;
    let freight = read_since::<FreightEvidence>(&mut r, section.version, 13)?;
    let merchant_freight = read_since::<FreightEvidence>(&mut r, section.version, 14)?;
    let venture_freight = read_since::<FreightEvidence>(&mut r, section.version, 14)?;
    losses.carrying = read_since(&mut r, section.version, 14)?;
    journal.player_sale_costs = read_since(&mut r, section.version, 15)?;
    journal_archive.reconciliation = read_since(&mut r, section.version, 16)?;
    if !journal_archive
        .valid_reconciliation(world.try_get::<GroupTable>().map_or(0, GroupTable::count))
    {
        return Err(invalid("invalid archived intragroup reconciliation"));
    }
    if !freight.valid_for(world, false)
        || !merchant_freight.valid_for(world, true)
        || !venture_freight.valid_for(world, true)
    {
        return Err(invalid("invalid freight observations"));
    }
    validate_quoted_purchases(&journal)?;
    validate_inventory_notes(world, &inventory_notes)?;
    validate_external_inventory_costs(&journal)?;
    if !statement_save::valid_basis(&basis, world) {
        return Err(invalid("invalid facility basis vintages"));
    }
    if !statements.valid_for(world.try_get::<GroupTable>().map_or(0, GroupTable::count)) {
        return Err(invalid("invalid group statement history"));
    }
    if r.remaining() != 0 {
        return Err(invalid("trailing bytes"));
    }
    validate(world, &history, &journal)?;
    validate_observations(world, &prices, &losses, &regional, &production)?;
    world.bond_evidence = bonds;
    world.freight_evidence = freight;
    world.merchant_freight = merchant_freight;
    world.venture_freight = venture_freight;
    world.newspapers = newspapers;
    world.fraud = fraud;
    world.facility_basis = basis;
    world.group_statements = statements;
    world.production_evidence = production;
    world.stats_history = history;
    world.journal = journal;
    world.journal_archive = journal_archive;
    world.inventory_notes = inventory_notes;
    world.price_evidence = prices;
    world.loss_evidence = losses;
    world.regional_evidence = regional;
    Ok(())
}

fn read_statement_data(
    r: &mut Reader<'_>,
    version: i32,
) -> Result<(GroupStatements, FacilityBasis), SimError> {
    if version < 3 {
        return Ok(Default::default());
    }
    let statements = GroupStatements {
        rows: Vec::read(r)?,
        ..Default::default()
    };
    Ok((statements, FacilityBasis::read(r)?))
}

fn validate_observations(
    world: &WorldState,
    prices: &super::prices::PriceEvidence,
    losses: &super::losses::LossEvidence,
    regional: &super::regional::RegionalEvidence,
    production: &super::production_accounts::ProductionEvidence,
) -> Result<(), SimError> {
    if !prices.valid_for(world.try_get::<MarketStore>()) {
        return Err(invalid("invalid price observations"));
    }
    if !losses.valid_for(world.try_get::<MarketStore>()) || !losses.carrying.valid_for(world) {
        return Err(invalid("invalid inventory loss observations"));
    }
    if !regional.valid_for(world) {
        return Err(invalid("invalid historic money or employment observations"));
    }
    if !production.valid_for(world) {
        return Err(invalid("invalid production observations"));
    }
    Ok(())
}

fn invalid(reason: &str) -> SimError {
    SimError::Invalid(format!("{STATISTICS_SECTION_KEY}: {reason}"))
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
    let mut sim = super::journal_tests::fixture();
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
    let mut sim = super::journal_tests::fixture();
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
wire_struct!(RateSpan { cash: usize, goods: usize, accruals: usize, rates: Vec<Fx> });
wire_struct!(OwnerChange {
    facility: i32,
    previous: i32,
    cash: usize,
    accruals: usize
});
wire_struct!(Journal {
    records: Vec<Record>,
    goods: Vec<GoodsRecord>,
    accruals: Vec<Accrual>,
    foreign: Vec<ForeignFlow>,
    rate_spans: Vec<RateSpan>,
    ownership: Vec<OwnerChange>,
    goods_currencies: BTreeMap<usize, i32>,
} defaulting player_consignments, external_inventory_costs, player_sale_costs, quoted_purchases, withheld_resale_fees);

fn validate_quoted_purchases(journal: &Journal) -> Result<(), SimError> {
    let quotes = &journal.quoted_purchases;
    if quotes
        .last()
        .is_some_and(|&index| index >= journal.foreign.len())
        || !quotes.windows(2).all(|pair| pair[0] < pair[1])
    {
        return Err(invalid("invalid foreign purchase quote link"));
    }
    if journal.withheld_resale_fees.iter().any(|(&flow, &fee)| {
        fee < 0
            || quotes.binary_search(&flow).is_ok()
            || !journal.foreign.get(flow).is_some_and(|flow| {
                flow.paid.len() == 1
                    && flow.received.len() == 1
                    && journal
                        .records
                        .get(flow.paid[0])
                        .is_some_and(|leg| leg.kind == TransferKind::Purchase)
                    && journal.records.get(flow.received[0]).is_some_and(|leg| {
                        leg.kind == TransferKind::Purchase
                            && leg.amount > 0
                            && leg.amount.checked_add(fee).is_some()
                    })
            })
    }) {
        return Err(invalid("invalid foreign resale fee link"));
    }
    Ok(())
}

use super::inventory::{ExternalInventoryCost, InventoryNote, MarketInventory};
use crate::economy::markets::InventoryBasis;
wire_struct!(MarketInventory {
    known_units: i64,
    unknown_units: i64,
    legal_cost: i128,
    group_cost: i128
});
wire_struct!(InventoryNote {
    continent: i32,
    inventory: MarketInventory,
    evidenced_sale_units: i64,
    evidenced_cost_of_sales: i128,
});
wire_struct!(IntragroupReconciliation {
    unmatched: usize,
    missing_basis: usize
});

fn validate_inventory_notes(
    world: &WorldState,
    notes: &super::inventory::InventoryNotes,
) -> Result<(), SimError> {
    let now = world
        .try_get::<crate::SimClock>()
        .map_or(0, |clock| clock.turn);
    let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
    let currencies = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let quarter = crate::clock::WEEKS_PER_QUARTER;
    if notes.len() > 5
        || notes.iter().any(|(&turn, rows)| {
            !(0..=now).contains(&turn)
                || turn % quarter != quarter - 1
                || rows.iter().any(|(&group, values)| {
                    !in_range(group, groups)
                        || !values.windows(2).all(|w| w[0].continent < w[1].continent)
                        || values.iter().any(|row| {
                            !in_range(row.continent, currencies)
                                || row.inventory.known_units < 0
                                || row.inventory.unknown_units < 0
                                || row.inventory.legal_cost < 0
                                || row.inventory.group_cost < 0
                                || row.evidenced_sale_units < 0
                                || row.evidenced_cost_of_sales < 0
                        })
                })
        })
    {
        return Err(invalid("invalid inventory filing note"));
    }
    Ok(())
}
wire_struct!(InventoryBasis { book: i64, group: Option<(i32, i64)> });
wire_struct!(ExternalInventoryCost { goods_index: usize, group: i32, continent: i32, basis: Option<InventoryBasis> });
wire_struct!(super::PlayerSaleCost { units: i64, valuation: Option<(i32, i64)> });

fn validate_player_sale_costs(journal: &Journal, currencies: usize) -> Result<(), SimError> {
    for (&index, lines) in &journal.player_sale_costs {
        let Some(sale) = journal.goods.get(index) else {
            return Err(invalid("invalid player sale cost link"));
        };
        let units = lines.iter().try_fold(0i64, |sum, row| {
            if row.units <= 0
                || row
                    .valuation
                    .is_some_and(|(id, cost)| !in_range(id, currencies) || cost < 0)
            {
                return None;
            }
            sum.checked_add(row.units)
        });
        if !matches!(sale.seller, Account::Player(id) if in_range(id, currencies))
            || sale.value <= 0
            || sale.qty <= 0
            || units != Some(sale.qty)
        {
            return Err(invalid("invalid player sale cost link"));
        }
    }
    Ok(())
}

fn validate_external_inventory_costs(journal: &Journal) -> Result<(), SimError> {
    if !journal
        .external_inventory_costs
        .windows(2)
        .all(|w| w[0].goods_index < w[1].goods_index)
        || journal.external_inventory_costs.iter().any(|cost| {
            cost.goods_index >= journal.goods.len()
                || cost.group < 0
                || cost.continent < 0
                || !cost.basis.is_some_and(|b| {
                    b.book >= 0
                        && b.group
                            .is_none_or(|(g, value)| g == cost.group && value >= 0)
                })
        })
    {
        return Err(invalid("invalid external inventory cost link"));
    }
    Ok(())
}

mod freight;
#[path = "price_save.rs"]
mod price_save;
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
});
wire_enum!(Scope { 0 => World, 1 => Continent(id), 2 => Nation(id), 3 => Region(id) });
wire_enum!(Sector { 0 => S2, 1 => S11, 2 => S12, 3 => S13, 4 => S14, 5 => S15 });
wire_enum!(TransferKind {
    0 => Purchase, 1 => Wage, 2 => Rent, 3 => Tax, 4 => Subsidy, 5 => Interest,
    6 => Dividend, 7 => ShareIssue, 8 => BondIssue, 9 => BondRedeem, 10 => Loan, 11 => Repay,
    12 => Deposit, 13 => Withdraw, 14 => Premium, 15 => Claim, 16 => Fee, 17 => Seizure,
    18 => Transfer, 19 => Seeding, 20 => Mint, 21 => WriteOff, 22 => Construction, 23 => StorageFee, 24 => MarketCommission, 25 => FxFee,
});

fn in_range(id: i32, count: usize) -> bool {
    usize::try_from(id).is_ok_and(|index| index < count)
}

fn validate(world: &WorldState, history: &StatsHistory, journal: &Journal) -> Result<(), SimError> {
    let nodes = world
        .try_get::<HouseholdCash>()
        .map_or(0, |state| state.cash.len());
    let currencies = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let markets = world.try_get::<MarketStore>();
    let goods = markets.map_or(0, |state| state.good_category.len());
    let merchants = world.try_get::<AgentTable>().map_or(0, AgentTable::count);
    let facilities = world
        .try_get::<FacilityTable>()
        .map_or(0, FacilityTable::count);
    let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
    let ventures = world
        .try_get::<VentureTable>()
        .map_or(0, VentureTable::count);
    let purses = world.try_get::<PurseState>().map_or(0, PurseState::count);
    let banks = world
        .try_get::<BankState>()
        .map_or(0, |state| state.reserve.len());
    let valid_account = |account| match account {
        Account::Households(id) | Account::Noble(id) => in_range(id, nodes),
        Account::Merchant(id) => in_range(id, merchants),
        Account::Facility(id) => in_range(id, facilities),
        Account::Group(id) => in_range(id, groups),
        Account::Venture(id) => in_range(id, ventures),
        Account::Player(id) | Account::InternationalReserve(id) => in_range(id, currencies),
        Account::Float(id) => in_range(id, purses),
        Account::BankReserve(id) => in_range(id, banks),
        Account::RequestEscrow(id) if id < 0 => in_range(!id, nodes),
        Account::RequestEscrow(id) => {
            let poster = poster_for_request_id(id);
            let valid_poster = match poster {
                Poster::Town(node) => in_range(node, nodes),
                Poster::Facility(facility) => in_range(facility, facilities),
            };
            valid_poster && in_range(id - request_id(poster, 0), goods)
        }
        Account::Genesis => true,
    };
    for record in &journal.records {
        if !valid_account(record.payer) || !valid_account(record.payee) || record.amount <= 0 {
            return Err(invalid("invalid cash record"));
        }
    }
    for record in &journal.goods {
        if !valid_account(record.seller)
            || !valid_account(record.buyer)
            || !in_range(record.good, goods)
            || record.qty <= 0
        {
            return Err(invalid("invalid goods record"));
        }
    }
    for record in &journal.accruals {
        if !valid_account(record.payer) || !valid_account(record.payee) || record.amount <= 0 {
            return Err(invalid("invalid accrual record"));
        }
    }

    validate_metadata(journal, currencies, facilities, groups)?;
    validate_player_sale_costs(journal, currencies)?;
    validate_history(history, nodes, currencies, groups)
}

pub(super) fn validate_metadata(
    journal: &Journal,
    currencies: usize,
    facilities: usize,
    groups: usize,
) -> Result<(), SimError> {
    validate_foreign_rates(journal, currencies)?;
    let valid_currency = |id| in_range(id, currencies);
    let (mut cash, mut accrual) = (0, 0);
    for change in &journal.ownership {
        if !in_range(change.facility, facilities)
            || (change.previous != -1 && !in_range(change.previous, groups))
            || !(cash..=journal.records.len()).contains(&change.cash)
            || !(accrual..=journal.accruals.len()).contains(&change.accruals)
        {
            return Err(invalid("invalid facility ownership change"));
        }
        (cash, accrual) = (change.cash, change.accruals);
    }
    if journal
        .goods_currencies
        .iter()
        .any(|(&index, &currency)| index >= journal.goods.len() || !valid_currency(currency))
    {
        return Err(invalid("invalid goods currency override"));
    }
    Ok(())
}

fn validate_foreign_rates(journal: &Journal, currencies: usize) -> Result<(), SimError> {
    let valid_currency = |id| in_range(id, currencies);
    for flow in &journal.foreign {
        let paid = Account::InternationalReserve(flow.origin);
        let received = Account::InternationalReserve(flow.destination);
        if !valid_currency(flow.origin)
            || !valid_currency(flow.destination)
            || flow.origin == flow.destination
            || (flow.paid.is_empty() && flow.received.is_empty())
            || !flow.paid.windows(2).all(|ids| ids[0] < ids[1])
            || !flow.received.windows(2).all(|ids| ids[0] < ids[1])
            || !flow.paid.iter().all(|&index| {
                journal
                    .records
                    .get(index)
                    .is_some_and(|record| record.payee == paid)
            })
            || !flow.received.iter().all(|&index| {
                journal
                    .records
                    .get(index)
                    .is_some_and(|record| record.payer == received)
            })
        {
            return Err(invalid("invalid foreign cash leg"));
        }
    }

    let (mut cash, mut good, mut accrual) = (0, 0, 0);
    for span in &journal.rate_spans {
        if !(cash..=journal.records.len()).contains(&span.cash)
            || !(good..=journal.goods.len()).contains(&span.goods)
            || !(accrual..=journal.accruals.len()).contains(&span.accruals)
            || (span.cash, span.goods, span.accruals) == (cash, good, accrual)
            || span.rates.len() != currencies
            || span.rates.iter().any(|rate| rate.raw() <= 0)
        {
            return Err(invalid("invalid exchange rate span"));
        }
        (cash, good, accrual) = (span.cash, span.goods, span.accruals);
    }
    Ok(())
}

fn validate_history(
    history: &StatsHistory,
    nodes: usize,
    currencies: usize,
    groups: usize,
) -> Result<(), SimError> {
    for row in history.quarters.iter().chain(&history.yearly) {
        let valid_scope = |scope| match scope {
            Scope::World => true,
            Scope::Continent(id) => in_range(id, currencies),
            Scope::Nation(id) | Scope::Region(id) => in_range(id, nodes),
        };
        if row.by_group.len() > groups || row.by_scope.keys().any(|&scope| !valid_scope(scope)) {
            return Err(invalid("invalid history scope or group"));
        }
        if row
            .by_group
            .iter()
            .any(|group| group.by_node.keys().any(|&node| !in_range(node, nodes)))
        {
            return Err(invalid("invalid history node"));
        }
    }
    Ok(())
}
