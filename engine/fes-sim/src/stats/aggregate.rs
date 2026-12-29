use super::{Sector, TransferKind};
use std::collections::{BTreeMap, VecDeque};

mod collect;
mod merchant_ownership;
mod reconciliation;
mod sellers;
pub use sellers::{hhi, SellerUnits, Sold};
mod relocation;
#[cfg(test)]
pub(crate) use merchant_ownership::fold_archived_quarter;
pub use reconciliation::IntragroupReconciliation;

pub const YEAR_HISTORY: usize = 10;
pub(crate) const QUARTER_HISTORY: usize = 4;

pub(super) fn add_totals<K: Copy + Ord, V: Copy + Default>(
    annual: &mut BTreeMap<K, V>,
    quarter: &BTreeMap<K, V>,
    add: fn(&mut V, V),
) {
    for (&key, &row) in quarter {
        add(annual.entry(key).or_default(), row);
    }
}

pub(super) fn push_year<T>(yearly: &mut VecDeque<T>, annual: T) {
    yearly.push_back(annual);
    if yearly.len() > YEAR_HISTORY {
        yearly.pop_front();
    }
}

/// No stored Q16 sum of the engine comes near it, and a few of them add up within `i128`. A sum
/// of whole coins has it over again, as it is shifted to Q16 for display.
pub(super) const MAX_SUM_Q16: i128 = i128::MAX >> 16;

/// Holds a figure made of a few such sums.
pub(super) const MAX_FIGURE_Q16: i128 = MAX_SUM_Q16 << 4;

pub(super) fn valid_history<T>(
    quarters: &VecDeque<T>,
    yearly: &VecDeque<T>,
    valid: impl Fn(&T, bool) -> bool,
    key: impl Fn(&T) -> (i32, u8),
) -> bool {
    quarters.len() <= QUARTER_HISTORY
        && quarters.iter().all(|p| valid(p, false))
        && quarters.iter().map(&key).is_sorted_by(|a, b| a < b)
        && yearly.len() <= YEAR_HISTORY
        && yearly.iter().all(|p| valid(p, true))
        && yearly.iter().map(key).is_sorted_by(|a, b| a < b)
}

/// Continents use currency indices. Nations and regions use world node indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    World,
    Continent(i32),
    Nation(i32),
    Region(i32),
}

/// Where a row of the region tables stands: the node's region, or the node itself without one.
pub(super) fn region_place(nodes: &NodeTable, node: i32) -> i32 {
    let region = nodes.ancestor_at(node, WorldLevel::Region);
    if region >= 0 {
        region
    } else {
        node
    }
}

impl Scope {
    /// The currency area it lies in; none for the world.
    pub(super) fn continent(self, nodes: &NodeTable) -> Option<i32> {
        match self {
            Self::World => None,
            Self::Continent(id) => Some(id),
            Self::Nation(node) | Self::Region(node) => Some(nodes.continent[node as usize]),
        }
    }

    /// Whether a row at `place` (see `region_place`) is inside.
    pub(super) fn holds(self, nodes: &NodeTable, place: i32) -> bool {
        match self {
            Self::World => true,
            Self::Continent(c) => nodes.continent[place as usize] == c,
            Self::Nation(n) => n >= 0 && nodes.ancestor_at(place, WorldLevel::Nation) == n,
            Self::Region(r) => r >= 0 && r == place,
        }
    }

    pub(super) fn exists(self, nodes: usize, continents: usize) -> bool {
        let (id, count) = match self {
            Self::World => return true,
            Self::Continent(id) => (id, continents),
            Self::Nation(id) | Self::Region(id) => (id, nodes),
        };
        usize::try_from(id).is_ok_and(|id| id < count)
    }
}

