//! Sparse structure-of-arrays market state (section `economy.markets`, versions 1–10)
//! and the per-market multiplier table (C# `MarketFlows`, not saved).
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::stats::Account;
use crate::world::{Component, NodeTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use std::collections::BTreeMap;
use storage::StorageBook;

mod commissions;
mod lots;
mod storage;
pub(crate) use lots::lot_owner_currency;
pub use lots::{InventoryBasis, LotBook, LotFill, LotTax};

/// Market (= node) cells: market `m` owns cells `market_cell_start[m] .. + market_cell_count[m]`,
/// sorted by good id. Supply and demand are accumulators since the market's last price update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketStore {
    // Layout (static, rebuilt from data).
    pub market_cell_start: Vec<i32>,
    pub market_cell_count: Vec<i32>,
    pub cell_good: Vec<i32>,
    /// Per cell: 1 when the good is a specialty of the market's node (anchored lower), else 0.
    pub cell_specialty: Vec<u8>,
    // Per-good static data copied from definitions.
    pub good_base_price: Vec<i32>,
    pub good_base_demand: Vec<i32>,
    pub good_category: Vec<i32>,
    pub good_weight: Vec<i32>,
    pub good_size: Vec<i32>,
    /// Per good: 1 for a raw-stage good (static, not saved); only raw stock suffers storage loss.
    pub good_raw: Vec<u8>,
    pub(super) commission_permille: i32,
    pub(super) storage_permille_per_week: i32,
    // Dynamic state (saved).
    pub price: Vec<i32>,
    pub prev_price: Vec<i32>,
    pub stock: Vec<i32>,
    pub supply: Vec<i32>,
    pub demand: Vec<i32>,
    /// Physical stock in named lots is independent of the legacy stock and supply columns.
    pub(crate) lots: LotBook,
    commission_carry: BTreeMap<(i32, Account), u32>,
    storage: StorageBook,
    /// Price signals for titled goods since this cell's last clearing.
    pub deposited_owned: Vec<i32>,
    pub sold_owned: Vec<i32>,
    /// Per cell: inputs facilities could not buy since the last price update (DEC-078).
    pub input_bid: Vec<i32>,
    /// Historical pooled consignments, retained for reading saves with unassigned title.
    pub consigned: Vec<i64>,
    /// Historical unpaid proceeds. Outstanding amounts require an explicit save migration.
    pub consigned_owed: Vec<i64>,
    /// Per cell: units buyers wanted a week at its last price step (demand over the turns it
    /// covered); the households' consigned surplus is capped at a few weeks of it (spec 12.2).
    pub weekly_demand: Vec<i32>,
    /// Exact demand at the last price clearing. Statistics consume this on that turn only.
    pub(crate) cleared_demand: Vec<i32>,
}

/// Maximum whole-coin bid with positive resale margin before other costs.
/// Callers still check unfilled retail demand, carrying capacity and spendable dealer cash.
pub fn dealer_offer(retail: i32) -> i32 {
    retail.saturating_sub(1).max(0)
}

impl MarketStore {
    /// An all-zero store of this shape.
    pub fn new(market_count: usize, cell_count: usize, good_count: usize) -> Self {
        Self {
            market_cell_start: vec![0; market_count],
            market_cell_count: vec![0; market_count],
            cell_good: vec![0; cell_count],
            cell_specialty: vec![0; cell_count],
            good_base_price: vec![0; good_count],
            good_base_demand: vec![0; good_count],
            good_category: vec![0; good_count],
            good_weight: vec![0; good_count],
            good_size: vec![0; good_count],
            good_raw: vec![0; good_count],
            commission_permille: 0,
            storage_permille_per_week: 0,
            price: vec![0; cell_count],
            prev_price: vec![0; cell_count],
            stock: vec![0; cell_count],
            supply: vec![0; cell_count],
            demand: vec![0; cell_count],
            lots: LotBook::default(),
            commission_carry: BTreeMap::new(),
            storage: StorageBook::default(),
            deposited_owned: vec![0; cell_count],
            sold_owned: vec![0; cell_count],
            input_bid: vec![0; cell_count],
            consigned: vec![0; cell_count],
            consigned_owed: vec![0; cell_count],
            weekly_demand: vec![0; cell_count],
            cleared_demand: vec![0; cell_count],
        }
    }

    pub fn market_count(&self) -> usize {
        self.market_cell_start.len()
    }

    pub(crate) fn market_for_cell(&self, cell: usize) -> i32 {
        (self
            .market_cell_start
            .partition_point(|&start| start as usize <= cell)
            - 1) as i32
    }

    pub fn cell_count(&self) -> usize {
        self.cell_good.len()
    }

