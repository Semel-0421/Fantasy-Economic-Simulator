//! `agents.input_store`: what each facility holds of its recipe's inputs and aids, so it does not
//! starve between market deliveries (economy-flow spec 6.8, 6.9). It spoils by
//! `seasons::spoilage`. Rows follow the
//! facility index, so an owner change, seizure or closing leaves the store with the facility.
use super::facilities::FacilityTable;
use super::production::lines::{find_nearest_market, input_grades};
use super::production::seed::is_seed;
use crate::economy::markets::{unseal, InventoryBasis, LotMark, SEALED};
use crate::economy::MarketStore;
use crate::seasons::spoilage::store_weeks;
use crate::stats::Account;
use crate::world::{
    Component, EditLog, EditUndo, NodeTable, PartialUndo, RollbackRegion, SettlementEdits,
    WorldState,
};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::GoodId;
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeDef;

/// One good held by one facility, with the most it may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub good: i32,
    pub qty: i64,
    pub cap: i64,
    lots: Vec<InputLot>,
}

impl Slot {
    /// Puts `put` units of the lot and their proportional cost into the slot.
    fn put(&mut self, put: i64, lot: InputLot) {
        if put <= 0 {
            return;
        }
        assert!(lot.basis.is_none_or(InventoryBasis::is_valid));
        let cost = lot.basis;
        let part = InputLot {
            units: put,
            basis: cost.map(|cost| cost.allocate_quantity(put, lot.units)),
            ..lot
        };
        match self.lots.last_mut().filter(|last| last.takes(&part)) {
            Some(last) => last.units += put,
            None => self.lots.push(part),
        }
        self.qty += put;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputLot {
    pub units: i64,
    pub basis: Option<InventoryBasis>,
    /// Bought from a workshop of the holder's own region, or made by the holder (regional guilds
    /// design 8.4, PN4). Households and dealers prove no origin.
    pub regional: bool,
    pub mark: Option<LotMark>,
}

impl InputLot {
    /// Units of no proven origin.
    pub fn new(units: i64, basis: Option<InventoryBasis>) -> Self {
        Self {
            units,
            basis,
            regional: false,
            mark: None,
        }
    }

    /// Whether the units of `other` join this lot: neither has a cost to keep apart.
    fn takes(&self, other: &Self) -> bool {
        let alike = (self.regional, self.mark) == (other.regional, other.mark);
        alike && self.basis.is_none() && other.basis.is_none()
    }
}

/// Per facility, the goods it holds (grade is part of the good id), in first-seen order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputStore {
    rows: Vec<Vec<Slot>>,
    /// The lot bases a closing settlement replaced.
    basis_log: BasisLog,
}

/// A lot by its facility, its slot there and its position in the slot.
type LotPlace = (usize, usize, usize);
type BasisLog = EditLog<LotPlace, Option<InventoryBasis>>;

impl SettlementEdits for InputStore {
    type Place = LotPlace;
    type Value = Option<InventoryBasis>;

    fn edit_log(&self) -> &BasisLog {
        &self.basis_log
    }

    fn edit_log_mut(&mut self) -> &mut BasisLog {
        &mut self.basis_log
    }

    fn edited_mut(&mut self, (facility, slot, lot): LotPlace) -> &mut Option<InventoryBasis> {
        &mut self.rows[facility][slot].lots[lot].basis
    }
}

impl InputStore {
    /// The slots of a facility.
    pub fn slots(&self, facility: usize) -> &[Slot] {
        self.rows.get(facility).map_or(&[], Vec::as_slice)
    }

    pub fn lots(&self, facility: usize, good: i32) -> &[InputLot] {
        self.slots(facility)
            .iter()
            .find(|s| s.good == good)
            .map_or(&[], |slot| slot.lots.as_slice())
    }

    /// Whether the facility holds a lot with a recorded basis, or any lot when `unvalued` counts.
    pub(crate) fn holds_basis(&self, facility: usize, unvalued: bool) -> bool {
        let mut lots = self.slots(facility).iter().flat_map(|slot| &slot.lots);
        lots.any(|lot| unvalued || lot.basis.is_some())
    }

