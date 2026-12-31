//! The boundary lines by region and week, read from the tail of the journal.
use super::lines::{boundary_line, BoundaryLine};
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::CurrencyState;
use crate::stats::aggregate::{reference_value, region_place, value_in, Scope, MAX_SUM_Q16};
use crate::stats::journal::Lane;
use crate::stats::series::period::{PeriodRows, PeriodSeries};
use crate::stats::{Account, Record, TransferKind};
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundaryTotals {
    /// The region's coins.
    pub local: i128,
    /// Whole reference coins of each posting, as the quarter fold has them, in Q16.
    pub reference_q16: i128,
}

impl BoundaryTotals {
    pub(crate) fn add(&mut self, other: Self) {
        self.local += other.local;
        self.reference_q16 += other.reference_q16;
    }
}

type BoundaryKey = (i32, u8);

/// By region and `BoundaryLine`.
pub type BoundaryFlows = PeriodSeries<BoundaryKey, BoundaryTotals>;

pub(crate) fn valid_flows(flows: &BoundaryFlows, nodes: usize) -> bool {
    let rows_valid = |period: &PeriodRows<BoundaryKey, BoundaryTotals>| {
        let (mut local, mut reference) = (0_u128, 0_u128);
        let most = MAX_SUM_Q16.unsigned_abs() / WEEKS_PER_YEAR as u128 * u128::from(period.weeks);
        (period.weeks > 0 || period.rows.is_empty())
            && period.rows.iter().all(|(&(place, line), row)| {
                local = local.saturating_add(row.local.unsigned_abs());
                reference = reference.saturating_add(row.reference_q16.unsigned_abs());
                // A refund may be more than the tax of its period.
                let signed = line == BoundaryLine::CompanyTax as u8;
                usize::try_from(place).is_ok_and(|place| place < nodes)
                    && line < BoundaryLine::COUNT
                    && (signed || (row.local >= 0 && row.reference_q16 >= 0))
                    && local <= most >> 16
                    && reference <= most
            })
    };
    let closed = flows.quarters.iter().chain(&flows.yearly);
    flows.valid() && closed.chain([&flows.current]).all(rows_valid)
}

/// What paid for a public wage. The posting site knows; the record does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PublicWageSource {
    Excess = 0,
    Towns = 1,
    Bonds = 2,
    Roads = 3,
}

impl PublicWageSource {
    const ALL: [Self; 4] = [Self::Excess, Self::Towns, Self::Bonds, Self::Roads];

    fn line(self) -> BoundaryLine {
        match self {
            Self::Excess => BoundaryLine::WagesFromExcess,
            Self::Towns => BoundaryLine::WagesToTowns,
            Self::Bonds => BoundaryLine::WagesFromBonds,
            Self::Roads => BoundaryLine::WagesForRoads,
        }
    }
}

/// The running week's public wages by source; saved, as the player may buy a bond and save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublicWageMarks {
    /// Source, first and end index in the journal's records, in order.
    pub ranges: Vec<(u8, u32, u32)>,
}

impl PublicWageMarks {
    /// Runs `post` and marks the records it wrote.
    pub(crate) fn pay(
        world: &mut WorldState,
        source: PublicWageSource,
        post: impl FnOnce(&mut WorldState) -> i64,
    ) -> i64 {
        let first = world.journal.records().len() as u32;
        let paid = post(world);
        let end = world.journal.records().len() as u32;
        if end > first {
            let ranges = &mut world.stats_series.public_wages.ranges;
            ranges.push((source as u8, first, end));
        }
        paid
    }

    pub fn source_of(&self, index: usize) -> Option<PublicWageSource> {
        let at = |&(_, _, end): &(u8, u32, u32)| end as usize <= index;
        let &(source, first, _) = self.ranges.get(self.ranges.partition_point(at))?;
        (first as usize <= index).then(|| PublicWageSource::ALL[usize::from(source)])
    }

    pub(crate) fn valid_for(&self, records: &[Record]) -> bool {
        let public = |r: &Record| boundary_line(r) == Some(BoundaryLine::PublicWages);
        let mut last = 0;
        self.ranges.iter().all(|&(source, first, end)| {
            let ordered = last <= first && first < end;
            last = end;
            ordered
                && usize::from(source) < PublicWageSource::ALL.len()
                && records
                    .get(first as usize..end as usize)
                    .is_some_and(|marked| marked.iter().all(public))
        })
    }
}