type CashLane = (Sector, Sector, TransferKind);
type GoodsLane = (i32, Sector, Sector);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flows {
    pub cash: BTreeMap<CashLane, i64>,
    pub accruals: BTreeMap<CashLane, i64>,
    pub goods: BTreeMap<GoodsLane, i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NodeFlows {
    #[cfg_attr(feature = "serde", serde(serialize_with = "posting_pairs"))]
    pub cash_received: BTreeMap<TransferKind, i64>,
    #[cfg_attr(feature = "serde", serde(serialize_with = "posting_pairs"))]
    pub cash_paid: BTreeMap<TransferKind, i64>,
    #[cfg_attr(feature = "serde", serde(serialize_with = "posting_pairs"))]
    pub accrued_income: BTreeMap<TransferKind, i64>,
    #[cfg_attr(feature = "serde", serde(serialize_with = "posting_pairs"))]
    pub accrued_expense: BTreeMap<TransferKind, i64>,
}

#[cfg(feature = "serde")]
fn posting_pairs<S: serde::Serializer>(
    values: &BTreeMap<TransferKind, i64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(values.iter())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupFlows {
    pub by_node: BTreeMap<i32, NodeFlows>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuarterStats {
    pub year: i32,
    /// 1–4 for quarters and 0 for a completed annual total.
    pub quarter: u8,
    pub by_scope: BTreeMap<Scope, Flows>,
    /// Indexed by the stable group row.
    pub by_group: Vec<GroupFlows>,
    pub seller_units: SellerUnits,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsHistory {
    pub quarters: VecDeque<QuarterStats>,
    pub yearly: VecDeque<QuarterStats>,
}

fn merge<K: Copy + Ord>(into: &mut BTreeMap<K, i64>, from: &BTreeMap<K, i64>) {
    for (&key, &amount) in from {
        *into.entry(key).or_default() += amount;
    }
}

impl QuarterStats {
    pub(super) fn add_flows(&mut self, other: &Self) {
        for (&scope, from) in &other.by_scope {
            let into = self.by_scope.entry(scope).or_default();
            merge(&mut into.cash, &from.cash);
            merge(&mut into.accruals, &from.accruals);
            merge(&mut into.goods, &from.goods);
        }
        sellers::merge(&mut self.seller_units, &other.seller_units);
        if self.by_group.len() < other.by_group.len() {
            self.by_group
                .resize_with(other.by_group.len(), GroupFlows::default);
        }
        for (into, from) in self.by_group.iter_mut().zip(&other.by_group) {
            for (&node, from) in &from.by_node {
                let into = into.by_node.entry(node).or_default();
                merge(&mut into.cash_received, &from.cash_received);
                merge(&mut into.cash_paid, &from.cash_paid);
                merge(&mut into.accrued_income, &from.accrued_income);
                merge(&mut into.accrued_expense, &from.accrued_expense);
            }
        }
    }
}

impl StatsHistory {
    pub(super) fn push(&mut self, stats: QuarterStats) {
        let (year, quarter) = (stats.year, stats.quarter);
        self.quarters.push_back(stats);
        if self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_front();
        }
        if quarter == 4 {
            let mut annual = QuarterStats {
                year,
                ..Default::default()
            };
            for quarter in self.quarters.iter().filter(|stats| stats.year == year) {
                annual.add_flows(quarter);
            }
            self.yearly.push_back(annual);
            if self.yearly.len() > YEAR_HISTORY {
                self.yearly.pop_front();
            }
        }
    }
}

use super::journal::{Lane, OwnerChange};
use super::{Account, GoodsRecord, Journal};
use crate::agents::requests::{poster_for_request_id, Poster};
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::economy::{CurrencyState, MarketStore};
use crate::world::{NodeTable, WorldState};
use crate::SimContext;
use fes_core::{Fx, WorldLevel};

#[derive(Clone, Copy)]
struct Location {
    node: i32,
    continent: Option<i32>,
    nation: i32,
    region: i32,
}

impl Location {
    fn new(nodes: &NodeTable, node: i32) -> Self {
        Self {
            node,
            continent: (node >= 0).then(|| nodes.continent[node as usize]),
            nation: nodes.ancestor_at(node, WorldLevel::Nation),
            region: nodes.ancestor_at(node, WorldLevel::Region),
        }
    }

    fn scopes(self) -> impl Iterator<Item = Scope> {
        [
            self.continent.map(Scope::Continent),
            (self.nation >= 0).then_some(Scope::Nation(self.nation)),
            (self.region >= 0).then_some(Scope::Region(self.region)),
        ]
        .into_iter()
        .flatten()
    }

    fn inside(self, scope: Scope) -> bool {
        match scope {
            Scope::World => true,
            Scope::Continent(id) => self.continent == Some(id),
            Scope::Nation(id) => self.nation == id,
            Scope::Region(id) => self.region == id,
        }
    }
}

#[derive(Clone, Copy)]
struct Party {
    account: Account,
    sector: Sector,
    place: Location,
}

fn local_scopes(payer: Party, payee: Party) -> impl Iterator<Item = Scope> {
    payer.place.scopes().chain(
        payee
            .place
            .scopes()
            .filter(move |&scope| !payer.place.inside(scope)),
    )
}

fn local_sectors(scope: Scope, payer: Party, payee: Party) -> (Sector, Sector) {
    if payer.place.continent.is_none()
        || payee.place.continent.is_none()
        || payer.place.continent == payee.place.continent
    {
        return (payer.sector, payee.sector);
    }
    if payer.place.inside(scope) {
        (payer.sector, Sector::S2)
    } else {
        (Sector::S2, payee.sector)
    }
}

impl Lane {
    /// The first posting after a facility changed hands.
    fn cut(self, change: &OwnerChange) -> usize {
        match self {
            Self::Cash => change.cash,
            Self::Goods => change.goods,
            Self::Accrual => change.accruals,
        }
    }
}

#[derive(Clone, Copy)]
enum ForeignLeg {
    Paid,
    Received,
}

#[derive(Clone, Copy)]
struct ForeignPosting {
    leg: ForeignLeg,
    linked_once: bool,
    eliminated: i64,
    withheld: i64,
    rounded_zero_debit: bool,
}

struct Posting {
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
    index: usize,
    accrued: bool,
    currency: Option<i32>,
    foreign: Option<ForeignPosting>,
}

struct Fold<'a> {
    world: &'a WorldState,
    places: Vec<Location>,
    journal: &'a Journal,
    closing_turn: Option<i32>,
    opening_statement: bool,
    owners: BTreeMap<i32, Vec<&'a OwnerChange>>,
    merchant_owners: merchant_ownership::MerchantOwners<'a>,
    closing_rates: &'a [Fx],
    facility_groups: &'a [i32],
    merchant_groups: &'a [i32],
    /// Threads `collect` may use; one unless the caller hands its own fork-join over.
    fork: crate::parallel::ForkJoin,
}

/// Coins between a company and its members: a group's own accounts leave them out.
pub(crate) fn is_internal(kind: TransferKind) -> bool {
    matches!(
        kind,
        TransferKind::InternalFunding
            | TransferKind::ProfitShare
            | TransferKind::PartnerDistribution
    )
}

impl<'a> Fold<'a> {
    fn new(world: &'a WorldState, nodes: &'a NodeTable, journal: &'a Journal) -> Self {
        let mut owners: BTreeMap<i32, Vec<_>> = BTreeMap::new();
        for change in &journal.ownership {
            owners.entry(change.facility).or_default().push(change);
        }
        Self {
            world,
            places: (0..nodes.count())
                .map(|i| Location::new(nodes, i as i32))
                .collect(),
            journal,
            closing_turn: None,
            opening_statement: false,
            owners,
            merchant_owners: merchant_ownership::MerchantOwners::new(journal),
            closing_rates: &world.get::<CurrencyState>().exchange_rate,
            facility_groups: world
                .try_get::<FacilityTable>()
                .map_or(&[], |table| table.group.as_slice()),
            merchant_groups: world
                .try_get::<AgentTable>()
                .map_or(&[], |table| table.group.as_slice()),
            fork: crate::parallel::ForkJoin::new(1),
        }
    }

    fn quarter(&self, foreign: &[Option<ForeignPosting>]) -> QuarterStats {
        let clock = self.world.get::<SimClock>();
        let mut stats = QuarterStats {
            year: clock.year() + 1,
            quarter: (clock.week() / WEEKS_PER_QUARTER + 1) as u8,
            by_group: vec![GroupFlows::default(); self.world.get::<GroupTable>().count()],
            ..Default::default()
        };
        self.collect(&mut stats, foreign);
        stats
    }

    fn party(&self, account: Account, lane: Lane, index: usize) -> Party {
        let node = self.node_at(account, lane, index);
        let represented = match account {
            Account::ContractEscrow(id) => {
                self.world
                    .get::<crate::agents::ContractTable>()
                    .intermediation
                    .escrows[&id]
                    .principal
            }
            Account::RelocationCash(id) => Account::Group(
                self.relocation_group(id)
                    .expect("existing relocation account"),
            ),
            _ => account,
        };
        Party {
            account,
            sector: represented.sector(self.world.get::<GroupTable>()),
            place: if node >= 0 {
                self.places[node as usize]
            } else {
                Location {
                    node,
                    continent: None,
                    nation: -1,
                    region: -1,
                }
            },
        }
    }

    fn rates(&self, lane: Lane, index: usize) -> &[Fx] {
        self.journal.rates(lane, index, self.closing_rates)
    }

    fn group_row(&self, account: Account, lane: Lane, index: usize) -> Option<usize> {
        let account = match account {
            Account::ContractEscrow(id) => {
                self.world
                    .get::<crate::agents::ContractTable>()
                    .intermediation
                    .escrows
                    .get(&id)?
                    .principal
            }
            Account::RequestEscrow(id) if id >= 0 => match poster_for_request_id(id) {
                Poster::Facility(id) => Account::Facility(id),
                Poster::Town(_) => return None,
            },
            _ => account,
        };
        let group = match account {
            // A guarantee reserve is the bank's own capital, set aside.
            Account::Group(group) | Account::BankGuarantee(group) => group,
            Account::RelocationCash(id) => self.relocation_group(id)?,
            Account::Facility(id) => {
                let current = *self.facility_groups.get(id as usize)?;
                self.owners.get(&id).map_or(current, |changes| {
                    changes
                        .get(changes.partition_point(|change| lane.cut(change) <= index))
                        .map_or(current, |change| change.previous)
                })
            }
            Account::Merchant(id) => self.merchant_group(id, lane, index)?,
            _ => return None,
        };
        usize::try_from(group).ok()
    }

    fn add_cash(&self, stats: &mut QuarterStats, mut entry: Posting) {
        // The opening hold moves cash between two slots owned by the same enterprise.
        if !entry.accrued
            && entry.payer == entry.payee
            && matches!(entry.kind, TransferKind::Deposit | TransferKind::Withdraw)
        {
            return;
        }
        let lane = if entry.accrued {
            Lane::Accrual
        } else {
            Lane::Cash
        };
        let (payer, payee) = (
            self.party(entry.payer, lane, entry.index),
            self.party(entry.payee, lane, entry.index),
        );
        let mut write = |scope, lane, amount| {
            let flows = stats.by_scope.entry(scope).or_default();
            let target = if entry.accrued {
                &mut flows.accruals
            } else {
                &mut flows.cash
            };
            *target.entry(lane).or_default() += amount;
        };
        match entry.foreign.map(|posting| posting.leg) {
            Some(ForeignLeg::Paid) => {
                for scope in payer.place.scopes() {
                    write(scope, (payer.sector, Sector::S2, entry.kind), entry.amount);
                }
            }
            Some(ForeignLeg::Received) => {
                for scope in payee.place.scopes() {
                    write(scope, (Sector::S2, payee.sector, entry.kind), entry.amount);
                }
            }
            None => self.write_local_posting(payer, payee, &entry, write),
        }
        let from = self.group_row(payer.account, lane, entry.index);
        let to = match (self.opening_statement, &entry, payee.account) {
            (
                true,
                Posting {
                    payer: Account::Genesis,
                    kind: TransferKind::Seeding,
                    accrued: false,
                    ..
                },
                Account::Merchant(row),
            ) => self
                .merchant_groups
                .get(row as usize)
                .and_then(|&group| usize::try_from(group).ok()),
            _ => self.group_row(payee.account, lane, entry.index),
        };
        self.adjust_foreign_group_cash(stats, &mut entry, payee, to);
        if entry.amount == 0 {
            return;
        }
        if from != to && !is_internal(entry.kind) {
            if let Some(group) = from {
                self.add_group(stats, group, payer, &entry, false);
            }
            if let Some(group) = to {
                self.add_group(stats, group, payee, &entry, true);
            }
        }
    }

    fn adjust_foreign_group_cash(
        &self,
        stats: &mut QuarterStats,
        entry: &mut Posting,
        payee: Party,
        group: Option<usize>,
    ) {
        let Some(posting) = entry.foreign else { return };
        // Show the withheld fee in the group view after booking net regional cash.
        if let Some(group) = group.filter(|_| posting.withheld > 0) {
            self.add_group(
                stats,
                group,
                payee,
                &Posting {
                    amount: posting.withheld,
                    kind: TransferKind::FxFee,
                    ..*entry
                },
                false,
            );
        }
        entry.amount = entry.amount + posting.withheld - posting.eliminated;
    }

    fn write_local_posting(
        &self,
        payer: Party,
        payee: Party,
        entry: &Posting,
        mut write: impl FnMut(Scope, (Sector, Sector, TransferKind), i64),
    ) {
        let lane = if entry.accrued {
            Lane::Accrual
        } else {
            Lane::Cash
        };
        let rates = self.rates(lane, entry.index);
        for scope in local_scopes(payer, payee) {
            let (from, to) = local_sectors(scope, payer, payee);
            let local = if payer.place.inside(scope) {
                payer
            } else {
                payee
            };
            let amount = match (entry.currency, local.place.continent) {
                (Some(from), Some(to)) => value_in(rates, from, to, entry.amount),
                _ => entry.amount,
            };
            write(scope, (from, to, entry.kind), amount);
        }
        let currency = entry
            .currency
            .or(payer.place.continent)
            .or(payee.place.continent);
        let value = reference_value(rates, currency, entry.amount);
        write(
            Scope::World,
            (payer.sector, payee.sector, entry.kind),
            value,
        );
    }

    fn add_goods(&self, stats: &mut QuarterStats, index: usize, entry: &GoodsRecord) {
        let (seller, buyer) = (
            self.party(entry.seller, Lane::Goods, index),
            self.party(entry.buyer, Lane::Goods, index),
        );
        let category = self.world.get::<MarketStore>().good_category[entry.good as usize];
        let currency = self
            .journal
            .goods_currencies
            .get(&index)
            .copied()
            .or(seller.place.continent)
            .or(buyer.place.continent);
        let rates = self.rates(Lane::Goods, index);
        let world_value = reference_value(rates, currency, entry.value);
        for scope in local_scopes(seller, buyer) {
            let (from, to) = local_sectors(scope, seller, buyer);
            let local = if seller.place.inside(scope) {
                seller
            } else {
                buyer
            };
            let value = match (currency, local.place.continent) {
                (Some(from), Some(to)) => value_in(rates, from, to, entry.value),
                _ => entry.value,
            };
            *stats
                .by_scope
                .entry(scope)
                .or_default()
                .goods
                .entry((category, from, to))
                .or_default() += value;
        }
        let world = stats.by_scope.entry(Scope::World).or_default();
        *world
            .goods
            .entry((category, seller.sector, buyer.sector))
            .or_default() += world_value;
    }

    fn foreign_postings(&self) -> Vec<Option<ForeignPosting>> {
        let mut foreign = self.link_foreign_legs();
        for (flow_index, flow) in self.journal.foreign_flows().iter().enumerate() {
            if let Some(&fee) = self.journal.withheld_resale_fees.get(&flow_index) {
                self.reconcile_resale(flow, fee, &mut foreign);
                continue;
            }
            let quoted = self.is_quoted_purchase(flow_index, flow, &foreign);
            self.eliminate_paid_kinds(flow, quoted, &mut foreign);
            if quoted {
                self.eliminate_quoted_kinds(flow, &mut foreign);
            }
        }
        foreign
    }

    fn link_foreign_legs(&self) -> Vec<Option<ForeignPosting>> {
        let mut foreign: Vec<Option<ForeignPosting>> = vec![None; self.journal.records().len()];
        for flow in self.journal.foreign_flows() {
            for (indices, leg) in [
                (&flow.paid, ForeignLeg::Paid),
                (&flow.received, ForeignLeg::Received),
            ] {
                link_leg(&mut foreign, indices, leg);
            }
        }
        foreign
    }

    /// A finished carriage leaves the contract table right after its quarter closes. Its escrow then
    /// names no principal, and a foreign leg on it cannot be told from an outsider's.
    fn check_foreign_escrows(&self) -> Result<(), crate::SimError> {
        let escrows = |id: &i32| {
            let table = self.world.try_get::<crate::agents::ContractTable>();
            table.is_some_and(|table| table.intermediation.escrows.contains_key(id))
        };
        let flows = self.journal.foreign_flows().iter();
        let legs = flows.flat_map(|flow| flow.paid.iter().chain(&flow.received));
        let cleared = legs
            .map(|&index| &self.journal.records()[index])
            .flat_map(|record| [record.payer, record.payee])
            .find(|account| matches!(account, Account::ContractEscrow(id) if !escrows(id)));
        cleared.map_or(Ok(()), |account| {
            Err(crate::SimError::Invalid(format!(
                "the archived quarter names a cleared escrow: {account:?}"
            )))
        })
    }

    fn is_quoted_purchase(
        &self,
        flow_index: usize,
        flow: &super::ForeignFlow,
        foreign: &[Option<ForeignPosting>],
    ) -> bool {
        let records = self.journal.records();
        self.journal
            .quoted_purchases
            .binary_search(&flow_index)
            .is_ok()
            && flow.paid.first().is_some_and(|&first| {
                flow.paid.iter().all(|&index| {
                    foreign[index].is_some_and(|posting| posting.linked_once)
                        && records[index].payer == records[first].payer
                })
            })
    }

    fn eliminate_paid_kinds(
        &self,
        flow: &super::ForeignFlow,
        quoted: bool,
        foreign: &mut [Option<ForeignPosting>],
    ) {
        let records = self.journal.records();
        for (offset, &first) in flow.paid.iter().enumerate() {
            let paid = &records[first];
            if flow.paid[..offset]
                .iter()
                .any(|&index| records[index].kind == paid.kind)
            {
                continue;
            }
            let Some(group) = self.group_row(paid.payer, Lane::Cash, first) else {
                continue;
            };
            self.eliminate_foreign(flow, first, Some(group), paid.kind, quoted, foreign);
        }
    }

    fn eliminate_quoted_kinds(
        &self,
        flow: &super::ForeignFlow,
        foreign: &mut [Option<ForeignPosting>],
    ) {
        let records = self.journal.records();
        let Some(&first) = flow.paid.first() else {
            return;
        };
        let group = self.group_row(records[first].payer, Lane::Cash, first);
        for kind in [TransferKind::Purchase, TransferKind::Fee] {
            if !flow.paid.iter().any(|&index| records[index].kind == kind) {
                self.eliminate_foreign(flow, first, group, kind, true, foreign);
            }
        }
    }

    fn reconcile_resale(
        &self,
        flow: &super::ForeignFlow,
        fee: i64,
        postings: &mut [Option<ForeignPosting>],
    ) {
        let ([paid], [received]) = (flow.paid.as_slice(), flow.received.as_slice()) else {
            return;
        };
        if ![*paid, *received]
            .into_iter()
            .all(|i| postings[i].is_some_and(|p| p.linked_once))
        {
            return;
        }
        let records = self.journal.records();
        let (debit, credit) = (records[*paid], records[*received]);
        let rates = self.rates(Lane::Cash, *paid);
        let Some(gross) = credit.amount.checked_add(fee) else {
            return;
        };
        let quote_rate = rates[flow.origin as usize] / rates[flow.destination as usize];
        if debit.kind != TransferKind::Purchase
            || credit.kind != TransferKind::Purchase
            || debit.turn != credit.turn
            || rates != self.rates(Lane::Cash, *received)
            || fee < 0
            || Fx::mul_int_clamped(debit.amount, quote_rate.raw()) != gross
        {
            return;
        }
        postings[*received].as_mut().unwrap().withheld = fee;
        let payer = self.group_row(debit.payer, Lane::Cash, *paid);
        if payer.is_some() && payer == self.group_row(credit.payee, Lane::Cash, *received) {
            postings[*paid].as_mut().unwrap().eliminated = debit.amount;
            postings[*received].as_mut().unwrap().eliminated = gross;
        }
    }

    fn eliminate_foreign(
        &self,
        flow: &super::ForeignFlow,
        first: usize,
        group: Option<usize>,
        kind: TransferKind,
        quoted: bool,
        postings: &mut [Option<ForeignPosting>],
    ) {
        let records = self.journal.records();
        if kind == TransferKind::FxFee {
            return;
        }
        let rates = self.rates(Lane::Cash, first);
        let principal =
            |indices: &[usize], kind| self.principal_rows(indices, kind, first, rates, postings);
        let Some((paid, debit)) = principal(&flow.paid, kind) else {
            return;
        };
        let Some((received, credit)) = principal(&flow.received, kind) else {
            return;
        };
        if credit == 0
            || paid
                .iter()
                .any(|&i| self.group_row(records[i].payer, Lane::Cash, i) != group)
        {
            return;
        }
        let from = rates[flow.origin as usize];
        let to = rates[flow.destination as usize];
        let exact =
            i128::from(debit) * i128::from(from.raw()) == i128::from(credit) * i128::from(to.raw());
        let quote_rate = to / from;
        let priced_bundle = quoted
            && (kind == TransferKind::Fee || debit == 0)
            && is_priced_bundle(flow, quote_rate, &principal);
        let priced_purchase = quoted
            && kind == TransferKind::Purchase
            && quote_rate.mul_int(credit) == debit
            && (debit > 0 || priced_bundle);
        let rounded_relocation = kind == TransferKind::Transfer
            && matches!(paid.as_slice(), [index] if records[*index].payer.is_relocation_cash())
            && received.len() == 1
            && (from / to).mul_int(debit) == credit;
        if !exact && !priced_purchase && !priced_bundle && !rounded_relocation {
            return;
        }
        if paid.is_empty() {
            for &index in &received {
                postings[index].as_mut().unwrap().rounded_zero_debit = true;
            }
        }
        let Some(group) = group else {
            return;
        };
        let done = Elimination {
            group,
            kind,
            paid,
            received,
            debit,
            credit,
            priced_purchase,
            quote_rate,
        };
        self.apply_elimination(done, postings);
    }

    /// The linked, positive postings of one kind among `indices` and their total, or `None` when
    /// any of them is not part of a plain principal at the rates of `first`.
    fn principal_rows(
        &self,
        indices: &[usize],
        kind: TransferKind,
        first: usize,
        rates: &[Fx],
        postings: &[Option<ForeignPosting>],
    ) -> PrincipalRows {
        let records = self.journal.records();
        let mut rows = Vec::new();
        let mut total = 0i64;
        for &index in indices.iter().filter(|&&i| records[i].kind == kind) {
            let record = &records[index];
            if !postings[index].is_some_and(|posting| posting.linked_once)
                || record.amount <= 0
                || record.turn != records[first].turn
                || self.rates(Lane::Cash, index) != rates
            {
                return None;
            }
            total = total.checked_add(record.amount)?;
            rows.push(index);
        }
        Some((rows, total))
    }

    fn apply_elimination(&self, done: Elimination, postings: &mut [Option<ForeignPosting>]) {
        let records = self.journal.records();
        let internal =
            |i: usize| self.group_row(records[i].payee, Lane::Cash, i) == Some(done.group);
        if done.received.iter().all(|&i| internal(i)) {
            for index in done.paid.into_iter().chain(done.received) {
                postings[index].as_mut().unwrap().eliminated = records[index].amount;
            }
        } else if done.kind == TransferKind::Purchase && done.paid.len() <= 1 {
            self.allocate_rounded_debit(&done, postings);
        }
    }

    /// Allocates the rounded debit in recorded payout order, retaining its full remainder.
    fn allocate_rounded_debit(&self, done: &Elimination, postings: &mut [Option<ForeignPosting>]) {
        let records = self.journal.records();
        let mut settled = 0;
        let mut allocated = 0;
        for &index in &done.received {
            settled += records[index].amount;
            let through = if done.priced_purchase {
                done.quote_rate.mul_int(settled)
            } else {
                let total = i128::from(done.credit);
                ((i128::from(done.debit) * i128::from(settled) + total / 2) / total) as i64
            };
            let internal =
                self.group_row(records[index].payee, Lane::Cash, index) == Some(done.group);
            if internal {
                postings[index].as_mut().unwrap().eliminated = records[index].amount;
            }
            if let Some(&payer) = done.paid.first().filter(|_| internal) {
                postings[payer].as_mut().unwrap().eliminated += through - allocated;
            }
            allocated = through;
        }
    }
}

/// The postings of one kind in a principal and their total.
type PrincipalRows = Option<(Vec<usize>, i64)>;

fn link_leg(foreign: &mut [Option<ForeignPosting>], indices: &[usize], leg: ForeignLeg) {
    for &index in indices {
        foreign[index] = Some(ForeignPosting {
            leg,
            linked_once: foreign[index].is_none(),
            eliminated: 0,
            withheld: 0,
            rounded_zero_debit: false,
        });
    }
}

/// What the principal postings of one eliminated cash pair came to.
struct Elimination {
    group: usize,
    kind: TransferKind,
    paid: Vec<usize>,
    received: Vec<usize>,
    debit: i64,
    credit: i64,
    priced_purchase: bool,
    quote_rate: Fx,
}

/// Whether the goods and the freight of a quoted purchase were each priced at the quote rate.
fn is_priced_bundle(
    flow: &super::ForeignFlow,
    quote_rate: Fx,
    principal: &dyn Fn(&[usize], TransferKind) -> PrincipalRows,
) -> bool {
    let bundle = || {
        let (_, goods_debit) = principal(&flow.paid, TransferKind::Purchase)?;
        let (_, goods_credit) = principal(&flow.received, TransferKind::Purchase)?;
        let (_, freight_debit) = principal(&flow.paid, TransferKind::Fee)?;
        let (_, freight_credit) = principal(&flow.received, TransferKind::Fee)?;
        let combined = goods_credit.checked_add(freight_credit)?;
        Some(
            goods_credit > 0
                && freight_credit > 0
                && quote_rate.mul_int(goods_credit) == goods_debit
                && quote_rate.mul_int(combined).checked_sub(goods_debit) == Some(freight_debit),
        )
    };
    bundle() == Some(true)
}

/// An amount of currency `from` in currency `to`.
pub(super) fn value_in(rates: &[Fx], from: i32, to: i32, amount: i64) -> i64 {
    if from == to {
        amount
    } else {
        (rates[from as usize] / rates[to as usize]).mul_int(amount)
    }
}

pub(super) fn reference_value(rates: &[Fx], currency: Option<i32>, amount: i64) -> i64 {
    currency.map_or(amount, |index| rates[index as usize].mul_int(amount))
}

pub(super) fn opening_flows(world: &WorldState, nodes: &NodeTable, stats: &mut QuarterStats) {
    // Present the capital held after assignment, while the regular journal keeps the
    // original seeding owner. Internal funding is eliminated in both group presentations.
    let mut fold = Fold::new(world, nodes, &world.journal);
    fold.opening_statement = true;
    fold.collect(stats, &fold.foreign_postings());
}

/// Folds the journal using the recorded valuation and ownership boundaries, then clears it.
pub fn fold_quarter(world: &mut WorldState, nodes: &NodeTable) -> QuarterStats {
    let stats = current_quarter(world, nodes);
    world.journal.clear();
    stats
}

/// Statement basis at command time, including postings since the last close.
pub(crate) fn current_quarter(world: &WorldState, nodes: &NodeTable) -> QuarterStats {
    let fold = Fold::new(world, nodes, &world.journal);
    fold.quarter(&fold.foreign_postings())
}

/// An eliminated cash pair in its two original currencies. The residual is measured in Q16
/// reference coins at the transaction rate, with a positive value indicating net cash paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignElimination {
    pub flow: usize,
    pub group: usize,
    pub kind: TransferKind,
    pub origin: i32,
    pub destination: i32,
    pub paid: i64,
    pub received: i64,
    pub reference_residual_q16: i128,
}

/// Recompute the adjustments for one decoded quarter using its own rates and ownership evidence.
pub fn foreign_eliminations(
    ctx: &SimContext,
    period: &super::JournalPeriod,
) -> Result<Vec<ForeignElimination>, crate::SimError> {
    let journal = &period.journal;
    let fold = Fold::archived(ctx, period)?;
    fold.check_foreign_escrows()?;
    let postings = fold.foreign_postings();
    let mut rows = BTreeMap::new();
    let legs = journal
        .foreign_flows()
        .iter()
        .enumerate()
        .flat_map(|(flow_index, flow)| {
            [(&flow.paid, false), (&flow.received, true)]
                .into_iter()
                .flat_map(move |(indices, incoming)| {
                    indices
                        .iter()
                        .map(move |&index| (flow_index, flow, index, incoming))
                })
        });
    for (flow_index, flow, index, incoming) in legs {
        let amount = postings[index].map_or(0, |p| p.eliminated);
        if amount == 0 {
            continue;
        }
        let record = &journal.records()[index];
        let actor = if incoming { record.payee } else { record.payer };
        let group = fold
            .group_row(actor, Lane::Cash, index)
            .expect("eliminated group");
        let row = rows
            .entry((flow_index, group, record.kind))
            .or_insert(ForeignElimination {
                flow: flow_index,
                group,
                kind: record.kind,
                origin: flow.origin,
                destination: flow.destination,
                paid: 0,
                received: 0,
                reference_residual_q16: 0,
            });
        let rates = fold.rates(Lane::Cash, index);
        if incoming {
            row.received += amount;
            row.reference_residual_q16 -=
                i128::from(amount) * i128::from(rates[flow.destination as usize].raw());
        } else {
            row.paid += amount;
            row.reference_residual_q16 +=
                i128::from(amount) * i128::from(rates[flow.origin as usize].raw());
        }
    }
    Ok(rows.into_values().collect())
}

fn finish_week_evidence(ctx: &mut SimContext) {
    let due = std::array::from_fn(|i| ctx.is_due(WorldLevel::ALL[i]));
    // The section is held outside the component table to keep observations out of the world hash.
    let mark = ctx.world.probe().timer();
    let mut prices = std::mem::take(&mut ctx.world.price_evidence);
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let rates = &ctx.world.get::<CurrencyState>().exchange_rate;
    let fork = (ctx.services.fork_join, ctx.world.probe());
    prices.observe_week(ctx.clock(), nodes, markets, rates, due, fork);
    ctx.world.price_evidence = prices;
    ctx.world.probe().stop("stats/prices", mark);
    super::series::StatsSeries::observe_week(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let mark = ctx.world.probe().timer();
    let mut regional = std::mem::take(&mut ctx.world.regional_evidence);
    let money = ctx.world.probe().timer();
    let claims = super::regional::bank_claims(ctx);
    ctx.world.probe().stop("stats/series/money", money);
    regional.finish_week(&ctx.world, nodes, &claims);
    ctx.world.regional_evidence = regional;
    ctx.world.probe().stop("stats/regional", mark);
    let mark = ctx.world.probe().timer();
    let clock = ctx.clock().clone();
    ctx.world.loss_evidence.finish_week(&clock);
    super::production_accounts::record_carriage_week(&mut ctx.world, nodes, clock.turn);
    super::series::StatsSeries::record_boundary(&mut ctx.world, nodes, clock.turn);
    ctx.world.production_evidence.finish_week(&clock);
    ctx.world.stats_series.finish_week(&clock);
    super::office::close_metal_year(ctx);
    ctx.world.probe().stop("stats/losses_and_carriage", mark);
    ctx.world.get_mut::<MarketStore>().cleared_demand.fill(0);
}

/// What each group sold to others in the closing week, by purchase postings and accruals; the kinds
/// are those of `disclosure::sales`.
fn closing_sales(
    ctx: &SimContext,
    fold: &Fold<'_>,
    foreign: &[Option<ForeignPosting>],
) -> Vec<i64> {
    let mut closing_sales = vec![0; ctx.world.get::<GroupTable>().count()];
    for (index, record) in ctx
        .world
        .journal
        .records()
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, r)| r.turn == ctx.turn())
    {
        if !matches!(
            record.kind,
            TransferKind::Purchase | TransferKind::MetalPurchase | TransferKind::SiteGoods
        ) {
            continue;
        }
        if let Some(g) = fold
            .group_row(record.payee, Lane::Cash, index)
            .filter(|&g| Some(g) != fold.group_row(record.payer, Lane::Cash, index))
        {
            closing_sales[g] +=
                record.amount + foreign[index].map_or(0, |p| p.withheld - p.eliminated);
        }
    }
    for (index, record) in ctx
        .world
        .journal
        .accruals()
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, r)| r.week == ctx.turn())
    {
        if !matches!(
            record.kind,
            TransferKind::Purchase | TransferKind::CarriageFreight
        ) {
            continue;
        }
        if let Some(g) = fold
            .group_row(record.payee, Lane::Accrual, index)
            .filter(|&g| Some(g) != fold.group_row(record.payer, Lane::Accrual, index))
        {
            closing_sales[g] += record.amount;
        }
    }
    closing_sales
}

