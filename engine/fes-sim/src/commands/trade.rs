//! Buying and selling at the player's market and moving cargo (C# `TradeCommands.cs`).
use super::support::{
    fail_code, known_good, load_capacity, local_coins, local_continent, needs_license, nodes,
    player, refs, site_check,
};
use crate::agents::cargo::{warehouse_holder, CargoCapacity, CargoLot, CargoTable, PLAYER_CART};
use crate::agents::facilities::FacilityTable;
use crate::agents::licenses::LicenseTable;
use crate::agents::private_banks::deposits::{pay_from, paying_account, spendable_in};
use crate::agents::receipts::{
    park, record_receipt, Escrow, ReceiptFill, ReceiptId, ReceiptRecorder, ReceiptStatus, Side,
    TradeReceipt,
};
use crate::agents::requests::RequestBoard;
use crate::commands::{Command, CommandResult, RejectCode, RejectReason};
use crate::context::SimContext;
use crate::economy::markets::InventoryBasis;
use crate::economy::settlement::{clear_direct_order, quote_direct};
use crate::economy::{MarketOrder, MarketOrderQuote, MarketStore};
use crate::stats::{Account, TransferKind};
use crate::world::NodeBanks;
use fes_core::WorldLevel;

/// A buy or sell the player made (C# `GoodsTraded`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GoodsTraded {
    pub market: i32,
    pub good: i32,
    pub bought: bool,
    pub requested: i32,
    pub filled: i32,
    pub price: i32,
    /// Currency of the receipt when different from the delivery market.
    #[cfg_attr(feature = "serde", serde(default))]
    pub price_continent: Option<i32>,
    pub turn: i32,
}

/// Goods moved between the cart and a facility's warehouse (C# `CargoMoved`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CargoMoved {
    pub facility: i32,
    pub good: i32,
    pub to_warehouse: bool,
    pub requested: i32,
    pub moved: i32,
}

/// A trade command's coded refusal: code and the message it gave before codes.
pub(crate) type Refusal = (RejectCode, &'static str);

fn refuse((code, text): Refusal) -> CommandResult {
    fail_code(code, &[], text)
}

/// C# `PlayerTrade.Check`: the market cell, or an error.
fn trade_check(ctx: &SimContext, good: i32, quantity: i32) -> Result<usize, Refusal> {
    if quantity <= 0 {
        return Err((RejectCode::InvalidQuantity, "Quantity must be positive."));
    }
    let p = player(ctx);
    if p.is_travelling() {
        return Err((RejectCode::Travelling, "Cannot trade while travelling."));
    }
    if !known_good(ctx, good) {
        return Err((RejectCode::Other, "Unknown good."));
    }
    ctx.world
        .get::<MarketStore>()
        .try_find_cell(p.node as usize, good)
        .ok_or((
            RejectCode::NotTradedHere,
            "This market does not trade that good.",
        ))
}

/// The player's market cell for `good`, or why they cannot trade it now.
pub(crate) fn market_cell(ctx: &SimContext, good: i32) -> Result<usize, RejectReason> {
    trade_check(ctx, good, 1).map_err(|(code, text)| RejectReason::new(code, &[], text))
}

/// Buys goods at the player's market into the cart (C# `BuyGoodsCommand`, DEC-020, DEC-036).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyGoods {
    pub good: i32,
    pub quantity: i32,
    pub pay_from_deposit: bool,
}

impl BuyGoods {
    fn order(ctx: &SimContext, cell: usize, units: i32) -> MarketOrder {
        MarketOrder {
            buyer: Account::Player(local_continent(ctx) as i32),
            cell,
            units,
            limit: ctx.world.get::<MarketStore>().price[cell],
        }
    }

    /// The deposit that pays what the purse cannot.
    fn account(&self, ctx: &SimContext) -> Option<Account> {
        self.pay_from_deposit
            .then(|| paying_account(&ctx.world, refs(ctx), player(ctx).node))?
    }

    fn funds(&self, ctx: &SimContext) -> i64 {
        let deposit = self
            .account(ctx)
            .map_or(0, |a| spendable_in(&ctx.world, refs(ctx), a));
        local_coins(ctx) + deposit
    }

