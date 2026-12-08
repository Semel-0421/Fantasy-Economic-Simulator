use super::{Sector, TransferKind};
use std::collections::{BTreeMap, VecDeque};

pub const YEAR_HISTORY: usize = 10;
pub(super) const QUARTER_HISTORY: usize = 4;

/// Continents use currency indices. Nations and regions use world node indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    World,
    Continent(i32),
    Nation(i32),
    Region(i32),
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

use super::journal::{OwnerChange, RateSpan};
use super::{Account, GoodsRecord, Journal};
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

#[derive(Clone, Copy)]
enum Lane {
    Cash,
    Goods,
    Accrual,
}

impl Lane {
    fn end(self, span: &RateSpan) -> usize {
        match self {
            Self::Cash => span.cash,
            Self::Goods => span.goods,
            Self::Accrual => span.accruals,
        }
    }
}

#[derive(Clone, Copy)]
enum ForeignLeg {
    Paid,
    Received,
}

struct Posting {
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
    index: usize,
    accrued: bool,
    foreign: Option<ForeignLeg>,
}

struct Fold<'a> {
    world: &'a WorldState,
    places: Vec<Location>,
    journal: &'a Journal,
    owners: BTreeMap<i32, Vec<&'a OwnerChange>>,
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
            owners,
        }
    }

    fn quarter(&self) -> QuarterStats {
        let clock = self.world.get::<SimClock>();
        let mut stats = QuarterStats {
            year: clock.year() + 1,
            quarter: (clock.week() / WEEKS_PER_QUARTER + 1) as u8,
            by_group: vec![GroupFlows::default(); self.world.get::<GroupTable>().count()],
            ..Default::default()
        };
        self.collect(&mut stats);
        stats
    }

    fn party(&self, account: Account) -> Party {
        let node = account.node(self.world);
        Party {
            account,
            sector: account.sector(self.world.get::<GroupTable>()),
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
        let spans = &self.journal.rate_spans;
        spans
            .get(spans.partition_point(|span| lane.end(span) <= index))
            .map_or_else(
                || self.world.get::<CurrencyState>().exchange_rate.as_slice(),
                |span| span.rates.as_slice(),
            )
    }

    fn group_row(&self, account: Account, index: usize, accrued: bool) -> Option<usize> {
        let end = |change: &OwnerChange| {
            if accrued {
                change.accruals
            } else {
                change.cash
            }
        };
        let group = match account {
            Account::Group(group) => group,
            Account::Facility(id) => {
                let current = self.world.get::<FacilityTable>().group[id as usize];
                self.owners.get(&id).map_or(current, |changes| {
                    changes
                        .get(changes.partition_point(|change| end(change) <= index))
                        .map_or(current, |change| change.previous)
                })
            }
            Account::Merchant(id) => self.world.get::<AgentTable>().group[id as usize],
            _ => return None,
        };
        usize::try_from(group).ok()
    }

    fn add_group(
        &self,
        stats: &mut QuarterStats,
        group: usize,
        party: Party,
        entry: &Posting,
        incoming: bool,
    ) {
        let node = match entry.kind {
            TransferKind::Dividend
            | TransferKind::BondIssue
            | TransferKind::BondRedeem
            | TransferKind::ShareIssue => self.world.get::<GroupTable>().node[group],
            _ => party.place.node,
        };
        let flows = stats.by_group[group].by_node.entry(node).or_default();
        let target = match (incoming, entry.accrued) {
            (true, false) => &mut flows.cash_received,
            (false, false) => &mut flows.cash_paid,
            (true, true) => &mut flows.accrued_income,
            (false, true) => &mut flows.accrued_expense,
        };
        *target.entry(entry.kind).or_default() += entry.amount;
    }

    fn add_cash(&self, stats: &mut QuarterStats, entry: Posting) {
        let (payer, payee) = (self.party(entry.payer), self.party(entry.payee));
        let mut write = |scope, lane, amount| {
            let flows = stats.by_scope.entry(scope).or_default();
            let target = if entry.accrued {
                &mut flows.accruals
            } else {
                &mut flows.cash
            };
            *target.entry(lane).or_default() += amount;
        };
        match entry.foreign {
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
            None => {
                for scope in local_scopes(payer, payee) {
                    let (from, to) = local_sectors(scope, payer, payee);
                    write(scope, (from, to, entry.kind), entry.amount);
                }
                let lane = if entry.accrued {
                    Lane::Accrual
                } else {
                    Lane::Cash
                };
                let currency = payer.place.continent.or(payee.place.continent);
                let value = reference_value(self.rates(lane, entry.index), currency, entry.amount);
                write(
                    Scope::World,
                    (payer.sector, payee.sector, entry.kind),
                    value,
                );
            }
        }
        let from = self.group_row(payer.account, entry.index, entry.accrued);
        let to = self.group_row(payee.account, entry.index, entry.accrued);
        if from != to {
            if let Some(group) = from {
                self.add_group(stats, group, payer, &entry, false);
            }
            if let Some(group) = to {
                self.add_group(stats, group, payee, &entry, true);
            }
        }
    }

    fn add_goods(&self, stats: &mut QuarterStats, index: usize, entry: &GoodsRecord) {
        let (seller, buyer) = (self.party(entry.seller), self.party(entry.buyer));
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
                (Some(from), Some(to)) if from != to => {
                    (rates[from as usize] / rates[to as usize]).mul_int(entry.value)
                }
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

    fn collect(&self, stats: &mut QuarterStats) {
        let mut foreign = vec![None; self.journal.records().len()];
        for flow in self.journal.foreign_flows() {
            for &index in &flow.paid {
                foreign[index] = Some(ForeignLeg::Paid);
            }
            for &index in &flow.received {
                foreign[index] = Some(ForeignLeg::Received);
            }
        }
        for (index, entry) in self.journal.records().iter().enumerate() {
            self.add_cash(
                stats,
                Posting {
                    payer: entry.payer,
                    payee: entry.payee,
                    amount: entry.amount,
                    kind: entry.kind,
                    index,
                    accrued: false,
                    foreign: foreign[index],
                },
            );
        }
        for (index, entry) in self.journal.accruals().iter().enumerate() {
            self.add_cash(
                stats,
                Posting {
                    payer: entry.payer,
                    payee: entry.payee,
                    amount: entry.amount,
                    kind: entry.kind,
                    index,
                    accrued: true,
                    foreign: None,
                },
            );
        }
        for (index, entry) in self.journal.goods().iter().enumerate() {
            self.add_goods(stats, index, entry);
        }
    }
}

fn reference_value(rates: &[Fx], currency: Option<i32>, amount: i64) -> i64 {
    currency.map_or(amount, |index| rates[index as usize].mul_int(amount))
}

pub(super) fn opening_flows(world: &WorldState, nodes: &NodeTable, stats: &mut QuarterStats) {
    Fold::new(world, nodes, &world.journal).collect(stats);
}

/// Folds the journal using the recorded valuation and ownership boundaries, then clears it.
pub fn fold_quarter(world: &mut WorldState, nodes: &NodeTable) -> QuarterStats {
    let stats = current_quarter(world, nodes);
    world.journal.clear();
    stats
}

/// Statement basis at command time, including postings since the last close.
pub(crate) fn current_quarter(world: &WorldState, nodes: &NodeTable) -> QuarterStats {
    Fold::new(world, nodes, &world.journal).quarter()
}

/// Run after the last event dispatch on the closing week, before the clock advances.
pub(crate) fn finish_turn(ctx: &mut SimContext) {
    if ctx.services.try_get::<NodeTable>().is_some()
        && ctx.world.try_get::<MarketStore>().is_some()
        && ctx.world.try_get::<CurrencyState>().is_some()
    {
        let due = std::array::from_fn(|i| ctx.is_due(WorldLevel::ALL[i]));
        // The section is held outside the component table to keep observations out of the world hash.
        let mut prices = std::mem::take(&mut ctx.world.price_evidence);
        let nodes = ctx.services.get::<NodeTable>();
        let markets = ctx.world.get::<MarketStore>();
        let rates = &ctx.world.get::<CurrencyState>().exchange_rate;
        prices.observe_week(ctx.clock(), nodes, markets, rates, due);
        ctx.world.price_evidence = prices;
        let mut regional = std::mem::take(&mut ctx.world.regional_evidence);
        regional.finish_week(&ctx.world, nodes);
        ctx.world.regional_evidence = regional;
        let clock = ctx.clock().clone();
        ctx.world.loss_evidence.finish_week(&clock);
        ctx.world.production_evidence.finish_week(&clock);
        ctx.world.get_mut::<MarketStore>().cleared_demand.fill(0);
    }
    if !ctx.clock().is_quarter_end()
        || ctx.world.try_get::<GroupTable>().is_none()
        || ctx.world.try_get::<CurrencyState>().is_none()
    {
        return;
    }
    if let Some(nodes) = ctx.services.try_get::<NodeTable>() {
        let fold = Fold::new(&ctx.world, nodes, &ctx.world.journal);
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
            if record.kind != TransferKind::Purchase {
                continue;
            }
            if let Some(g) = fold
                .group_row(record.payee, index, false)
                .filter(|&g| Some(g) != fold.group_row(record.payer, index, false))
            {
                closing_sales[g] += record.amount;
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
            if record.kind != TransferKind::Purchase {
                continue;
            }
            if let Some(g) = fold
                .group_row(record.payee, index, true)
                .filter(|&g| Some(g) != fold.group_row(record.payer, index, true))
            {
                closing_sales[g] += record.amount;
            }
        }
        let stats = fold.quarter();
        ctx.world.journal.clear();
        ctx.world.stats_history.push(stats);
        super::statement_history::close(ctx, &closing_sales);
    }
}