    pub(crate) fn for_each_basis(
        &mut self,
        facility: usize,
        mut visit: impl FnMut(&mut Option<InventoryBasis>),
    ) {
        let Some(slots) = self.rows.get_mut(facility) else {
            return;
        };
        for (slot, held) in slots.iter_mut().enumerate() {
            for (position, lot) in held.lots.iter_mut().enumerate() {
                let place = (facility, slot, position);
                self.basis_log.edit(place, &mut lot.basis, &mut visit);
            }
        }
    }

    /// Units of `good` the facility holds.
    pub fn held(&self, facility: usize, good: i32) -> i64 {
        self.slots(facility)
            .iter()
            .find(|s| s.good == good)
            .map_or(0, |s| s.qty)
    }

    /// Units the facility holds of `good` and of its other grades.
    pub fn held_in_any_grade(&self, facility: usize, good: i32) -> i64 {
        let grades = input_grades(good);
        grades.iter().map(|&g| self.held(facility, g)).sum()
    }

    /// The most the facility may hold of `good` (0 when it has no slot).
    pub fn cap(&self, facility: usize, good: i32) -> i64 {
        self.slots(facility)
            .iter()
            .find(|s| s.good == good)
            .map_or(0, |s| s.cap)
    }

    /// What still fits under the cap of `line`'s slot, which every grade held counts against:
    /// production takes any of them.
    pub fn room_under(&self, facility: usize, line: i32) -> i64 {
        (self.cap(facility, line) - self.held_in_any_grade(facility, line)).max(0)
    }

    fn slot_mut(&mut self, facility: usize, good: i32) -> &mut Slot {
        if self.rows.len() <= facility {
            self.rows.resize_with(facility + 1, Vec::new);
        }
        let row = &mut self.rows[facility];
        let at = match row.iter().position(|s| s.good == good) {
            Some(at) => at,
            None => {
                row.push(Slot {
                    good,
                    qty: 0,
                    cap: 0,
                    lots: Vec::new(),
                });
                row.len() - 1
            }
        };
        &mut row[at]
    }

    /// Sets what the facility may hold of `good`; what it holds above a lowered cap stays.
    pub fn set_cap(&mut self, facility: usize, good: i32, cap: i64) {
        self.slot_mut(facility, good).cap = cap.max(0);
    }

    /// Puts `qty` into the store; returns what did not fit under the cap.
    pub fn add(&mut self, facility: usize, good: i32, qty: i64) -> i64 {
        self.add_with_basis(facility, good, qty, None)
    }

    /// Puts the fitting units and their proportional cost into the store.
    pub fn add_with_basis(
        &mut self,
        facility: usize,
        good: i32,
        qty: i64,
        basis: Option<InventoryBasis>,
    ) -> i64 {
        self.add_lot(facility, good, InputLot::new(qty, basis))
    }

    /// Puts what fits under the good's own cap into the store; returns the rest.
    pub(crate) fn add_lot(&mut self, facility: usize, good: i32, lot: InputLot) -> i64 {
        let slot = self.slot_mut(facility, good);
        let put = lot.units.max(0).min((slot.cap - slot.qty).max(0));
        slot.put(put, lot);
        lot.units.max(0) - put
    }

    /// `add_with_basis` for `good`, any grade of `line`'s base, as far as `room_under` goes.
    pub fn add_under(
        &mut self,
        facility: usize,
        line: i32,
        good: i32,
        qty: i64,
        basis: Option<InventoryBasis>,
    ) -> i64 {
        self.add_lot_under(facility, (line, good), InputLot::new(qty, basis))
    }