    /// Units the cart can still take of this order.
    fn room(&self, ctx: &SimContext) -> i32 {
        let markets = ctx.world.get::<MarketStore>();
        let cargo = ctx.world.get::<CargoTable>();
        let load = cargo.load_of(PLAYER_CART, &markets.good_weight, &markets.good_size);
        let g = self.good as usize;
        self.quantity
            .min(cargo.quantity_room(PLAYER_CART, self.good))
            .min(load_capacity(ctx).max_additional(
                load,
                markets.good_weight[g],
                markets.good_size[g],
            ))
    }

    fn filled(ctx: &SimContext, cell: usize, units: i32, funds: i64) -> i32 {
        quote_direct(ctx, Self::order(ctx, cell, units), funds)
            .map_or(0, |quote| units - quote.unfilled)
    }

    fn available(&self, ctx: &SimContext, cell: usize) -> i32 {
        if ctx.world.get::<MarketStore>().price[cell] <= 0 {
            return 0;
        }
        Self::filled(ctx, cell, self.room(ctx), self.funds(ctx))
    }

    /// The units this order buys now.
    pub(crate) fn fill(&self, ctx: &SimContext, cell: usize) -> i32 {
        let price = ctx.world.get::<MarketStore>().price[cell];
        crate::scenario::rules::opening_purchase_limit(ctx, price, self.available(ctx, cell))
    }

    /// Draws the deposit part and settles the purchase now, as the weekly queue does.
    fn pay(
        ctx: &mut SimContext,
        order: MarketOrder,
        deposit: Option<(Account, i64)>,
    ) -> MarketOrderQuote {
        if let Some((account, amount)) = deposit {
            draw_deposit(ctx, account, amount);
        }
        clear_direct_order(ctx, order).expect("validated and funded player purchase")
    }

    /// Takes the goods and parks the funds; the counterparties are paid at the window's close.
    fn hold(
        ctx: &mut SimContext,
        order: MarketOrder,
        cost: i64,
        deposit: Option<(Account, i64)>,
    ) -> Escrow {
        let quote = quote_direct(ctx, order, cost).expect("validated and funded player purchase");
        let markets = ctx.world.get_mut::<MarketStore>();
        let liens = markets.hold_owned(order.cell, &quote.fills);
        let liens = liens.expect("the quoted goods are on the shelf");
        park(ctx, order, (quote, liens), deposit)
    }

    /// Stores the purchase's receipt, one fill per market lot taken: open while `escrow` holds
    /// its funds, else settled.
    fn record(
        &self,
        ctx: &mut SimContext,
        recorder: ReceiptRecorder,
        (cell, sale): (usize, &MarketOrderQuote),
        escrow: Option<Escrow>,
    ) -> ReceiptId {
        let fills = sale
            .fills
            .iter()
            .map(|lot| ReceiptFill {
                source: Some(*lot),
                cell,
                units: lot.units,
                unit_price: sale.unit_price,
                currency: sale.market_currency,
            })
            .collect::<Vec<_>>();
        let receipt = TradeReceipt {
            id: ReceiptId(0),
            request: None,
            turn: ctx.turn(),
            market: player(ctx).node,
            good: self.good,
            side: Side::Buy,
            requested: self.quantity,
            filled: fills.iter().map(|f| f.units).sum(),
            legs: recorder.legs(ctx, sale.market_currency),
            fills,
            status: if escrow.is_some() {
                ReceiptStatus::Open
            } else {
                ReceiptStatus::Closed
            },
            escrow,
        };
        record_receipt(ctx, receipt)
    }

    /// Why nothing can be bought: no stock, no cart room, or no funds (the same message).
    fn nothing_code(&self, ctx: &SimContext, cell: usize) -> RejectCode {
        let units = self.room(ctx);
        if ctx.world.get::<MarketStore>().price[cell] <= 0 {
            RejectCode::NoStock
        } else if units <= 0 {
            RejectCode::CartFull
        } else if Self::filled(ctx, cell, units, i64::MAX / 4) > 0 {
            RejectCode::NoFunds
        } else {
            RejectCode::NoStock
        }
    }
}

