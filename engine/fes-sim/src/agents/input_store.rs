//! `agents.input_store`: what each facility holds of its recipe's inputs and aids, so it does not
//! starve between market deliveries (economy-flow spec 6.8, 6.9). It never spoils. Rows follow the
//! facility index, so an owner change, seizure or closing leaves the store with the facility.
use super::facilities::FacilityTable;
use super::production::lines::find_nearest_market;
use super::purses::PurseState;
use crate::economy::MarketStore;
use crate::stats::{record_goods, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{Component, NodeTable, WorldState};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::GoodId;
use fes_data::database::GameDatabase;

/// One good held by one facility, with the most it may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub good: i32,
    pub qty: i64,
    pub cap: i64,
}

/// Per facility, the goods it holds (grade is part of the good id), in first-seen order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputStore {
    rows: Vec<Vec<Slot>>,
}

impl InputStore {
    /// The slots of a facility.
    pub fn slots(&self, facility: usize) -> &[Slot] {
        self.rows.get(facility).map_or(&[], Vec::as_slice)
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
        let slot = self.slot_mut(facility, good);
        let room = (slot.cap - slot.qty).max(0);
        let put = qty.max(0).min(room);
        slot.qty += put;
        qty.max(0) - put
    }

    /// Takes up to `qty` out of the store; returns what was taken.
    pub fn take(&mut self, facility: usize, good: i32, qty: i64) -> i64 {
        if self.held(facility, good) == 0 {
            return 0;
        }
        let slot = self.slot_mut(facility, good);
        let taken = qty.max(0).min(slot.qty);
        slot.qty -= taken;
        taken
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
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.rows.len() as i32);
        for row in &self.rows {
            let _ = w.write_i32(row.len() as i32);
            for s in row {
                let _ = w.write_i32(s.good);
                let _ = w.write_i64(s.qty);
                let _ = w.write_i64(s.cap);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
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
                row.push(Slot {
                    good: r.read_i32()?,
                    qty: r.read_i64()?,
                    cap: r.read_i64()?,
                });
            }
            self.rows.push(row);
        }
        Ok(())
    }
}

/// A facility changed its use: the store of goods the new recipe does not use is sold to its market
/// at the trader offer, as far as the traders' float pays; what is not sold stays with the facility.
pub fn sell_unused_store(world: &mut WorldState, db: &GameDatabase, nodes: &NodeTable, f: usize) {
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
        let held = world.get::<InputStore>().held(f, good);
        let found = find_nearest_market(nodes, world.get::<MarketStore>(), node, good);
        let Some((_, cell)) = found else {
            continue; // no market for the good: it stays with the facility
        };
        if held == 0 {
            continue;
        }
        let price = world.get::<MarketStore>().price[cell];
        let offer = price - db.config.trader_spread.mul_int(i64::from(price)) as i32;
        let purse = world.get::<PurseState>().node_float[node as usize] as usize;
        let mut sold = held;
        if offer > 0 {
            sold = sold.min(world.get::<PurseState>().float[purse].max(0) / i64::from(offer));
        }
        if sold == 0 {
            continue; // the traders cannot pay: it stays with the facility
        }
        world.get_mut::<InputStore>().take(f, good, sold);
        let supply = &mut world.get_mut::<MarketStore>().supply[cell];
        *supply = MarketStore::clamp_to_non_negative_int(i64::from(*supply) + sold);
        let seller = Account::Facility(f as i32);
        let buyer = Account::Float(purse as i32);
        let value = transfer(
            world,
            buyer,
            seller,
            sold * i64::from(offer),
            TransferKind::Purchase,
        );
        let turn = world.get::<SimClock>().turn;
        record_goods(
            world,
            GoodsRecord {
                seller,
                buyer,
                good,
                qty: sold,
                value,
                turn,
            },
        );
    }
}