/// The records of the week, the last first.
fn week_records(world: &WorldState, week: i32) -> impl Iterator<Item = (usize, &Record)> {
    let records = world.journal.records().iter().enumerate().rev();
    records.take_while(move |(_, record)| record.turn == week)
}

/// The paid and the received legs of the week's foreign flows, whose first record is `first`.
fn week_legs(world: &WorldState, first: usize) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let (mut paid, mut received) = (BTreeSet::new(), BTreeSet::new());
    let flows = world.journal.foreign_flows().iter().rev();
    let in_week = flows.take_while(|flow| {
        let last = flow.paid.iter().chain(&flow.received).max();
        last.is_none_or(|&index| index >= first)
    });
    for flow in in_week {
        paid.extend(&flow.paid);
        received.extend(&flow.received);
    }
    (paid, received)
}

/// Whether the line belongs to the place of the payee; the others belong to the payer's.
fn at_payee(line: BoundaryLine, kind: TransferKind) -> bool {
    use BoundaryLine as L;
    kind == TransferKind::CompanyTaxRefund
        || matches!(
            line,
            L::PublicWages | L::ServiceWages | L::Construction | L::Subsidy
        )
}

/// The nodes and the rates of the journal's records.
struct Places<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
}

impl Places<'_> {
    fn node(&self, account: Account, index: usize) -> i32 {
        let recorded = self.world.journal.recorded_node(account, Lane::Cash, index);
        recorded.unwrap_or_else(|| account.node(self.world))
    }

    /// The place a record is booked at, and its amount there. Every boundary account has a node.
    fn booking(
        &self,
        index: usize,
        record: &Record,
        payee_side: bool,
    ) -> Option<(i32, BoundaryTotals)> {
        let (payer, payee) = (
            self.node(record.payer, index),
            self.node(record.payee, index),
        );
        let other = if payer >= 0 { payer } else { payee };
        let wanted = if payee_side { payee } else { payer };
        let node = if wanted >= 0 { wanted } else { other };
        if node < 0 {
            debug_assert!(false, "a boundary record without a place");
            return None;
        }
        let continent = |node: i32| self.nodes.continent[node as usize];
        let closing = &self.world.get::<CurrencyState>().exchange_rate;
        let rates = self.world.journal.rates(Lane::Cash, index, closing);
        let currency = continent(other);
        let refund = record.kind == TransferKind::CompanyTaxRefund;
        let sign = if refund { -1 } else { 1 };
        let local = value_in(rates, currency, continent(node), record.amount);
        let reference = reference_value(rates, Some(currency), record.amount);
        let totals = BoundaryTotals {
            local: sign * i128::from(local),
            reference_q16: sign * (i128::from(reference) << 16),
        };
        Some((region_place(self.nodes, node), totals))
    }
}

/// Adds the week's records to the running quarter. A linked foreign payment counts once, by the
/// payer's leg at the payer's place.
pub(crate) fn record_week(
    flows: &mut BoundaryFlows,
    world: &WorldState,
    nodes: &NodeTable,
    week: i32,
) {
    let first = world.journal.records().len() - week_records(world, week).count();
    let (paid, received) = week_legs(world, first);
    let places = Places { world, nodes };
    let marks = &world.stats_series.public_wages;
    for (index, record) in week_records(world, week) {
        let Some(line) = boundary_line(record) else {
            continue;
        };
        let linked = paid.contains(&index) || received.contains(&index);
        debug_assert!(
            record.kind != TransferKind::Dividend || !linked,
            "a dividend through the exchange has no line of its own"
        );
        if received.contains(&index) {
            continue;
        }
        let payee_side = !linked && at_payee(line, record.kind);
        let Some((place, totals)) = places.booking(index, record, payee_side) else {
            continue;
        };
        let source = marks.source_of(index).map(PublicWageSource::line);
        debug_assert!(source.is_none() || line == BoundaryLine::PublicWages);
        for line in [Some(line), source].into_iter().flatten() {
            let row = flows.current.rows.entry((place, line as u8)).or_default();
            row.add(totals);
        }
    }
}

/// Q16 of the scope's coins; the world in reference coins.
pub fn line_total(
    rows: &PeriodRows<BoundaryKey, BoundaryTotals>,
    nodes: &NodeTable,
    scope: Scope,
    line: BoundaryLine,
) -> i128 {
    rows.rows
        .iter()
        .filter(|(&(place, code), _)| code == line as u8 && scope.holds(nodes, place))
        .map(|(_, row)| {
            if scope == Scope::World {
                row.reference_q16
            } else {
                row.local << 16
            }
        })
        .sum()
}