impl Command for BuyGoods {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let cell = match trade_check(ctx, self.good, self.quantity) {
            Ok(cell) => cell,
            Err(e) => return refuse(e),
        };
        let available = self.available(ctx, cell);
        if available == 0 {
            return refuse((
                self.nothing_code(ctx, cell),
                "Nothing can be bought: no stock, room or cash.",
            ));
        }
        if crate::scenario::rules::opening_purchase_limit(
            ctx,
            ctx.world.get::<MarketStore>().price[cell],
            available,
        ) == 0
        {
            return refuse((
                RejectCode::Other,
                "The buyer and the local noble cannot fund the guaranteed first resale.",
            ));
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(cell) = trade_check(ctx, self.good, self.quantity) else {
            return;
        };
        let node = player(ctx).node;
        let price = ctx.world.get::<MarketStore>().price[cell];
        let filled = self.fill(ctx, cell);
        if filled <= 0 {
            return;
        }
        let unused_opening =
            crate::scenario::rules::authorize_opening(ctx, self.good, price, filled);
        let cost = i64::from(filled) * i64::from(price);
        let recorder = ReceiptRecorder::start(ctx);
        let from_deposit = cost - local_coins(ctx).min(cost);
        let deposit = (from_deposit > 0).then(|| {
            let account = self
                .account(ctx)
                .expect("the deposit that covered the price");
            (account, from_deposit)
        });
        let order = Self::order(ctx, cell, filled);
        let now = crate::turn_opening::trading_now(ctx);
        let escrow = now.then(|| Self::hold(ctx, order, cost, deposit));
        let sale = match &escrow {
            Some(escrow) => escrow.quote.clone(),
            None => Self::pay(ctx, order, deposit),
        };
        assert_eq!(sale.unfilled, 0);
        if let Some((buyer, unused)) = unused_opening {
            crate::stats::refund_opening_buyer_cash(&mut ctx.world, buyer, unused);
        }
        let id = self.record(ctx, recorder, (cell, &sale), escrow);
        let tag = now.then_some((id, 0));
        let basis = InventoryBasis {
            book: sale.buyer_debit,
            group: None,
            tax: None,
        };
        let on_order = ctx.world.get::<RequestBoard>().on_order(node, self.good);
        let bought = CargoLot::in_currency(filled, Some(basis), Some(sale.buyer_currency))
            .with_receipt(tag)
            .bought_on_order(on_order);
        for lot in bought.by_seal(sale.fills.iter().map(|lot| (lot.units, lot.mark))) {
            let cargo = ctx.world.get_mut::<CargoTable>();
            cargo.add_lot(PLAYER_CART, self.good, lot);
        }
        let turn = ctx.turn();
        ctx.events.publish(GoodsTraded {
            market: node,
            good: self.good,
            bought: true,
            requested: self.quantity,
            filled,
            price,
            price_continent: None,
            turn,
        });
    }
}

/// Pays `amount` of the player's deposit in `account` out in coins; returns what was paid.
pub(crate) fn draw_deposit(ctx: &mut SimContext, account: Account, amount: i64) -> i64 {
    let player = Account::Player(local_continent(ctx) as i32);
    pay_from(
        &mut ctx.world,
        account,
        player,
        amount,
        TransferKind::Withdraw,
    )
}

/// C# `LicenseRules.PlayerMaySell`.
pub fn player_may_sell(ctx: &SimContext, good: i32, node: i32) -> bool {
    let n = nodes(ctx);
    if !needs_license(&ctx.world, n, ctx.services.get::<NodeBanks>(), good, node) {
        return true;
    }
    let nation = n.ancestor_at(node, WorldLevel::Nation);
    nation >= 0
        && ctx.world.get::<LicenseTable>().is_valid(
            good / fes_core::QualityGrade::COUNT as i32,
            nation,
            ctx.turn(),
        )
}

/// Sells goods from the cart at the player's market (C# `SellGoodsCommand`, DEC-061, DEC-098).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellGoods {
    pub good: i32,
    pub quantity: i32,
}

mod cancel;
mod consignment;
mod resale;
pub use cancel::{CancelPurchase, PurchaseCancelled};
pub use consignment::{ConsignGoods, ConsignmentChanged, WithdrawConsignment};
pub(crate) use resale::resale_room_at;

