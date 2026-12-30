//! What the tests of protected names do to a world by hand, and what they read of the seals in it.
use crate::agents::cargo::{CargoLot, CargoTable};
use crate::agents::input_store::{InputLot, InputStore};
use crate::agents::regional_guilds::books::GuildBooks;
use crate::agents::regional_guilds::names::{review_names, Name};
use crate::context::SimContext;
use crate::economy::markets::{InventoryBasis, LotMark};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::WorldState;
use fes_core::GoodId;

/// Units of a lot and the seal on them.
pub type Units = (i32, Option<LotMark>);

/// Holds the yearly review of the names.
pub fn review(ctx: &mut SimContext) {
    review_names(ctx);
}

/// Gives a guild a name for a base good since the first week; its row.
pub fn grant(world: &mut WorldState, (region, guild): (i32, i32), good: i32) -> u16 {
    let names = &mut world.get_mut::<GuildBooks>().names;
    names.push(Name {
        region,
        good,
        guild,
        since: 0,
        weak_years: 0,
        lost: -1,
    });
    (names.len() - 1) as u16
}

/// Notes units of a merchant, or of a venture, that came from one market to another in `turn`.
pub fn deliver(world: &mut WorldState, turn: i32, way: (i32, i32), goods: (GoodId, i64)) {
    let (good, units) = goods;
    world
        .merchant_freight
        .record(turn, way.0, way.1, good.0, units);
}

fn bought(units: i32, price: i64) -> InventoryBasis {
    InventoryBasis {
        book: i64::from(units) * price,
        group: None,
        tax: None,
    }
}

/// Puts units bought at `price` on a shelf.
pub fn shelve(
    world: &mut WorldState,
    cell: usize,
    owner: Account,
    (units, mark): Units,
    price: i64,
) {
    let lot = CargoLot::new(units, Some(bought(units, price))).sealed(mark);
    let markets = world.get_mut::<MarketStore>();
    assert!(markets.consign_cargo(cell, owner, lot));
}

/// Puts units bought at `price` into a cart, a hold or a warehouse.
pub fn load(world: &mut WorldState, (holder, good): (i32, i32), (units, mark): Units, price: i64) {
    let lot = CargoLot::new(units, Some(bought(units, price))).sealed(mark);
    world.get_mut::<CargoTable>().add_lot(holder, good, lot);
}

/// Puts units into the store of a workshop, from its own region or not.
pub fn store(world: &mut WorldState, facility: usize, good: i32, (units, regional): (i64, bool)) {
    let lot = InputLot {
        regional,
        ..InputLot::new(units, None)
    };
    let store = world.get_mut::<InputStore>();
    store.set_cap(facility, good, store.held(facility, good) + units);
    assert_eq!(store.add_lot(facility, good, lot), 0, "room in the store");
}

/// The lots of a shelf in the order they came.
pub fn shelf(world: &WorldState, cell: usize) -> Vec<(Account, Units)> {
    let lots = world.get::<MarketStore>().titled_lots();
    let here = lots.filter(|&(at, _)| at == cell);
    here.map(|(_, lot)| (lot.owner, (lot.units, lot.mark)))
        .collect()
}

/// The units of a good that a holder has, by lot.
pub fn held(world: &WorldState, holder: i32, good: i32) -> Vec<Units> {
    let lots = world.get::<CargoTable>().basis_lots();
    let own = lots.filter(|&(by, held, _)| (by, held) == (holder, good));
    own.map(|(.., lot)| (lot.units, lot.mark)).collect()
}
