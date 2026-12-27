//! Physical balance of fine metal outside coins (Y5), in thousandths.
use super::coinage::Coinage;
use super::treasure::{metal_content, Treasure};
use super::MarketStore;
use crate::agents::merchants::exits::estate::estate_goods;
use crate::agents::{CargoTable, FacilityTable, InputStore, RequestBoard, VentureTable};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

/// Per metal, fine thousandths since world start. The metal outside coins is start + dug + made
/// - (worked_in - pieces_out) - melt_loss - other_out - what was struck.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetalFlows {
    pub start: [i64; 2],
    pub dug: [i64; 2],
    /// By transmutation.
    pub made: [i64; 2],
    pub worked_in: [i64; 2],
    pub pieces_out: [i64; 2],
    pub melt_loss: [i64; 2],
    pub other_out: [i64; 2],
}

pub fn set_up_metal_flows(world: &mut WorldState, _: &SimulationConfig, _: u64) {
    let start = std::array::from_fn(|metal| fine_outside_coins(world, metal));
    world.get_mut::<MetalFlows>().start = start;
}

/// Units of any good that left the world; only coin metal is counted.
pub(crate) fn destroy(world: &mut WorldState, good: i32, units: i64) {
    if let Some((metal, fine)) = metal_content(world, good) {
        world.get_mut::<MetalFlows>().other_out[metal] += units * fine;
    }
}

pub fn fine_outside_coins(world: &WorldState, metal: usize) -> i64 {
    let coins = world.get::<Coinage>();
    let mut total =
        1000 * coins.bullion[metal].iter().sum::<i64>() + coins.carry[metal].iter().sum::<i64>();
    let mut count = |good, units: i64| {
        if let Some((_, fine)) = metal_content(world, good).filter(|&(m, _)| m == metal) {
            total += fine * units;
        }
    };
    // Storage fees and offered bullion refer to these same titled lots.
    let market = world.get::<MarketStore>();
    for (cell, lot) in market.titled_lots() {
        count(market.cell_good[cell], i64::from(lot.units));
    }
    let inputs = world.get::<InputStore>();
    for facility in 0..world.get::<FacilityTable>().count() {
        for slot in inputs.slots(facility) {
            count(slot.good, slot.qty);
        }
    }
    // Includes warehouses, open purchase fills in the cart, and goods in carrier custody.
    for (_, good, lot) in world.get::<CargoTable>().basis_lots() {
        count(good, i64::from(lot.units));
    }
    for (_, _, good, lot) in estate_goods(world) {
        count(good, i64::from(lot.units));
    }
    for flight in world.get::<RequestBoard>().flights() {
        count(flight.good, flight.qty);
    }
    let ships = world.get::<VentureTable>();
    for (&good, &units) in ships.good.iter().zip(&ships.units) {
        count(good, i64::from(units));
    }
    let t = world.get::<Treasure>();
    for stock in [&t.household, &t.noble, &t.crown, &t.state] {
        for (&item, &units) in t.items.iter().cycle().zip(stock) {
            count(item, units);
        }
    }
    total
}

impl Component for MetalFlows {
    fn key(&self) -> &'static str {
        "economy.metal_flows"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for pair in [
            self.start,
            self.dug,
            self.made,
            self.worked_in,
            self.pieces_out,
            self.melt_loss,
            self.other_out,
        ] {
            for amount in pair {
                let _ = w.write_i64(amount);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != self.version() {
            return Err(IoError::InvalidLength);
        }
        let mut pair = || -> Result<_, IoError> {
            let amounts = [r.read_i64()?, r.read_i64()?];
            if amounts.iter().any(|&v| v < 0) {
                return Err(IoError::InvalidLength);
            }
            Ok(amounts)
        };
        let saved = Self {
            start: pair()?,
            dug: pair()?,
            made: pair()?,
            worked_in: pair()?,
            pieces_out: pair()?,
            melt_loss: pair()?,
            other_out: pair()?,
        };
        if (0..2).any(|m| saved.pieces_out[m] > saved.worked_in[m]) {
            return Err(IoError::InvalidLength);
        }
        *self = saved;
        Ok(())
    }
}
