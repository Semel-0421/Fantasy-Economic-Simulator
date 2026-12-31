//! The player's lot on the request board (economy-flow spec 6.6). The player takes a lot like a
//! merchant group does, under the holder id `PLAYER_GROUP`, and delivers by standing at the
//! poster's node with the goods in the cart: the weekly step hands them over automatically.
use super::{
    lots::Lot, request_id, settle, PlayerRequestSettled, PlayerRequestStatus, Request, RequestBoard,
};
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::player::PlayerState;
use crate::agents::splendour::count_homes;
use crate::context::Services;
use crate::stats::{record_goods, Account, GoodsRecord, TransferKind};
use crate::world::WorldState;

/// The holder id of the player's lot (merchant groups count up from 0).
pub const PLAYER_GROUP: i32 = -1;

impl RequestBoard {
    /// The lot the player holds, if any.
    pub fn player_lot(&self) -> Option<&Lot> {
        self.lot_of(PLAYER_GROUP)
    }
}

/// The player's lot while the player stands with it at the poster's node before the deadline.
fn lot_at_poster(world: &WorldState, turn: i32) -> Option<(Lot, Request)> {
    let board = world.get::<RequestBoard>();
    let lot = *board.player_lot()?;
    let q = *board.get(lot.request)?;
    let p = world.get::<PlayerState>();
    let there = !p.is_travelling() && p.node == q.node && turn < q.deadline;
    there.then_some((lot, q))
}

/// Why the player's lot is not handed over although the player stands at its poster's node.
pub fn refusal(world: &WorldState, turn: i32) -> Option<&'static str> {
    let (lot, q) = lot_at_poster(world, turn)?;
    let cargo = world.get::<CargoTable>().probed(world.probe());
    let short = |units: i32| i64::from(units) < lot.units;
    if short(cargo.owned_quantity(PLAYER_CART, q.good)) {
        Some("The cart does not hold the whole lot.")
    } else if short(cargo.filling_quantity(PLAYER_CART, q.good)) {
        Some("Goods bought where they were on order do not fill a request.")
    } else {
        None
    }
}

/// Delivers the player's lot when the player stands at the poster's node before the deadline with
/// the whole lot in the cart (`refusal`): the poster takes the goods, the escrow pays the player, less
/// the luxury tax, and the bond comes back. A poster that cannot take the goods (a full store) leaves the lot standing.
pub fn deliver_player_lot(
    world: &mut WorldState,
    services: &Services,
    turn: i32,
) -> Option<PlayerRequestSettled> {
    let (lot, q) = lot_at_poster(world, turn)?;
    if refusal(world, turn).is_some() {
        return None;
    }
    let mut sold = Vec::new();
    let delivery = settle::deliver_lots(world, lot.request, lot.units, |world, units| {
        let cargo = world.get_mut::<CargoTable>();
        sold = cargo.take_filling(PLAYER_CART, q.good, units as i32);
        let parts = sold.iter().map(|lot| (i64::from(lot.units), lot.mark));
        parts.collect()
    });
    if delivery.units == 0 {
        return None;
    }
    let currency = lot.source.max(0);
    let player = Account::Player(currency);
    let board = world.get_mut::<RequestBoard>();
    let (back, forfeited) = board
        .end_lot(PLAYER_GROUP, delivery.units, 0)
        .map_or((0, 0), |end| (end.back, end.forfeit));
    let value = settle::pay_seller(world, services, &q, player, delivery.coins);
    settle::pay_detached(
        world,
        Account::request_pending(q.node),
        player,
        back,
        TransferKind::Withdraw,
    );
    let buyer = settle::poster_account(world, q.poster, q.payer);
    record_goods(
        world,
        GoodsRecord {
            seller: player,
            buyer,
            good: q.good,
            qty: delivery.units,
            value,
            turn,
        },
    );
    for lot in &sold {
        let bought = (q.good, i64::from(lot.units));
        count_homes(world, &services.database, buyer, bought, lot.mark);
    }
    if delivery.coins > 0 {
        world
            .journal
            .note_player_sale_costs(sold.into_iter().map(|lot| {
                let basis = lot
                    .basis_currency
                    .zip(lot.basis.and_then(|basis| basis.book_cost()));
                (i64::from(lot.units), basis)
            }));
    }
    Some(PlayerRequestSettled {
        request: request_id(q.poster, q.good),
        node: q.node,
        good: q.good,
        currency,
        units: delivery.units,
        gross: delivery.coins,
        tax: delivery.coins - value,
        returned: back,
        forfeited,
        turn,
        status: PlayerRequestStatus::Delivered,
    })
}
