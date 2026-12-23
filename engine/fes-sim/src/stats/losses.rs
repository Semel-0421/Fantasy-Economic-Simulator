//! Physical write-offs and evidenced inventory costs. The price series uses the outlet quote
//! and exchange rate when goods leave the market. Carrying costs use the removed lots' own basis.
use super::aggregate::{Scope, QUARTER_HISTORY, YEAR_HISTORY};
use super::inventory::MarketInventory;
use super::Account;
use crate::agents::{AgentTable, FacilityTable, GroupTable, VentureTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::economy::{CurrencyState, MarketStore};
use crate::world::{NodeTable, WorldState};
use fes_core::{Fx, WorldLevel};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LossClass {
    /// Spoiled household consignments guaranteed to come from their own harvest.
    ProducerSpoilage = 0,
    /// Physically spoiled, but direct household purchases or older stock may be the source.
    UnverifiedConsignment = 1,
    /// Physically spoiled stock already owned by traders.
    TraderSpoilage = 2,
    /// The engine combines possible home consumption and spoilage above the consignment cap.
    UnclassifiedHomeSurplus = 3,
    /// Spoiled in a facility's input store, valued at the lots' book cost.
    StoreSpoilage = 4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LossTotals {
    pub quantity: i64,
    pub value: i64,
    pub reference_value: i64,
}

impl LossTotals {
    fn add(&mut self, other: Self) {
        self.quantity = self.quantity.saturating_add(other.quantity);
        self.value = self.value.saturating_add(other.value);
        self.reference_value = self.reference_value.saturating_add(other.reference_value);
    }
}

/// Outlet (or the facility's) node, exact good (including grade), and LossClass wire code.
type Totals = BTreeMap<(i32, i32, u8), LossTotals>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LossPeriod {
    pub year: i32,
    pub quarter: u8,
    pub weeks: u32,
    pub totals: Totals,
}

impl LossPeriod {
    /// Physical units and nominal value by good. World values use the reference currency.
    pub fn by_good(
        &self,
        nodes: &NodeTable,
        scope: Scope,
        class: LossClass,
    ) -> BTreeMap<i32, (i64, i64)> {
        let mut out = BTreeMap::new();
        for (&(node, good, code), row) in &self.totals {
            if code != class as u8 {
                continue;
            }
            let included = match scope {
                Scope::World => true,
                Scope::Continent(id) => nodes.continent[node as usize] == id,
                Scope::Nation(id) => id >= 0 && nodes.ancestor_at(node, WorldLevel::Nation) == id,
                Scope::Region(id) => id >= 0 && nodes.ancestor_at(node, WorldLevel::Region) == id,
            };
            if !included {
                continue;
            }
            let (qty, value) = out.entry(good).or_insert((0_i64, 0_i64));
            *qty = qty.saturating_add(row.quantity);
            *value = value.saturating_add(if scope == Scope::World {
                row.reference_value
            } else {
                row.value
            });
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LossEvidence {
    pub current: Totals,
    pub current_weeks: u32,
    /// Upper bound on previously acquired or unverified units in a cell's consignment.
    /// Missing cells may contain consignment from a save without provenance.
    pub unknown_consigned: BTreeMap<usize, i64>,
    pub quarters: VecDeque<LossPeriod>,
    pub yearly: VecDeque<LossPeriod>,
    pub carrying: CarryingLossEvidence,
}

/// Physical removals after all sales in that clearing, retaining each legal owner's basis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MarketSpoilage {
    pub market: usize,
    pub cell: usize,
    pub remaining_consigned: i64,
    pub lots: Vec<LotFill>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spoilage {
    pub market: usize,
    pub cell: usize,
    pub quantity: i64,
    pub consigned: i64,
    pub remaining_consigned: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CarryingLossCause {
    MarketSpoilage,
    RoadTheft,
    SeaWreck,
    WarehouseClaimExpiry,
    StoreSpoilage,
    /// The crop in the field of a farm that closed.
    AbandonedCrop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CarryingLossKey {
    pub group: Option<i32>,
    pub node: i32,
    pub good: i32,
    pub owner: Account,
    pub currency: i32,
    pub cause: CarryingLossCause,
}

pub type CarryingLosses = BTreeMap<CarryingLossKey, MarketInventory>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarryingLossQuarter {
    pub weeks: u32,
    pub losses: CarryingLosses,
}

impl CarryingLossQuarter {
    pub fn complete(&self) -> bool {
        self.weeks == WEEKS_PER_QUARTER as u32
    }

    pub fn for_group(
        &self,
        group: i32,
    ) -> impl Iterator<Item = (&CarryingLossKey, &MarketInventory)> {
        self.losses
            .range(
                CarryingLossKey {
                    group: Some(group),
                    node: -1,
                    good: 0,
                    owner: Account::Genesis,
                    currency: 0,
                    cause: CarryingLossCause::MarketSpoilage,
                }..,
            )
            .take_while(move |(key, _)| key.group == Some(group))
    }
}

/// Noncash write-offs in the currency of each lot's recorded basis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarryingLossEvidence {
    pub current_weeks: u32,
    pub current: CarryingLosses,
    /// Quarter-ending turn to observed write-offs.
    pub quarters: BTreeMap<i32, CarryingLossQuarter>,
}

impl CarryingLossEvidence {
    pub(crate) fn record(
        &mut self,
        key: CarryingLossKey,
        units: i64,
        basis: Option<InventoryBasis>,
    ) {
        if units > 0 {
            self.current
                .entry(key)
                .or_default()
                .add(key.group.unwrap_or(-1), units, basis);
        }
    }

    fn finish_week(&mut self, clock: &SimClock) {
        self.current_weeks += 1;
        if !clock.is_quarter_end() {
            return;
        }
        self.quarters.insert(
            clock.turn,
            CarryingLossQuarter {
                weeks: std::mem::take(&mut self.current_weeks),
                losses: std::mem::take(&mut self.current),
            },
        );
        while self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_first();
        }
    }

    pub(crate) fn valid_for(&self, world: &WorldState) -> bool {
        let Some(markets) = world.try_get::<MarketStore>() else {
            return self == &Self::default();
        };
        let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
        let currencies = world
            .try_get::<CurrencyState>()
            .map_or(0, CurrencyState::continent_count);
        let valid_rows = |rows: &CarryingLosses| {
            rows.iter().all(|(key, row)| {
                let owner_valid = owner_in_range(world, markets, key, (groups, currencies));
                owner_valid
                    && key.group.is_none_or(|id| in_range(id, groups))
                    && in_range(key.currency, currencies)
                    && in_range(key.node, markets.market_count())
                    && in_range(key.good, markets.good_category.len())
                    && (key.cause != CarryingLossCause::MarketSpoilage
                        || markets.try_find_cell(key.node as usize, key.good).is_some())
                    && row.known_units >= 0
                    && row.unknown_units >= 0
                    && (row.known_units > 0 || row.unknown_units > 0)
                    && row.legal_cost >= 0
                    && row.group_cost >= 0
                    && (row.known_units > 0 || row.legal_cost == 0 && row.group_cost == 0)
            })
        };
        let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
        self.current_weeks < WEEKS_PER_QUARTER as u32
            && valid_rows(&self.current)
            && self.quarters.len() <= QUARTER_HISTORY
            && self.quarters.iter().all(|(&closed, quarter)| {
                (0..=turn).contains(&closed)
                    && closed % WEEKS_PER_QUARTER == WEEKS_PER_QUARTER - 1
                    && (1..=WEEKS_PER_QUARTER as u32).contains(&quarter.weeks)
                    && valid_rows(&quarter.losses)
            })
    }
}

/// Whether goods of the class can be lost at the node: a store may hold a good its node does not
/// trade, every other loss is a market cell's.
fn class_has_place(markets: &MarketStore, class: u8, node: i32, good: i32) -> bool {
    if class == LossClass::StoreSpoilage as u8 {
        return in_range(good, markets.good_category.len());
    }
    class < LossClass::StoreSpoilage as u8 && markets.try_find_cell(node as usize, good).is_some()
}

fn in_range(id: i32, count: usize) -> bool {
    usize::try_from(id).is_ok_and(|id| id < count)
}

/// Whether the account that carried the loss exists; `counts` are the groups and currencies.
fn owner_in_range(
    world: &WorldState,
    markets: &MarketStore,
    key: &CarryingLossKey,
    (groups, currencies): (usize, usize),
) -> bool {
    match key.owner {
        Account::Households(id) => in_range(id, markets.market_count()),
        Account::Merchant(id) => in_range(
            id,
            world.try_get::<AgentTable>().map_or(0, AgentTable::count),
        ),
        Account::Facility(id) => in_range(
            id,
            world
                .try_get::<FacilityTable>()
                .map_or(0, FacilityTable::count),
        ),
        Account::Group(id) => in_range(id, groups) && key.group == Some(id),
        Account::Venture(id) => {
            key.group.is_none()
                && in_range(
                    id,
                    world
                        .try_get::<VentureTable>()
                        .map_or(0, VentureTable::count),
                )
        }
        Account::Player(id) => in_range(id, currencies),
        _ => false,
    }
}

impl LossEvidence {
    pub(crate) fn record(
        &mut self,
        node: i32,
        good: i32,
        class: LossClass,
        qty: i64,
        price: i32,
        rate: Fx,
    ) {
        let value = qty.saturating_mul(i64::from(price.max(0)));
        self.record_value((node, good, class), qty, value, rate);
    }

    /// `record` with the lost units' whole value.
    pub(crate) fn record_value(
        &mut self,
        (node, good, class): (i32, i32, LossClass),
        qty: i64,
        value: i64,
        rate: Fx,
    ) {
        if qty > 0 {
            // Same Q16 rounding as Fx::mul_int, saturating very large statistical valuations.
            let reference = (i128::from(value) * i128::from(rate.raw())
                + i128::from(Fx::ONE_RAW / 2))
                >> Fx::FRACTION_BITS;
            self.current
                .entry((node, good, class as u8))
                .or_default()
                .add(LossTotals {
                    quantity: qty,
                    value,
                    reference_value: reference.clamp(0, i128::from(i64::MAX)) as i64,
                });
        }
    }

    pub(crate) fn consign(&mut self, cell: usize, old: i64, put: i64, before_harvest: i64) {
        let unknown = self.unknown_consigned.entry(cell).or_insert(old);
        *unknown = (*unknown).min(old) + before_harvest.clamp(0, put);
    }

    /// `consign` of goods the household bought: none of them is its own harvest.
    pub(crate) fn consign_bought(&mut self, cell: usize, old: i64, put: i64) {
        self.consign(cell, old, put, put);
    }

    pub(crate) fn record_spoilage(&mut self, loss: Spoilage, markets: &MarketStore, rate: Fx) {
        let before = loss.remaining_consigned + loss.consigned;
        let unknown = self
            .unknown_consigned
            .get(&loss.cell)
            .copied()
            .unwrap_or(before)
            .min(before);
        let unverified = loss.consigned.min(unknown);
        for (class, qty) in [
            (LossClass::ProducerSpoilage, loss.consigned - unverified),
            (LossClass::UnverifiedConsignment, unverified),
            (LossClass::TraderSpoilage, loss.quantity - loss.consigned),
        ] {
            self.record(
                loss.market as i32,
                markets.cell_good[loss.cell],
                class,
                qty,
                markets.price[loss.cell],
                rate,
            );
        }
        if let Some(bound) = self.unknown_consigned.get_mut(&loss.cell) {
            *bound = unknown.min(loss.remaining_consigned);
        }
    }

    pub(crate) fn finish_week(&mut self, clock: &SimClock) {
        self.carrying.finish_week(clock);
        self.current_weeks += 1;
        if !clock.is_quarter_end() {
            return;
        }
        let year = clock.year() + 1;
        let quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
        self.quarters.push_back(LossPeriod {
            year,
            quarter,
            weeks: std::mem::take(&mut self.current_weeks),
            totals: std::mem::take(&mut self.current),
        });
        if self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_front();
        }
        if quarter != 4 {
            return;
        }
        let mut annual = LossPeriod {
            year,
            ..Default::default()
        };
        for q in self.quarters.iter().filter(|q| q.year == year) {
            annual.weeks += q.weeks;
            super::aggregate::add_totals(&mut annual.totals, &q.totals, LossTotals::add);
        }
        super::aggregate::push_year(&mut self.yearly, annual);
    }

    pub(crate) fn valid_for(&self, markets: Option<&MarketStore>) -> bool {
        let Some(markets) = markets else {
            return self == &Self::default();
        };
        let valid_rows = |rows: &Totals| {
            rows.iter().all(|(&(node, good, class), row)| {
                (0..markets.market_count() as i32).contains(&node)
                    && class_has_place(markets, class, node, good)
                    && row.quantity > 0
                    && row.value >= 0
                    && row.reference_value >= 0
            })
        };
        let valid_periods = |rows: &VecDeque<LossPeriod>, annual: bool| {
            let (weeks, quarters) = if annual {
                (WEEKS_PER_YEAR, 0..=0)
            } else {
                (WEEKS_PER_QUARTER, 1..=4)
            };
            rows.iter()
                .map(|p| (p.year, p.quarter))
                .is_sorted_by(|a, b| a < b)
                && rows.iter().all(|p| {
                    (1..=i32::MAX / WEEKS_PER_YEAR + 1).contains(&p.year)
                        && quarters.contains(&p.quarter)
                        && (1..=weeks as u32).contains(&p.weeks)
                        && valid_rows(&p.totals)
                })
        };
        self.current_weeks < WEEKS_PER_QUARTER as u32
            && valid_rows(&self.current)
            && self.unknown_consigned.iter().all(|(&cell, &upper)| {
                cell < markets.cell_count() && (0..=i64::from(i32::MAX) * 2).contains(&upper)
            })
            && self.quarters.len() <= QUARTER_HISTORY
            && valid_periods(&self.quarters, false)
            && self.yearly.len() <= YEAR_HISTORY
            && valid_periods(&self.yearly, true)
    }
}

#[cfg(test)]
#[path = "losses_tests.rs"]
mod tests;
