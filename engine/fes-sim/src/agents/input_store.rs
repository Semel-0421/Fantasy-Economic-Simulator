//! `agents.input_store`: what each facility holds of its recipe's inputs and aids, so it does not
//! starve between market deliveries (economy-flow spec 6.8, 6.9). It never spoils. Rows follow the
//! facility index, so an owner change, seizure or closing leaves the store with the facility.
use super::facilities::FacilityTable;
use super::production::lines::find_nearest_market;
use crate::economy::markets::InventoryBasis;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{
    Component, EditLog, EditUndo, NodeTable, PartialUndo, RollbackRegion, SettlementEdits,
    WorldState,
};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::GoodId;
use fes_data::database::GameDatabase;

/// One good held by one facility, with the most it may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub good: i32,
    pub qty: i64,
    pub cap: i64,
    lots: Vec<InputLot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputLot {
    pub units: i64,
    pub basis: Option<InventoryBasis>,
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

    /// The most the facility may hold of `good` (0 when it has no slot).
    pub fn cap(&self, facility: usize, good: i32) -> i64 {
        self.slots(facility)
            .iter()
            .find(|s| s.good == good)
            .map_or(0, |s| s.cap)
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
        let slot = self.slot_mut(facility, good);
        let room = (slot.cap - slot.qty).max(0);
        let put = qty.max(0).min(room);
        if put > 0 {
            assert!(basis.is_none_or(InventoryBasis::is_valid));
            let basis = basis.map(|cost| cost.allocate_quantity(put, qty));
            if let Some(last) = slot
                .lots
                .last_mut()
                .filter(|last| last.basis.is_none() && basis.is_none())
            {
                last.units += put;
            } else {
                slot.lots.push(InputLot { units: put, basis });
            }
            slot.qty += put;
        }
        qty.max(0) - put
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
            lots.push(InputLot { units, basis });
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

    /// What a new world holds: `start_store_weeks` of every input and aid of every facility's
    /// recipe at level 1, under a cap of `store_cap_weeks`.
    pub fn at_start(facilities: &FacilityTable, db: &GameDatabase) -> Self {
        let weeks = i64::from(db.config.request_start_store_weeks);
        let cap_weeks = i64::from(db.config.request_store_cap_weeks);
        let mut store = Self::default();
        for f in 0..facilities.count() {
            let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
            for line in recipe.inputs.iter().chain(recipe.aids.iter()) {
                let need = i64::from(line.quantity);
                store.set_cap(f, line.good.0, need * cap_weeks);
                store.add(f, line.good.0, need * weeks);
            }
        }
        store
    }
}

impl Component for InputStore {
    fn key(&self) -> &'static str {
        "agents.input_store"
    }

    fn version(&self) -> i32 {
        2
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.rows.len() as i32);
        for row in &self.rows {
            let _ = w.write_i32(row.len() as i32);
            for s in row {
                let _ = w.write_i32(s.good);
                let _ = w.write_i64(s.qty);
                let _ = w.write_i64(s.cap);
                let _ = w.write_i32(s.lots.len() as i32);
                for lot in &s.lots {
                    let _ = w.write_i64(lot.units);
                    InventoryBasis::write(lot.basis, w);
                }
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
                let good = r.read_i32()?;
                let qty = r.read_i64()?;
                let cap = r.read_i64()?;
                if qty < 0 || cap < 0 {
                    return Err(IoError::InvalidLength);
                }
                let mut lots = Vec::new();
                if version >= 2 {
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
                        lots.push(InputLot {
                            units,
                            basis: InventoryBasis::read(r)?,
                        });
                    }
                    if left != 0 {
                        return Err(IoError::InvalidLength);
                    }
                } else if qty > 0 {
                    lots.push(InputLot {
                        units: qty,
                        basis: None,
                    });
                }
                row.push(Slot {
                    good,
                    qty,
                    cap,
                    lots,
                });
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
    let node = facilities.node[f];
    let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
    let used: Vec<i32> = recipe
        .inputs
        .iter()
        .chain(recipe.aids.iter())
        .map(|l| l.good.base_index())
        .collect();
    let unused: Vec<i32> = world
        .get::<InputStore>()
        .slots(f)
        .iter()
        .map(|s| s.good)
        .filter(|&g| !used.contains(&GoodId(g).base_index()))
        .collect();
    for good in unused {
        let found = find_nearest_market(nodes, world.get::<MarketStore>(), node, good);
        let Some((market, cell)) = found else {
            continue; // no market for the good: it stays with the facility
        };
        if nodes.continent[market] != nodes.continent[node as usize] {
            continue;
        }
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
        }
    }
}
