use super::{
    load_capacity, local_continent, player, player_may_sell, refuse, trade_check, Refusal,
};
use crate::agents::cargo::{CargoLot, CargoTable, PLAYER_CART};
use crate::commands::RejectCode;
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::stats::Account;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsignGoods {
    pub good: i32,
    pub quantity: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithdrawConsignment {
    pub good: i32,
    pub quantity: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ConsignmentChanged {
    pub market: i32,
    pub good: i32,
    pub requested: i32,
    /// Positive for intake and negative for withdrawal.
    pub change: i32,
    pub pending: i32,
}

fn owner(ctx: &SimContext) -> Account {
    Account::Player(local_continent(ctx) as i32)
}

impl ConsignGoods {
    fn fill(&self, ctx: &SimContext, cell: usize) -> Result<i32, Refusal> {
        if crate::scenario::rules::opening_bid(ctx, self.good).is_some() {
            return Err((
                RejectCode::Other,
                "Use Sell to claim the guaranteed first-sale price for this cargo.",
            ));
        }
        if !player_may_sell(ctx, self.good, player(ctx).node) {
            return Err((
                RejectCode::NoLicence,
                "Selling this good here needs this nation's license.",
            ));
        }
        let held = ctx
            .world
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, self.good);
        let room = ctx.world.get::<MarketStore>().consign_room(cell);
        let units = self.quantity.min(held).min(room);
        if units <= 0 {
            let code = if held <= 0 {
                RejectCode::NoStock
            } else {
                RejectCode::Other
            };
            return Err((code, "No cargo or room for this consignment."));
        }
        Ok(units)
    }
}

impl Command for ConsignGoods {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match trade_check(ctx, self.good, self.quantity).and_then(|cell| self.fill(ctx, cell)) {
            Ok(_) => CommandResult::Ok,
            Err(reason) => refuse(reason),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(cell) = trade_check(ctx, self.good, self.quantity) else {
            return;
        };
        let Ok(units) = self.fill(ctx, cell) else {
            return;
        };
        let seller = owner(ctx);
        let cargo =
            ctx.world
                .get_mut::<CargoTable>()
                .take_with_basis(PLAYER_CART, self.good, units);
        let markets = ctx.world.get_mut::<MarketStore>();
        for lot in cargo {
            assert!(markets.consign_owned_at(
                cell,
                seller,
                lot.units,
                lot.basis,
                lot.basis_currency
            ));
        }
        let pending = markets.title_units(cell, seller);
        ctx.events.publish(ConsignmentChanged {
            market: player(ctx).node,
            good: self.good,
            requested: self.quantity,
            change: units,
            pending,
        });
    }
}

impl WithdrawConsignment {
    fn fill(&self, ctx: &SimContext, cell: usize) -> Result<i32, Refusal> {
        let markets = ctx.world.get::<MarketStore>();
        let seller = owner(ctx);
        let cargo = ctx.world.get::<CargoTable>();
        let load = cargo.load_of(PLAYER_CART, &markets.good_weight, &markets.good_size);
        let good = self.good as usize;
        let room = load_capacity(ctx).max_additional(
            load,
            markets.good_weight[good],
            markets.good_size[good],
        );
        let available = markets.owned_by(cell, seller);
        let units = self
            .quantity
            .min(available)
            .min(room)
            .min(cargo.quantity_room(PLAYER_CART, self.good));
        if units <= 0 {
            let code = if available <= 0 {
                RejectCode::NoStock
            } else {
                RejectCode::CartFull
            };
            return Err((code, "No withdrawable goods or cart space."));
        }
        Ok(units)
    }
}

impl Command for WithdrawConsignment {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match trade_check(ctx, self.good, self.quantity).and_then(|cell| self.fill(ctx, cell)) {
            Ok(_) => CommandResult::Ok,
            Err(reason) => refuse(reason),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(cell) = trade_check(ctx, self.good, self.quantity) else {
            return;
        };
        let Ok(units) = self.fill(ctx, cell) else {
            return;
        };
        let seller = owner(ctx);
        let markets = ctx.world.get_mut::<MarketStore>();
        let lots = markets.withdraw_owned_with_basis(cell, seller, units);
        assert_eq!(lots.iter().map(|lot| lot.units).sum::<i32>(), units);
        let pending = markets.title_units(cell, seller);
        let cargo = ctx.world.get_mut::<CargoTable>();
        for lot in lots {
            cargo.add_lot(
                PLAYER_CART,
                self.good,
                CargoLot::in_currency(lot.units, lot.basis, lot.basis_currency),
            );
        }
        ctx.events.publish(ConsignmentChanged {
            market: player(ctx).node,
            good: self.good,
            requested: self.quantity,
            change: -units,
            pending,
        });
    }
}
