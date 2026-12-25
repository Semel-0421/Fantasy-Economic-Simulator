//! Cancels a purchase of the open input window (V44 Plan A, Task 6; decisions D2 and D11).
//!
//! Nobody was paid yet, so the goods return to their own lots and the escrow to the player.
use super::{player, refuse, Refusal};
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::receipts::{
    cancel_receipt, ReceiptBook, ReceiptId, ReceiptStatus, TradeReceipt,
};
use crate::commands::{Command, CommandResult, RejectCode};
use crate::context::SimContext;
use crate::scenario::ScenarioRules;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CancelPurchase {
    pub receipt: ReceiptId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseCancelled {
    pub receipt: ReceiptId,
    pub market: i32,
    pub good: i32,
    pub units: i32,
    /// Coins and reserved deposit together.
    pub refund: i64,
    pub currency: i32,
    pub turn: i32,
}

impl CancelPurchase {
    fn check<'a>(&self, ctx: &'a SimContext) -> Result<&'a TradeReceipt, Refusal> {
        if ctx.services.try_get::<ScenarioRules>().is_some() {
            return Err((
                RejectCode::ScenarioUnsupported,
                "Scenarios trade through the weekly queue.",
            ));
        }
        if !crate::turn_opening::window_open(ctx) {
            return Err((RejectCode::WeekNotOpen, "The week is not open for trading."));
        }
        if !ctx.player_started() {
            return Err((RejectCode::NotArrived, "The player has not arrived."));
        }
        let receipt = ctx
            .world
            .get::<ReceiptBook>()
            .get(self.receipt)
            .ok_or((RejectCode::ReceiptNotFound, "Unknown receipt."))?;
        if receipt.status != ReceiptStatus::Open {
            return Err((
                RejectCode::ReceiptExpired,
                "This purchase can no longer be cancelled.",
            ));
        }
        let player = player(ctx);
        if player.is_travelling() {
            return Err((RejectCode::Travelling, "Cannot trade while travelling."));
        }
        if player.node != receipt.market {
            return Err((RejectCode::RemoteNode, "The purchase was made elsewhere."));
        }
        let cargo = ctx.world.get::<CargoTable>();
        if cargo.units_with_receipt(PLAYER_CART, receipt.id) != receipt.filled {
            return Err((
                RejectCode::ReceiptNotInCart,
                "The whole purchase must be in the cart.",
            ));
        }
        Ok(receipt)
    }
}

impl Command for CancelPurchase {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match self.check(ctx) {
            Ok(_) => CommandResult::Ok,
            Err(reason) => refuse(reason),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        if self.check(ctx).is_err() {
            return;
        }
        let (receipt, escrow) = cancel_receipt(ctx, self.receipt);
        let turn = ctx.turn();
        ctx.events.publish(PurchaseCancelled {
            receipt: receipt.id,
            market: receipt.market,
            good: receipt.good,
            units: receipt.filled,
            refund: escrow.quote.buyer_debit,
            currency: escrow.quote.buyer_currency,
            turn,
        });
    }
}
