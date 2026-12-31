//! The input window's money (V44 Plan A, Task 5): an immediate purchase parks the player's funds
//! in its receipt, and `step` pays the counterparties from them before any system runs.
use super::{Escrow, ReceiptBook, ReceiptId, ReceiptRecorder, ReceiptStatus, TradeReceipt};
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::player::PlayerState;
use crate::context::SimContext;
use crate::economy::markets::HeldLien;
use crate::economy::settlement::settle_market_money;
use crate::economy::{MarketOrder, MarketOrderQuote, MarketStore};
use crate::stats::Account;
use crate::world::WorldState;

impl Escrow {
    pub(super) fn parked(&self) -> Option<i64> {
        let deposit = self.deposit.map_or(0, |(_, amount)| amount);
        self.coins
            .iter()
            .try_fold(deposit, |sum, &(_, amount)| sum.checked_add(amount))
    }
}

impl ReceiptBook {
    fn escrows(&self) -> impl Iterator<Item = &Escrow> {
        self.open().filter_map(|receipt| receipt.escrow.as_ref())
    }

    /// The player's money in a custody account that open purchases will draw at the window's close.
    pub fn reserved_deposit(&self, account: Account) -> i64 {
        self.escrows()
            .filter_map(|escrow| escrow.deposit)
            .filter(|&(at, _)| at == account)
            .map(|(_, amount)| amount)
            .sum()
    }

    /// The player's coins of `currency` parked in open purchases.
    pub fn escrowed_coins(&self, currency: i32) -> i64 {
        self.escrows()
            .flat_map(|escrow| &escrow.coins)
            .filter(|&&(of, _)| of == currency)
            .map(|&(_, amount)| amount)
            .sum()
    }
}

pub(crate) fn reserved_deposit(world: &WorldState, account: Account) -> i64 {
    world
        .try_get::<ReceiptBook>()
        .map_or(0, |book| book.reserved_deposit(account))
}

pub(crate) fn escrowed_coins(world: &WorldState, currency: i32) -> i64 {
    world
        .try_get::<ReceiptBook>()
        .map_or(0, |book| book.escrowed_coins(currency))
}

/// Moves the purchase's coins out of the player's purse. The deposit part is only reserved.
pub(crate) fn park(
    ctx: &mut SimContext,
    order: MarketOrder,
    (quote, liens): (MarketOrderQuote, Vec<HeldLien>),
    deposit: Option<(Account, i64)>,
) -> Escrow {
    let currency = quote.buyer_currency;
    assert_eq!(
        currency, quote.market_currency,
        "the player buys in local coin"
    );
    let coins = quote.buyer_debit - deposit.map_or(0, |(_, amount)| amount);
    let purse = ctx.world.get_mut::<PlayerState>();
    assert!(
        (0..=purse.coins[currency as usize]).contains(&coins),
        "the purse covers its part of the purchase"
    );
    purse.coins[currency as usize] -= coins;
    Escrow {
        order,
        quote,
        coins: (coins > 0)
            .then_some((currency, coins))
            .into_iter()
            .collect(),
        deposit,
        liens,
    }
}

/// Returns parked coins to the purse: the player's own money moves, so it is no transfer.
pub(crate) fn return_coins(ctx: &mut SimContext, coins: &[(i32, i64)]) {
    let purse = ctx.world.get_mut::<PlayerState>();
    for &(currency, amount) in coins {
        let held = purse.coins[currency as usize].checked_add(amount);
        purse.coins[currency as usize] = held.expect("cash balance overflow");
    }
}

/// Settles every open purchase in receipt order, as a queued purchase settles.
pub(crate) fn settle_open(ctx: &mut SimContext) {
    let Some(book) = ctx.world.try_get::<ReceiptBook>() else {
        return;
    };
    let open: Vec<ReceiptId> = book
        .open()
        .filter(|receipt| receipt.escrow.is_some())
        .map(|receipt| receipt.id)
        .collect();
    for id in open {
        settle(ctx, id);
    }
}

fn settle(ctx: &mut SimContext, id: ReceiptId) {
    let receipt = ctx.world.get_mut::<ReceiptBook>().receipts.get_mut(&id.0);
    let escrow = receipt
        .and_then(|r| r.escrow.take())
        .expect("an open escrow");
    assert_eq!(
        escrow.parked(),
        Some(escrow.quote.buyer_debit),
        "the escrow pays its purchase exactly"
    );
    let Escrow {
        order,
        quote,
        coins,
        deposit,
        liens,
    } = escrow;
    return_coins(ctx, &coins);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.settle_held(order.cell, &quote.fills);
    markets.sell_held_liens(&liens);
    let recorder = ReceiptRecorder::start(ctx);
    if let Some((account, amount)) = deposit {
        let drawn = crate::commands::trade::draw_deposit(ctx, account, order.buyer, amount);
        assert_eq!(drawn, amount, "the reserved deposit is paid in full");
    }
    // Credits are checked by the journal: a balance above `i64::MAX` panics there.
    settle_market_money(ctx, order, &quote, false);
    let legs = recorder.legs(ctx, quote.market_currency);
    let receipts = &mut ctx.world.get_mut::<ReceiptBook>().receipts;
    let receipt = receipts.get_mut(&id.0).expect("the settled receipt");
    receipt.legs = legs;
    receipt.status = ReceiptStatus::Closed;
}

/// Undoes an open purchase whose units are all in the cart: every lot returns to its own place
/// on the shelf and the parked funds to the player; the deposit reservation ends undrawn.
pub(crate) fn cancel_receipt(ctx: &mut SimContext, id: ReceiptId) -> (TradeReceipt, Escrow) {
    let receipts = &mut ctx.world.get_mut::<ReceiptBook>().receipts;
    let receipt = receipts.get_mut(&id.0).expect("the cancelled receipt");
    let escrow = receipt.escrow.take().expect("an open escrow");
    receipt.status = ReceiptStatus::Cancelled;
    let receipt = receipt.clone();
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.remove_receipt(PLAYER_CART, receipt.good, id);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.restore_held(escrow.order.cell, &escrow.quote.fills, &escrow.liens);
    return_coins(ctx, &escrow.coins);
    (receipt, escrow)
}
