//! The player's lot on the request board (economy-flow spec 6.6). The player takes a lot like a
//! merchant group does, under the holder id `PLAYER_GROUP`, and delivers by standing at the
//! poster's node with the goods in the cart: the weekly step hands them over automatically.
use super::{lots::Lot, settle, RequestBoard};
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::player::PlayerState;
use crate::world::WorldState;

/// The holder id of the player's lot (merchant groups count up from 0).
pub const PLAYER_GROUP: i32 = -1;

impl RequestBoard {
    /// The lot the player holds, if any.
    pub fn player_lot(&self) -> Option<&Lot> {
        self.lot_of(PLAYER_GROUP)
    }
}

/// Delivers the player's lot when the player stands at the poster's node before the deadline with
/// the whole lot in the cart: the poster takes the goods, the escrow pays the player and the bond
/// comes back. A poster that cannot take the goods (a full store) leaves the lot standing.
pub fn deliver_player_lot(world: &mut WorldState, turn: i32) {
    let Some(lot) = world.get::<RequestBoard>().player_lot().copied() else {
        return;
    };
    let Some(q) = world.get::<RequestBoard>().get(lot.request).copied() else {
        return;
    };
    let p = world.get::<PlayerState>();
    if p.is_travelling() || p.node != q.node || turn >= q.deadline {
        return;
    }
    let have = world.get::<CargoTable>().quantity_of(PLAYER_CART, q.good);
    if i64::from(have) < lot.units {
        return;
    }
    let delivery = settle::deliver_to_poster(world, lot.request, lot.units);
    if delivery.units == 0 {
        return;
    }
    let continent = lot.source.max(0) as usize;
    world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, q.good, -(delivery.units as i32));
    let board = world.get_mut::<RequestBoard>();
    let back = board
        .end_lot(PLAYER_GROUP, delivery.units, 0)
        .map_or(0, |end| end.back);
    world.get_mut::<PlayerState>().coins[continent] += delivery.coins + back;
}