    /// `add_lot` for `good`, any grade of `line`'s base, as far as `room_under` goes.
    pub(crate) fn add_lot_under(
        &mut self,
        facility: usize,
        (line, good): (i32, i32),
        lot: InputLot,
    ) -> i64 {
        let put = lot.units.max(0).min(self.room_under(facility, line));
        self.slot_mut(facility, good).put(put, lot);
        lot.units.max(0) - put
    }

    fn all_lots_mut(&mut self) -> impl Iterator<Item = &mut InputLot> + '_ {
        let slots = self.rows.iter_mut().flatten();
        slots.flat_map(|slot| &mut slot.lots)
    }

    /// Every seal in a store, with the good it is on.
    pub(crate) fn seals(&self) -> impl Iterator<Item = (i32, LotMark)> + '_ {
        self.rows.iter().flatten().flat_map(|slot| {
            let marks = slot.lots.iter().filter_map(|lot| lot.mark);
            marks.map(|mark| (slot.good, mark))
        })
    }

    pub(crate) fn unseal(&mut self, lost: impl Fn(u16) -> bool) {
        self.all_lots_mut()
            .for_each(|lot| unseal(&mut lot.mark, &lost));
    }

    /// Takes up to `qty` out of the store; returns what was taken.
    pub fn take(&mut self, facility: usize, good: i32, qty: i64) -> i64 {
        self.take_with_basis(facility, good, qty)
            .iter()
            .map(|lot| lot.units)
            .sum()
    }

    /// Takes the oldest units and moves their cost with them.
    pub fn take_with_basis(&mut self, facility: usize, good: i32, qty: i64) -> Vec<InputLot> {
        let mut left = qty.max(0).min(self.held(facility, good));
        let mut lots = Vec::new();
        if left == 0 {
            return lots;
        }
        let slot = self.slot_mut(facility, good);
        slot.qty -= left;
        let mut exhausted = 0;
        for lot in &mut slot.lots {
            let units = left.min(lot.units);
            let basis = lot
                .basis
                .map(|cost| cost.allocate_quantity(units, lot.units));
            if let (Some(held), Some(taken)) = (&mut lot.basis, basis) {
                held.subtract(taken);
            }
            lot.units -= units;
            exhausted += usize::from(lot.units == 0);
            lots.push(InputLot {
                units,
                basis,
                ..*lot
            });
            left -= units;
            if left == 0 {
                break;
            }
        }
        slot.lots.drain(..exhausted);
        lots
    }

    /// Removes the slot of `good` and returns what it held.
    pub fn clear(&mut self, facility: usize, good: i32) -> i64 {
        let Some(row) = self.rows.get_mut(facility) else {
            return 0;
        };
        match row.iter().position(|s| s.good == good) {
            Some(at) => row.remove(at).qty,
            None => 0,
        }
    }

    /// What a new world holds: `start_store_weeks` (one week of a perishable) of every input and aid of every facility's
    /// recipe at level 1, under a cap of `store_cap_weeks`; a required input the facility makes
    /// itself (its seed) starts full.
    pub fn at_start(facilities: &FacilityTable, db: &GameDatabase) -> Self {
        let mut store = Self::default();
        for f in 0..facilities.count() {
            store.stock_recipe(f, db, facilities.recipe_of(db, f));
        }
        store
    }

    pub(crate) fn stock_recipe(&mut self, f: usize, db: &GameDatabase, recipe: &RecipeDef) {
        let config = &db.config;
        let cap_weeks = i64::from(config.request_store_cap_weeks);
        // A crop keeps its known cost only if all that grows it has one.
        let seasonal = recipe
            .outputs
            .iter()
            .any(|o| db.is_seasonal(o.good.base_index()));
        let basis = seasonal.then_some(InventoryBasis::FREE);
        let lines = recipe.inputs.iter().map(|l| (l, is_seed(recipe, l)));
        for (line, seed) in lines.chain(recipe.aids.iter().map(|l| (l, false))) {
            let need = i64::from(line.quantity);
            let weeks = store_weeks(db, line.good.0, config.request_start_store_weeks);
            self.set_cap(f, line.good.0, need * cap_weeks);
            let units = need * if seed { cap_weeks } else { i64::from(weeks) };
            self.add_with_basis(f, line.good.0, units, basis);
        }
    }
}

