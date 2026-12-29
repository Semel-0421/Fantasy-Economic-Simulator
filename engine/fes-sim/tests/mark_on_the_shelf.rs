//! Goods bought where they were on order fill no request, also after they stood on a shelf. The
//! shelf keeps the mark they came with, whatever is on order at its place.
use crate::requests_player as player;
use crate::requests_reward::{buy, deliver, in_cart, lot_scene, neighbours, want, why};

use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::requests::RequestBoard;
use fes_sim::{CommandResult, PlayerCommand};

const UNITS: i32 = player::UNITS as i32;
const REFUSED: &str = "Goods bought where they were on order do not fill a request.";

fn now(s: &mut player::Scene, node: i32, command: PlayerCommand) {
    s.sim.context_mut().world.get_mut::<PlayerState>().node = node;
    let command = command.into_command();
    assert_eq!(command.validate(s.sim.context()), CommandResult::Ok);
    command.apply(s.sim.context_mut());
    s.sim.context_mut().world.get_mut::<PlayerState>().node = s.node;
}

fn consign(s: &mut player::Scene, node: i32, quantity: i32) {
    let good = s.good;
    now(s, node, PlayerCommand::ConsignGoods { good, quantity });
}

fn take_back(s: &mut player::Scene, node: i32, quantity: i32) {
    let good = s.good;
    now(
        s,
        node,
        PlayerCommand::WithdrawConsignment { good, quantity },
    );
}

fn on_order_at(s: &player::Scene, node: i32) -> bool {
    let board = s.sim.world().get::<RequestBoard>();
    board.on_order(node, s.good)
}

fn marked(s: &player::Scene) -> i32 {
    let cargo = s.sim.world().get::<CargoTable>();
    cargo.on_order_quantity(PLAYER_CART, s.good)
}

#[test]
fn marked_goods_taken_back_where_nobody_orders_them_fill_nothing() {
    let (mut s, hungry) = lot_scene(0);
    let quiet = neighbours(&s.sim, s.node, s.good)[1];
    want(&mut s.sim, hungry, s.good);
    buy(&mut s, hungry, UNITS);
    assert!(!on_order_at(&s, quiet));
    consign(&mut s, quiet, UNITS);
    assert_eq!(in_cart(&s), 0);
    take_back(&mut s, quiet, UNITS);
    assert_eq!((in_cart(&s), marked(&s)), (UNITS, UNITS));
    deliver(&mut s);
    assert_eq!((in_cart(&s), why(&s)), (UNITS, Some(REFUSED)));
}

#[test]
fn unmarked_goods_taken_back_where_they_are_on_order_still_fill() {
    let (mut s, quiet) = lot_scene(0);
    let home = s.node;
    buy(&mut s, quiet, UNITS);
    assert!(on_order_at(&s, home));
    consign(&mut s, home, UNITS);
    take_back(&mut s, home, UNITS);
    assert_eq!((in_cart(&s), marked(&s), why(&s)), (UNITS, 0, None));
    deliver(&mut s);
    assert_eq!(in_cart(&s), 0, "delivered");
}

#[test]
fn a_mixed_shelf_gives_back_as_many_of_each_as_it_took() {
    let (mut s, away) = lot_scene(0);
    buy(&mut s, away, 5);
    want(&mut s.sim, away, s.good);
    buy(&mut s, away, 3);
    for node in [s.node, away] {
        consign(&mut s, node, 8);
        take_back(&mut s, node, 6);
        assert_eq!((in_cart(&s), marked(&s)), (6, 1), "the earliest first");
        take_back(&mut s, node, 2);
        assert_eq!((in_cart(&s), marked(&s)), (8, 3));
    }
}