    /// The cell of `good` in `market`, by binary search over the market's sorted cells.
    pub fn try_find_cell(&self, market: usize, good: i32) -> Option<usize> {
        let start = self.market_cell_start[market] as usize;
        let end = start + self.market_cell_count[market] as usize;
        self.cell_good[start..end]
            .binary_search(&good)
            .ok()
            .map(|i| start + i)
    }

    /// The cells of the four grades of the base good `base` (grade zero's id) in `market`, by one
    /// search: the sorted cells of the grades sit side by side.
    pub fn grade_cells(&self, market: usize, base: i32) -> [Option<usize>; 4] {
        let start = self.market_cell_start[market] as usize;
        let end = start + self.market_cell_count[market] as usize;
        let goods = &self.cell_good[start..end];
        let mut out = [None; 4];
        let mut i = goods.partition_point(|&g| g < base);
        while i < goods.len() && goods[i] < base + 4 {
            out[(goods[i] - base) as usize] = Some(start + i);
            i += 1;
        }
        out
    }

    pub fn carries(&self, market: usize, good: i32) -> bool {
        self.try_find_cell(market, good).is_some()
    }

    /// Clamps to `0..=i32::MAX` (C# `ClampToNonNegativeInt`).
    pub fn clamp_to_non_negative_int(value: i64) -> i32 {
        value.clamp(0, i64::from(i32::MAX)) as i32
    }
}

impl Component for MarketStore {
    fn key(&self) -> &'static str {
        "economy.markets"
    }

    fn version(&self) -> i32 {
        11
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_i32s(w, &self.price);
        write_i32s(w, &self.prev_price);
        write_i32s(w, &self.stock);
        write_i32s(w, &self.supply);
        write_i32s(w, &self.demand);
        write_i32s(w, &self.input_bid);
        write_i64s(w, &self.consigned);
        write_i64s(w, &self.consigned_owed);
        write_i32s(w, &self.weekly_demand);
        write_i32s(w, &self.deposited_owned);
        write_i32s(w, &self.sold_owned);
        self.write_commissions(w);
        self.storage.write(w);
        self.lots.write(w);
        self.lots.write_reservations(w);
        self.lots.write_pledges(w);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !(1..=11).contains(&version) {
            return Err(IoError::InvalidLength);
        }
        read_i32s(r, &mut self.price)?;
        read_i32s(r, &mut self.prev_price)?;
        read_i32s(r, &mut self.stock)?;
        read_i32s(r, &mut self.supply)?;
        read_i32s(r, &mut self.demand)?;
        read_i32s(r, &mut self.input_bid)?;
        // Saves before version 3 hold nothing on consignment.
        if version >= 3 {
            read_i64s(r, &mut self.consigned)?;
            read_i64s(r, &mut self.consigned_owed)?;
        } else {
            self.consigned.fill(0);
            self.consigned_owed.fill(0);
        }
        // Saves before version 4 know no demand history: nothing may be consigned until a step.
        if version >= 4 {
            read_i32s(r, &mut self.weekly_demand)?;
        } else {
            self.weekly_demand.fill(0);
        }
        if version >= 5 {
            read_i32s(r, &mut self.deposited_owned)?;
            read_i32s(r, &mut self.sold_owned)?;
            if self
                .deposited_owned
                .iter()
                .chain(&self.sold_owned)
                .any(|&n| n < 0)
            {
                return Err(IoError::InvalidLength);
            }
            self.commission_carry = if version >= 9 {
                self.read_commissions(r)?
            } else {
                BTreeMap::new()
            };
            self.storage = if version >= 10 {
                StorageBook::read(r, self)?
            } else {
                StorageBook::default()
            };
            self.lots = LotBook::read(r, self.cell_count(), version)?;
        } else {
            self.deposited_owned.fill(0);
            self.sold_owned.fill(0);
            self.lots = LotBook::default();
            self.commission_carry.clear();
            self.storage = StorageBook::default();
        }
        Ok(())
    }
}

/// Number of `ModifierTarget` values (C# `ModifierTargets.Count`).
pub const MODIFIER_TARGETS: usize = 3;

/// Event-modifier multipliers folded per market, category and target; derived each turn, not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketFlows {
    pub category_count: usize,
    /// Raw Q16 multipliers indexed `((market * category_count) + category) * MODIFIER_TARGETS + target`.
    pub multipliers: Vec<i64>,
}

impl MarketFlows {
    pub fn new(nodes: &NodeTable, category_count: usize) -> Self {
        let category_count = category_count.max(1);
        Self {
            category_count,
            multipliers: vec![Fx::ONE_RAW; nodes.count() * category_count * MODIFIER_TARGETS],
        }
    }

    pub fn multiplier_index(&self, market: usize, category: usize, target: usize) -> usize {
        (market * self.category_count + category) * MODIFIER_TARGETS + target
    }
}
