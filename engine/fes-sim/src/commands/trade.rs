//! Buying and selling at the player's market and moving cargo (C# `TradeCommands.cs`).
use super::reject::Refusal;
use super::support::{
    fail, fail_code, known_good, load_capacity, local_coins, local_continent, needs_license, nodes,
    player, refuse, site_check, withdrawable,
};
use crate::agents::banks::change_deposit;
use crate::agents::banks::BankState;
use crate::agents::cargo::{warehouse_holder, CargoCapacity, CargoLot, CargoTable, PLAYER_CART};
use crate::agents::finance::FinanceState;
use crate::agents::licenses::LicenseTable;
use crate::commands::{Command, CommandResult, RejectCode};
use crate::context::SimContext;
use crate::economy::settlement::quote_with_funds;
use crate::economy::{clear_market_order, MarketOrder, MarketStore};
use crate::stats::{transfer, Account, TransferKind};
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
        return Err((RejectCode::NotTradedHere, "Unknown good."));
    }
    ctx.world
        .get::<MarketStore>()
        .try_find_cell(p.node as usize, good)
        .ok_or((
            RejectCode::NotTradedHere,
            "This market does not trade that good.",
        ))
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

    fn funds(&self, ctx: &SimContext) -> i64 {
        let funds = local_coins(ctx);
        let nation = if self.pay_from_deposit {
            ctx.services
                .get::<NodeBanks>()
                .branch_nation(nodes(ctx), player(ctx).node)
        } else {
            -1
        };
        if nation < 0 {
            return funds;
        }
        let n = nation as usize;
        funds + withdrawable(ctx, n).min(ctx.world.get::<BankState>().reserve[n])
    }

    fn available(&self, ctx: &SimContext, cell: usize) -> i32 {
        self.fill_with(ctx, cell, self.funds(ctx))
    }

    /// Why nothing can be bought: no stock, no cart room, or no money (checked in that order).
    fn nothing_code(&self, ctx: &SimContext, cell: usize) -> RejectCode {
        if ctx.world.get::<MarketStore>().price[cell] <= 0 {
            RejectCode::NoStock
        } else if self.room(ctx) == 0 {
            RejectCode::CartFull
        } else if self.fill_with(ctx, cell, i64::MAX / 4) == 0 {
            RejectCode::NoStock
        } else {
            RejectCode::NoFunds
        }
    }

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

    fn fill_with(&self, ctx: &SimContext, cell: usize, funds: i64) -> i32 {
        let markets = ctx.world.get::<MarketStore>();
        if markets.price[cell] <= 0 {
            return 0;
        }
        let units = self.room(ctx);
        quote_with_funds(ctx, Self::order(ctx, cell, units), funds)
            .map_or(0, |quote| units - quote.unfilled)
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
            return fail_code(
                self.nothing_code(ctx, cell),
                &[],
                "Nothing can be bought: no stock, room or cash.",
            );
        }
        if crate::scenario::rules::opening_purchase_limit(
            ctx,
            ctx.world.get::<MarketStore>().price[cell],
            available,
        ) == 0
        {
            return fail("The buyer and the local noble cannot fund the guaranteed first resale.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(cell) = trade_check(ctx, self.good, self.quantity) else {
            return;
        };
        let node = player(ctx).node;
        let price = ctx.world.get::<MarketStore>().price[cell];
        let filled =
            crate::scenario::rules::opening_purchase_limit(ctx, price, self.available(ctx, cell));
        if filled <= 0 {
            return;
        }
        let unused_opening =
            crate::scenario::rules::authorize_opening(ctx, self.good, price, filled);
        let cost = i64::from(filled) * i64::from(price);
        let player = Account::Player(local_continent(ctx) as i32);
        let from_deposit = if filled > 0 {
            cost - local_coins(ctx).min(cost)
        } else {
            0
        };
        if from_deposit > 0 {
            let nation = ctx
                .services
                .get::<NodeBanks>()
                .branch_nation(nodes(ctx), node) as usize;
            let paid = transfer(
                &mut ctx.world,
                Account::BankReserve(nation as i32),
                player,
                from_deposit,
                TransferKind::Withdraw,
            );
            change_deposit(&mut ctx.world, nation as i32, -paid, false);
            let turn = ctx.turn();
            ctx.world.get_mut::<FinanceState>().last_withdraw_turn[nation] = turn;
        }
        let order = Self::order(ctx, cell, filled);
        let sale = clear_market_order(ctx, order).expect("validated and funded player purchase");
        assert_eq!(sale.unfilled, 0);
        ctx.world.get_mut::<CargoTable>().add_lot(
            PLAYER_CART,
            self.good,
            CargoLot::in_currency(
                filled,
                Some(crate::economy::markets::InventoryBasis {
                    book: sale.buyer_debit,
                    group: None,
                    tax: None,
                }),
                Some(sale.buyer_currency),
            ),
        );
        if let Some((buyer, unused)) = unused_opening {
            crate::stats::refund_opening_buyer_cash(&mut ctx.world, buyer, unused);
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

mod consignment;
mod resale;
pub use consignment::{ConsignGoods, ConsignmentChanged, WithdrawConsignment};
pub(crate) use resale::{resale_room, resale_room_at};

impl Command for SellGoods {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let cell = match trade_check(ctx, self.good, self.quantity) {
            Err(e) => return refuse(e),
            Ok(c) => c,
        };
        if !player_may_sell(ctx, self.good, player(ctx).node) {
            return fail_code(
                RejectCode::NoLicence,
                &[],
                "Selling this good here needs this nation's license.",
            );
        }
        if ctx
            .world
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, self.good)
            <= 0
        {
            return fail_code(
                RejectCode::NoStock,
                &[],
                "The cart holds none of this good.",
            );
        }
        if !self.bids(ctx, cell).is_empty() {
            return CommandResult::Ok;
        }
        let text = "No funded buyer is bidding for this good here.";
        if self.no_demand(ctx, cell) {
            fail_code(RejectCode::NoDemand, &[("room", 0)], text)
        } else {
            fail_code(RejectCode::NoBidder, &[], text)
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
    fn fill(&self, ctx: &SimContext) -> i32 {
        let cargo = ctx.world.get::<CargoTable>();
        let markets = ctx.world.get::<MarketStore>();
        let config = &ctx.services.database.config;
        let warehouse = warehouse_holder(self.facility);
        let (from, to) = if self.to_warehouse {
            (PLAYER_CART, warehouse)
        } else {
            (warehouse, PLAYER_CART)
        };
        let capacity = if self.to_warehouse {
            CargoCapacity {
                max_weight: config.warehouse_max_weight,
                max_size: config.warehouse_max_size,
            }
        } else {
            load_capacity(ctx)
        };
        let held = cargo.owned_quantity(from, self.good);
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
            return fail_code(
                RejectCode::InvalidQuantity,
                &[],
                "Quantity must be positive.",
            );
        }
        if !known_good(ctx, self.good) {
            return fail("Unknown good.");
        }
        // Goods can still be taken out of a lost facility's warehouse during the claim (DEC-052).
        if let Some(e) = site_check(ctx, self.facility, !self.to_warehouse) {
            return fail(e);
        }
        if self.fill(ctx) > 0 {
            return CommandResult::Ok;
        }
        let from = if self.to_warehouse {
            PLAYER_CART
        } else {
            warehouse_holder(self.facility)
        };
        let held = ctx
            .world
            .get::<CargoTable>()
            .owned_quantity(from, self.good);
        let code = if held <= 0 {
            RejectCode::NoStock
        } else {
            RejectCode::CartFull
        };
        fail_code(code, &[], "Nothing to move, or no room.")
    }

    fn apply(&self, ctx: &mut SimContext) {
        let moved = self.fill(ctx);
        let warehouse = warehouse_holder(self.facility);
        let (from, to) = if self.to_warehouse {
            (PLAYER_CART, warehouse)
        } else {
            (warehouse, PLAYER_CART)
        };
        ctx.world
            .get_mut::<CargoTable>()
            .move_player_lots(from, to, self.good, moved);
        ctx.events.publish(CargoMoved {
            facility: self.facility,
            good: self.good,
            to_warehouse: self.to_warehouse,
            requested: self.quantity,
            moved,
        });
    }
}