fn write_slot(w: &mut DotNetWriter<Vec<u8>>, s: &Slot) {
    let _ = w.write_i32(s.good);
    let _ = w.write_i64(s.qty);
    let _ = w.write_i64(s.cap);
    let _ = w.write_i32(s.lots.len() as i32);
    for lot in &s.lots {
        let _ = w.write_i64(lot.units);
        InventoryBasis::write(lot.basis, w);
        write_origin((lot.regional, lot.mark), w);
    }
}

/// The bit of a lot whose origin is proven, beside that of its seal.
const REGIONAL: u8 = 1;

/// What is known of where goods come from: whether it is proven, and their seal.
pub(crate) type Origin = (bool, Option<LotMark>);

pub(crate) fn write_origin((regional, mark): Origin, w: &mut DotNetWriter<Vec<u8>>) {
    let regional = if regional { REGIONAL } else { 0 };
    let _ = w.write_u8(regional | LotMark::bit(mark));
    LotMark::write(mark, w);
}

pub(crate) fn read_origin(r: &mut DotNetReader) -> Result<Origin, IoError> {
    let byte = r.read_u8()?;
    if byte & !(REGIONAL | SEALED) != 0 {
        return Err(IoError::InvalidLength);
    }
    Ok((byte & REGIONAL != 0, LotMark::read(byte, r)?))
}

fn read_slot(r: &mut DotNetReader, version: i32) -> Result<Slot, IoError> {
    let good = r.read_i32()?;
    let qty = r.read_i64()?;
    let cap = r.read_i64()?;
    if qty < 0 || cap < 0 {
        return Err(IoError::InvalidLength);
    }
    let mut lots = Vec::new();
    if version >= 2 {
        read_lots(r, version, qty, &mut lots)?;
    } else if qty > 0 {
        lots.push(InputLot::new(qty, None));
    }
    Ok(Slot {
        good,
        qty,
        cap,
        lots,
    })
}

fn read_lots(
    r: &mut DotNetReader,
    version: i32,
    qty: i64,
    lots: &mut Vec<InputLot>,
) -> Result<(), IoError> {
    let count = r.read_i32()?;
    let mut left = qty;
    if count < 0 {
        return Err(IoError::InvalidLength);
    }
    for _ in 0..count {
        let units = r.read_i64()?;
        if units <= 0 || units > left {
            return Err(IoError::InvalidLength);
        }
        left -= units;
        let basis = InventoryBasis::read(r)?;
        let (regional, mark) = if version >= 3 {
            read_origin(r)?
        } else {
            (false, None)
        };
        lots.push(InputLot {
            units,
            basis,
            regional,
            mark,
        });
    }
    if left != 0 {
        return Err(IoError::InvalidLength);
    }
    Ok(())
}

impl Component for InputStore {
    fn key(&self) -> &'static str {
        "agents.input_store"
    }

    fn version(&self) -> i32 {
        3
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.rows.len() as i32);
        for row in &self.rows {
            let _ = w.write_i32(row.len() as i32);
            for s in row {
                write_slot(w, s);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let rows = r.read_i32()?;
        if rows < 0 {
            return Err(IoError::InvalidLength);
        }
        self.rows.clear();
        for _ in 0..rows {
            let slots = r.read_i32()?;
            if slots < 0 {
                return Err(IoError::InvalidLength);
            }
            let mut row = Vec::new();
            for _ in 0..slots {
                row.push(read_slot(r, version)?);
            }
            self.rows.push(row);
        }
        Ok(())
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        EditUndo::begin(self, region)
    }
}

