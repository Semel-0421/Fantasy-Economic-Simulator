//! Sparse structure-of-arrays market state (C# `MarketStore`, section `economy.markets`, version 4)
//! and the per-market multiplier table (C# `MarketFlows`, not saved).
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::world::{Component, NodeTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;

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
    // Dynamic state (saved).
    pub price: Vec<i32>,
    pub prev_price: Vec<i32>,
    pub stock: Vec<i32>,
    pub supply: Vec<i32>,
    pub demand: Vec<i32>,
    /// Per cell: inputs facilities could not buy since the last price update (DEC-078).
    pub input_bid: Vec<i32>,
    /// Per cell: units of `stock + supply` owned by the node's households, who put their uneaten
    /// home-grown goods there instead of selling them to the traders (economy-flow spec 12.2).
    pub consigned: Vec<i64>,
    /// Per cell: coins the traders' float owes the node's households for consigned units that sold,
    /// paid by `agents.home_surplus` as the float allows.
    pub consigned_owed: Vec<i64>,
    /// Per cell: units buyers wanted a week at its last price step (demand over the turns it
    /// covered); the households' consigned surplus is capped at a few weeks of it (spec 12.2).
    pub weekly_demand: Vec<i32>,
    /// Exact demand at the last price clearing. Statistics consume this on that turn only.
    pub(crate) cleared_demand: Vec<i32>,
}

/// C# `SimulationConfig.TraderOffer(int)`: the price less the traders' spread, truncated to int.
pub fn trader_offer(spread: Fx, price: i32) -> i32 {
    price - spread.mul_int(i64::from(price)) as i32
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
            price: vec![0; cell_count],
            prev_price: vec![0; cell_count],
            stock: vec![0; cell_count],
            supply: vec![0; cell_count],
            demand: vec![0; cell_count],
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

    /// Households put `units` of their own into the cell's supply on consignment: the float pays
    /// nothing now (spec 12.2).
    pub fn consign(&mut self, cell: usize, units: i32) {
        self.supply[cell] = self.supply[cell].wrapping_add(units);
        self.consigned[cell] += i64::from(units);
    }

    /// `units` leave the cell in a sale. Consigned units go first; for each the cell's households are
    /// owed the trader offer at the current price. The buyer's payment is untouched: it goes where it
    /// goes today, so the float, which pays the owed coins later, keeps the spread. Returns how many
    /// of the units were consigned.
    pub fn sell_out(&mut self, cell: usize, units: i64, spread: Fx) -> i64 {
        let taken = units.min(self.consigned[cell]).max(0);
        if taken > 0 {
            self.consigned[cell] -= taken;
            let offer = i64::from(trader_offer(spread, self.price[cell]).max(0));
            self.consigned_owed[cell] += taken * offer;
        }
        taken
    }

    /// `units` of the cell's pool (`stock + supply`) spoil, never more than it holds. Consigned and
    /// traders' units go in proportion: the consigned share loses `floor(units * consigned / pool)`,
    /// the traders' share the rest. Nobody is paid for spoiled units. The stock goes first, then the
    /// supply. Returns the consigned units lost.
    pub fn spoil(&mut self, cell: usize, units: i64) -> i64 {
        let pool = i64::from(self.stock[cell]) + i64::from(self.supply[cell]);
        let lost = units.clamp(0, pool.max(0));
        if lost == 0 {
            return 0;
        }
        let share = (i128::from(lost) * i128::from(self.consigned[cell]) / i128::from(pool)) as i64;
        let share = share.min(self.consigned[cell]);
        self.consigned[cell] -= share;
        let from_stock = lost.min(i64::from(self.stock[cell]));
        self.stock[cell] -= from_stock as i32;
        self.supply[cell] -= (lost - from_stock) as i32;
        share
    }
}

impl Component for MarketStore {
    fn key(&self) -> &'static str {
        "economy.markets"
    }

    fn version(&self) -> i32 {
        4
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
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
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
