//! What the player can do with one good at the market they stand at (V44 Plan A, Task 7), from the
//! same checks and quotes as `BuyGoods`, `SellGoods` and `CancelPurchase`.
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::receipts::{ReceiptBook, ReceiptId};
use crate::commands::trade::{market_cell, BuyGoods, CancelPurchase, SellGoods};
use crate::commands::{Command, CommandResult, RejectCode, RejectReason};
use crate::economy::settlement::shelf_stock;
use crate::economy::MarketStore;
use crate::simulation::Simulation;
use crate::world::node_currency;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TradeBoard {
    pub good: i32,
    pub price: i32,
    pub currency: i32,
    /// Units for sale at this price, the player's own consignment included.
    pub stock: i32,
    /// The most one purchase can fill now, and why none can when it is 0.
    pub buy_max: i32,
    pub buy_limit: Option<RejectCode>,
    /// Cart units that are not part of a purchase of this input window.
    pub cart_ordinary: i32,
    /// Purchases that can be cancelled now: (receipt, units, refund).
    pub cancellable: Vec<(ReceiptId, i32, i64)>,
    /// How many of the ordinary units sell now, and why none do when it is 0.
    pub saleable: i32,
    /// What the ordinary units would fetch: (price, units) tiers, best first.
    pub bids: Vec<(i32, i32)>,
    pub sell_limit: Option<RejectReason>,
    pub week_open: bool,
}

pub fn trade_board(
    sim: &Simulation,
    good: i32,
    pay_from_deposit: bool,
) -> Result<TradeBoard, RejectReason> {
    let ctx = sim.context();
    if !ctx.player_started() {
        let text = "The player has not arrived.";
        return Err(RejectReason::new(RejectCode::NotArrived, &[], text));
    }
    let cell = market_cell(ctx, good)?;
    let markets = ctx.world.get::<MarketStore>();
    let buy = BuyGoods {
        good,
        quantity: i32::MAX,
        pay_from_deposit,
    };
    let buy_limit = buy.validate(ctx).reject().map(|reason| reason.code);
    let sell = SellGoods {
        good,
        quantity: i32::MAX,
    };
    let sell_limit = sell.validate(ctx).reject();
    let bids = match sell_limit {
        Some(_) => Vec::new(),
        None => sell.tiers(ctx, cell),
    };
    let can_cancel = |receipt| CancelPurchase { receipt }.validate(ctx) == CommandResult::Ok;
    let cancellable = ctx
        .world
        .get::<ReceiptBook>()
        .open()
        .filter(|r| r.good == good && can_cancel(r.id))
        .filter_map(|r| Some((r.id, r.filled, r.escrow.as_ref()?.quote.buyer_debit)))
        .collect();
    Ok(TradeBoard {
        good,
        price: markets.price[cell],
        currency: node_currency(ctx.services.get(), markets.market_for_cell(cell)),
        stock: shelf_stock(ctx, cell),
        buy_max: buy_limit.map_or_else(|| buy.fill(ctx, cell), |_| 0),
        buy_limit,
        cart_ordinary: ctx
            .world
            .get::<CargoTable>()
            .untagged_quantity(PLAYER_CART, good),
        cancellable,
        saleable: bids.iter().map(|&(_, units)| units).sum(),
        bids,
        sell_limit,
        week_open: crate::turn_opening::window_open(ctx),
    })
}