/// Run after the last event dispatch on the closing week, before the clock advances.
pub(crate) fn finish_turn(ctx: &mut SimContext) {
    if ctx.services.try_get::<NodeTable>().is_some()
        && ctx.world.try_get::<MarketStore>().is_some()
        && ctx.world.try_get::<CurrencyState>().is_some()
    {
        finish_week_evidence(ctx);
    }
    if !ctx.clock().is_quarter_end()
        || ctx.world.try_get::<GroupTable>().is_none()
        || ctx.world.try_get::<CurrencyState>().is_none()
    {
        return;
    }
    if let Some(nodes) = ctx.services.try_get::<NodeTable>() {
        let fold_t = ctx.world.probe().timer();
        let fold =
            Fold::new(&ctx.world, nodes, &ctx.world.journal).with_fork(ctx.services.fork_join);
        let foreign = fold.foreign_postings();
        let closing_sales = closing_sales(ctx, &fold, &foreign);
        let collect_t = ctx.world.probe().timer();
        let stats = fold.quarter(&foreign);
        ctx.world
            .probe()
            .stop("quarter_close/fold_collect", collect_t);
        let reconciliation = fold.intragroup_reconciliation(&foreign);
        ctx.world.probe().stop("quarter_close/fold", fold_t);
        crate::stats::JournalArchive::close(ctx, reconciliation);
        ctx.world.stats_history.push(stats);
        super::statement_history::close(ctx, &closing_sales);
        super::macro_accounts::close_period(ctx);
    }
}
