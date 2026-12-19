//! The input window's money (V44 Plan A, Task 5): an immediate purchase parks the player's funds
//! in its receipt, and `step` pays the counterparties from them before any system runs.
use super::{Escrow, ReceiptBook, ReceiptId, ReceiptRecorder, ReceiptStatus, TradeReceipt};
use crate::agents::banks::BankState;
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::player::PlayerState;
use crate::context::SimContext;
use crate::economy::markets::{lot_owner_currency, LotFill};
use crate::economy::settlement::settle_market_money;
use crate::economy::{MarketOrder, MarketOrderQuote, MarketStore};
use crate::error::SimError;
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};

impl Escrow {
    fn parked(&self) -> Option<i64> {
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

    /// Deposit money at `nation` that open purchases will draw at the window's close.
    pub fn reserved_deposit(&self, nation: i32) -> i64 {
        self.escrows()
            .filter_map(|escrow| escrow.deposit)
            .filter(|&(at, _)| at == nation)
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

pub(crate) fn reserved_deposit(world: &WorldState, nation: i32) -> i64 {
    world
        .try_get::<ReceiptBook>()
        .map_or(0, |book| book.reserved_deposit(nation))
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
    quote: MarketOrderQuote,
    deposit: Option<(i32, i64)>,
) -> Escrow {
    let currency = quote.buyer_currency;
    assert_eq!(
        currency, quote.market_currency,
        "the player buys in local coin"
    );
    let coins = quote.buyer_debit - deposit.map_or(0, |(_, amount)| amount);
    let purse = &mut ctx.world.get_mut::<PlayerState>().coins[currency as usize];
    assert!(
        (0..=*purse).contains(&coins),
        "the purse covers its part of the purchase"
    );
    *purse -= coins;
    Escrow {
        order,
        quote,
        coins: (coins > 0)
            .then_some((currency, coins))
            .into_iter()
            .collect(),
        deposit,
    }
}

/// Returns parked coins to the purse: the player's own money moves, so it is no transfer.
pub(crate) fn return_coins(ctx: &mut SimContext, coins: &[(i32, i64)]) {
    let purse = &mut ctx.world.get_mut::<PlayerState>().coins;
    for &(currency, amount) in coins {
        let held = &mut purse[currency as usize];
        *held = held.checked_add(amount).expect("cash balance overflow");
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
    } = escrow;
    return_coins(ctx, &coins);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.note_sold(order.cell, &quote.fills);
    let recorder = ReceiptRecorder::start(ctx);
    if let Some((nation, amount)) = deposit {
        let drawn = crate::commands::trade::draw_deposit(ctx, nation, amount);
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
    for fill in &receipt.fills {
        let lot = fill.source.expect("a purchase takes market lots");
        markets.restore_held(fill.cell, lot);
    }
    return_coins(ctx, &escrow.coins);
    (receipt, escrow)
}

/// Refuses a save whose open purchases could not settle.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let Some(book) = ctx.world.try_get::<ReceiptBook>() else {
        return Ok(());
    };
    if book.escrows().all(|escrow| can_settle(ctx, escrow)) {
        Ok(())
    } else {
        Err(SimError::Invalid("Invalid purchase escrow.".into()))
    }
}

fn can_settle(ctx: &SimContext, escrow: &Escrow) -> bool {
    let Escrow {
        order,
        quote,
        coins,
        deposit,
    } = escrow;
    let nodes = ctx.services.get::<NodeTable>();
    let currency = quote.market_currency;
    let local = |owner| lot_owner_currency(&ctx.world, nodes, owner) == Some(currency);
    let sold = |lot: &LotFill| lot.owner != order.buyer && local(lot.owner);
    let units: i64 = quote.fills.iter().map(|f| i64::from(f.units)).sum();
    let nations = ctx.world.get::<BankState>().reserve.len();
    order.cell < ctx.world.get::<MarketStore>().cell_count()
        && order.buyer == Account::Player(currency)
        && quote.buyer_currency == currency
        && local(order.buyer)
        && coins.iter().all(|&(of, _)| of == currency)
        && deposit.is_none_or(|(nation, _)| (nation as usize) < nations)
        && quote.fills.iter().all(sold)
        && units.checked_mul(i64::from(quote.unit_price)) == Some(quote.gross)
        && quote.gross == quote.buyer_debit
        && escrow.parked() == Some(quote.buyer_debit)
}
