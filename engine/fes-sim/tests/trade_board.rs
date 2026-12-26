//! `views::trade_board` (V44 Plan A Task 7): the board promises what the commands then do.
use crate::common;

use common::trade_market::{bank_market, market, Market};
use fes_sim::agents::groups::{GroupTable, KIND_WHOLESALER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::ReceiptBook;
use fes_sim::agents::PolicyState;
use fes_sim::views::{trade_board, TradeBoard};
use fes_sim::{PlayerCommand, RejectCode};
use std::collections::BTreeMap;

fn board(m: &Market) -> TradeBoard {
    trade_board(&m.sim, m.good, false).unwrap()
}

#[test]
fn board_matches_buy_fill() {
    // The shelf, the purse and the cart each set the limit once.
    for (shelf, coins) in [
        (0, 1_000_000),
        (4, 1_000_000),
        (10, 3_500),
        (10, 500),
        (60_000, 1_000_000_000),
    ] {
        let mut m = market(shelf, 0);
        let player = m.sim.context_mut().world.get_mut::<PlayerState>();
        player.coins.fill(coins);
        let board = board(&m);
        assert_eq!((board.price, board.stock), (1_000, shelf));
        let good = m.good;
        let bought = m.now(PlayerCommand::BuyGoods {
            good,
            quantity: i32::MAX,
            pay_from_deposit: false,
        });
        assert_eq!(board.buy_limit, bought.as_ref().err().copied());
        let filled = bought.map_or(0, |_| m.in_cart());
        assert_eq!(board.buy_max, filled, "{shelf} units, {coins} coins");
    }
}

#[test]
fn board_counts_the_deposit_only_when_asked() {
    let mut m = bank_market(3_000, 0);
    assert_eq!(board(&m).buy_limit, Some(RejectCode::NoFunds));
    let with_deposit = trade_board(&m.sim, m.good, true).unwrap();
    assert_eq!((with_deposit.buy_max, with_deposit.buy_limit), (3, None));
    m.buy_from_deposit(2).unwrap();
    let left = trade_board(&m.sim, m.good, true).unwrap();
    assert_eq!(left.buy_max, 1, "the open purchase reserves its part");
}

/// The board's tiers against a sale of everything.
fn assert_sells_as_shown(mut m: Market) -> TradeBoard {
    let board = board(&m);
    let sold = m.sell(i32::MAX);
    assert_eq!(
        board.sell_limit.as_ref().map(|reason| reason.code),
        sold.err()
    );
    assert_eq!(board.saleable, sold.unwrap_or(0));
    let mut fills = BTreeMap::new();
    if sold.is_ok() {
        let book = m.sim.world().get::<ReceiptBook>();
        for fill in &book.all().last().unwrap().fills {
            *fills.entry(fill.unit_price).or_insert(0) += fill.units;
        }
    }
    let fills: Vec<(i32, i32)> = fills.into_iter().rev().collect();
    assert_eq!(board.bids, fills);
    board
}

#[test]
fn board_matches_sell_fill() {
    let none = assert_sells_as_shown(market(0, 0));
    assert_eq!(none.sell_limit.unwrap().code, RejectCode::NoStock);
    let full_shelf = assert_sells_as_shown(market(2_000, 3));
    assert_eq!(full_shelf.sell_limit.unwrap().code, RejectCode::NoDemand);
    assert_eq!(assert_sells_as_shown(market(0, 3)).saleable, 3);
    let partial = assert_sells_as_shown(market(0, 2_000));
    assert!((1..2_000).contains(&partial.saleable));
    // A buyer is there, but the sale itself is refused.
    let mut unlicensed = market(0, 3);
    let policy = unlicensed.sim.context_mut().world.get_mut::<PolicyState>();
    policy.licensed.fill(1);
    let refused = assert_sells_as_shown(unlicensed);
    assert_eq!(refused.sell_limit.unwrap().code, RejectCode::NoLicence);
}

#[test]
fn board_sums_bidders_into_price_tiers() {
    // Two dealers with 1,000 coins each: both pay 900 for a unit and 100 for another.
    let mut m = market(0, 2_000);
    let groups = m.sim.context_mut().world.get_mut::<GroupTable>();
    for g in 0..groups.count() {
        if groups.kind[g] == KIND_WHOLESALER && groups.node[g] == m.node {
            groups.cash[g] = 1_000;
        }
    }
    let board = assert_sells_as_shown(m);
    assert_eq!(board.bids, [(900, 2), (100, 2)]);
}

#[test]
fn cancellable_lists_open_receipts_with_refund() {
    let mut m = market(10, 2);
    let (a, b) = (m.buy(3), m.buy(4));
    let shown = board(&m);
    assert_eq!(shown.cancellable, [(a, 3, 3_000), (b, 4, 4_000)]);
    assert!(shown.week_open);
    let coins = m.coins();
    m.now(PlayerCommand::CancelPurchase { receipt: a }).unwrap();
    assert_eq!(m.coins() - coins, 3_000);
    assert_eq!(board(&m).cancellable, [(b, 4, 4_000)]);
    m.consign(6);
    assert_eq!(board(&m).cancellable, [], "four of them are on the shelf");
    m.withdraw(6);
    m.step();
    let after = board(&m);
    assert_eq!(after.cancellable, []);
    assert!(!after.week_open);
}

#[test]
fn open_units_not_saleable() {
    let mut m = market(10, 2);
    m.buy(3);
    let mixed = board(&m);
    assert_eq!((mixed.cart_ordinary, mixed.saleable), (2, 2));
    m.sell(2).unwrap();
    let bought = board(&m);
    assert_eq!((bought.cart_ordinary, bought.saleable), (0, 0));
    assert_eq!(bought.bids, []);
    assert_eq!(bought.sell_limit.unwrap().code, RejectCode::CancelInstead);
}

#[test]
fn board_is_read_only() {
    let mut m = bank_market(3_000, 0);
    m.buy_from_deposit(2).unwrap();
    let before = m.sim.save();
    for pay_from_deposit in [false, true] {
        trade_board(&m.sim, m.good, pay_from_deposit).unwrap();
    }
    assert!(trade_board(&m.sim, -1, false).is_err());
    assert_eq!(m.sim.save(), before);
}

#[test]
fn board_leaks_no_bidder() {
    let mut m = market(0, 2_000);
    let before = board(&m);
    let groups = m.sim.context_mut().world.get_mut::<GroupTable>();
    for g in 0..groups.count() {
        if groups.node[g] == m.node && groups.cash[g] > 0 {
            groups.cash[g] += 1_234_500;
        }
    }
    let after = board(&m);
    assert_eq!(
        after, before,
        "a richer dealer that needs no more looks the same"
    );
    let text = format!("{after:?}");
    assert!(!text.contains("Group") && !text.contains("Account"));
}