impl Command for SellGoods {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let cell = match trade_check(ctx, self.good, self.quantity) {
            Err(e) => return refuse(e),
            Ok(c) => c,
        };
        if !player_may_sell(ctx, self.good, player(ctx).node) {
            return refuse((
                RejectCode::NoLicence,
                "Selling this good here needs this nation's license.",
            ));
        }
        let cargo = ctx.world.get::<CargoTable>();
        if cargo.quantity_of(PLAYER_CART, self.good) <= 0 {
            return refuse((RejectCode::NoStock, "The cart holds none of this good."));
        }
        if cargo.untagged_quantity(PLAYER_CART, self.good) <= 0 {
            return refuse((
                RejectCode::CancelInstead,
                "This cargo was bought this turn: cancel the purchase instead.",
            ));
        }
        if self.bids(ctx, cell).is_empty() {
            self.no_bid(ctx, cell)
        } else {
            CommandResult::Ok
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(cell) = trade_check(ctx, self.good, self.quantity) else {
            return;
        };
        if player_may_sell(ctx, self.good, player(ctx).node) {
            self.settle(ctx, cell);
        }
    }
}

/// Moves goods between the cart and a player facility's warehouse (C# `MoveCargoCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveCargo {
    pub facility: i32,
    pub good: i32,
    pub quantity: i32,
    pub to_warehouse: bool,
}

impl MoveCargo {
    /// Out of a lost warehouse go only the goods the player left there.
    fn takes_from_lost(&self, ctx: &SimContext) -> bool {
        let claims = &ctx.world.get::<FacilityTable>().warehouse_claim_until;
        let until = claims.get(self.facility as usize);
        !self.to_warehouse && until.is_some_and(|&until| until >= 0)
    }

    /// What there is to move.
    fn held(&self, ctx: &SimContext) -> i32 {
        let cargo = ctx.world.get::<CargoTable>();
        let warehouse = warehouse_holder(self.facility);
        if self.to_warehouse {
            cargo.owned_quantity(PLAYER_CART, self.good)
        } else if self.takes_from_lost(ctx) {
            cargo.untitled_quantity(warehouse, self.good)
        } else {
            cargo.owned_quantity(warehouse, self.good)
        }
    }

    fn fill(&self, ctx: &SimContext) -> i32 {
        let cargo = ctx.world.get::<CargoTable>();
        let markets = ctx.world.get::<MarketStore>();
        let config = &ctx.services.database.config;
        let warehouse = warehouse_holder(self.facility);
        let to = if self.to_warehouse {
            warehouse
        } else {
            PLAYER_CART
        };
        let capacity = if self.to_warehouse {
            CargoCapacity {
                max_weight: config.warehouse_max_weight,
                max_size: config.warehouse_max_size,
            }
        } else {
            load_capacity(ctx)
        };
        let held = self.held(ctx);
        let g = self.good as usize;
        let room = capacity.max_additional(
            cargo.load_of(to, &markets.good_weight, &markets.good_size),
            markets.good_weight[g],
            markets.good_size[g],
        );
        self.quantity
            .min(held.min(room))
            .min(cargo.quantity_room(to, self.good))
    }
}

impl Command for MoveCargo {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.quantity <= 0 {
            return refuse((RejectCode::InvalidQuantity, "Quantity must be positive."));
        }
        if !known_good(ctx, self.good) {
            return refuse((RejectCode::Other, "Unknown good."));
        }
        // Goods can still be taken out of a lost facility's warehouse during the claim (DEC-052).
        if let Some(e) = site_check(ctx, self.facility, !self.to_warehouse) {
            return refuse((RejectCode::Other, e));
        }
        if self.fill(ctx) > 0 {
            return CommandResult::Ok;
        }
        let code = if self.held(ctx) > 0 {
            RejectCode::CartFull
        } else {
            RejectCode::NoStock
        };
        refuse((code, "Nothing to move, or no room."))
    }

    fn apply(&self, ctx: &mut SimContext) {
        let moved = self.fill(ctx);
        let warehouse = warehouse_holder(self.facility);
        let (from, to) = if self.to_warehouse {
            (PLAYER_CART, warehouse)
        } else {
            (warehouse, PLAYER_CART)
        };
        let lost = self.takes_from_lost(ctx);
        let cargo = ctx.world.get_mut::<CargoTable>();
        if lost {
            for lot in cargo.take_untitled(from, self.good, moved) {
                cargo.add_lot(to, self.good, lot);
            }
        } else {
            cargo.move_player_lots(from, to, self.good, moved);
        }
        ctx.events.publish(CargoMoved {
            facility: self.facility,
            good: self.good,
            to_warehouse: self.to_warehouse,
            requested: self.quantity,
            moved,
        });
    }
}