/// List unused inputs under the facility's title. A buyer pays when the goods sell.
pub fn consign_unused_store(
    world: &mut WorldState,
    db: &GameDatabase,
    nodes: &NodeTable,
    f: usize,
) {
    let facilities = world.get::<FacilityTable>();
    let recipe = facilities.recipe_of(db, f);
    let used: Vec<i32> = recipe
        .inputs
        .iter()
        .chain(recipe.aids.iter())
        .map(|l| l.good.base_index())
        .collect();
    consign_store(world, nodes, f, |good| {
        !used.contains(&GoodId(good).base_index())
    });
}

/// The cell of the nearest market for `good`, when it is on the node's continent.
pub(crate) fn local_market(
    nodes: &NodeTable,
    markets: &MarketStore,
    node: i32,
    good: i32,
) -> Option<usize> {
    find_nearest_market(nodes, markets, node, good)
        .filter(|&(market, _)| nodes.continent[market] == nodes.continent[node as usize])
        .map(|(_, cell)| cell)
}

/// List the `chosen` goods of the store under the facility's title, each lot at its cost. Goods
/// without a market or room there stay in the store.
pub(crate) fn consign_store(
    world: &mut WorldState,
    nodes: &NodeTable,
    f: usize,
    chosen: impl Fn(i32) -> bool,
) {
    let node = world.get::<FacilityTable>().node[f];
    let slots = world.get::<InputStore>().slots(f).iter();
    let goods: Vec<i32> = slots.map(|s| s.good).filter(|&g| chosen(g)).collect();
    for good in goods {
        let Some(cell) = local_market(nodes, world.get::<MarketStore>(), node, good) else {
            continue;
        };
        while let Some(first) = world.get::<InputStore>().lots(f, good).first() {
            let room = world.get::<MarketStore>().consign_room(cell);
            if room == 0 {
                break;
            }
            let units = first.units.min(i64::from(room));
            let lot = world
                .get_mut::<InputStore>()
                .take_with_basis(f, good, units)[0];
            let owner = Account::Facility(f as i32);
            let markets = world.get_mut::<MarketStore>();
            match lot.basis {
                Some(basis) => {
                    assert!(markets.consign_owned_with_basis(cell, owner, units as i32, basis))
                }
                None => assert!(markets.consign_owned(cell, owner, units as i32)),
            }
            markets.seal_last(cell, lot.mark);
        }
    }
}

impl Slot {
    fn mark_facilities(&self, f: usize, used: &mut [bool]) {
        let Self {
            good: _,
            qty,
            cap: _,
            lots,
        } = self;

        if *qty > 0 {
            crate::agents::facilities::rows::mark(used, f as i32);
        }
        for InputLot {
            units: _,
            basis: _,
            regional: _,
            mark,
        } in lots
        {
            if let Some(seal) = mark {
                crate::agents::facilities::rows::mark(used, seal.maker);
            }
        }
    }
}

impl InputStore {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self { rows, basis_log: _ } = self;
        for (f, slots) in rows.iter().enumerate() {
            for slot in slots {
                slot.mark_facilities(f, used);
            }
        }
    }
    pub(crate) fn clear_facility(&mut self, f: usize) {
        if let Some(slots) = self.rows.get_mut(f) {
            slots.clear();
        }
    }
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        format!("{:?}", self.rows.get(f).map_or(&[][..], Vec::as_slice))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_data::FileDataSource;

    #[test]
    fn an_aid_of_the_output_good_starts_like_any_aid() {
        let source = FileDataSource::new(fes_core::testing::free_data_dir());
        let db = GameDatabase::load_at_era(&source, 4).unwrap();
        let recipe = db
            .recipes
            .iter()
            .find(|r| {
                r.aids.iter().any(|a| {
                    r.outputs
                        .iter()
                        .any(|o| o.good.base_index() == a.good.base_index())
                })
            })
            .expect("an aid of an output good (toolsmith_e2)");
        let mut store = InputStore::default();
        store.stock_recipe(0, &db, recipe);
        let aid = &recipe.aids[0];
        let weeks = i64::from(db.config.request_start_store_weeks);
        assert_eq!(store.held(0, aid.good.0), weeks * i64::from(aid.quantity));
    }
}
