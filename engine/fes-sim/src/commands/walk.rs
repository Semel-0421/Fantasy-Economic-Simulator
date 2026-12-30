//! Free movement over the tiles (tile territory, spec 7.4).
pub(crate) mod rules;
pub(crate) mod week;

use super::support::{fail_code, local_continent, player};
use super::travel::pay_makers;
use crate::agents::buildings::checkpoint::count_untolled;
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::local_rule::toll::count_toll;
use crate::agents::money_ledger::state_account;
use crate::agents::player::PlayerState;
use crate::commands::{Command, CommandResult, RejectCode as Code, RejectReason};
use crate::context::SimContext;
use crate::economy::metal_flows;
use crate::scenario::ScenarioRules;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use rules::{Bill, Toll, WalkRules, Walker};

/// The player walked over tiles; the tolls are told one by one in `TollPaid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerWalked {
    pub from: i32,
    pub to: i32,
    pub carriage: i64,
    pub base_fee: i64,
    pub guards: i64,
    /// The continent whose coin the three are in.
    pub currency: i32,
    pub turn: i32,
}

/// A toll on the player's way: of a region entered by road, or the surcharge of a settlement on
/// goods it is known for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TollPaid {
    pub node: i32,
    pub coins: i64,
    pub currency: i32,
    pub turn: i32,
}

/// The player left goods behind on a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GoodsLeft {
    pub tile: i32,
    pub good: i32,
    pub quantity: i32,
    pub turn: i32,
}

/// Walks over `tiles`, each beside the one before, all of them or none. Several orders a week are
/// possible while there is time left; one that ends in a settlement ends the week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalkTiles {
    pub tiles: Vec<i32>,
    /// Hires guards for this week; paid once a week.
    pub guards: bool,
}

/// A scenario has planned journeys only (spec 8.5).
pub(crate) fn check_free_mode(ctx: &SimContext) -> Result<(), RejectReason> {
    let text = "Scenarios do not walk over tiles.";
    match ctx.services.try_get::<ScenarioRules>() {
        Some(_) => Err(RejectReason::new(Code::ScenarioUnsupported, &[], text)),
        None => Ok(()),
    }
}

impl WalkTiles {
    fn walk(&self, ctx: &SimContext) -> Result<Walker, RejectReason> {
        check_free_mode(ctx)?;
        let refuse = |code, text: &str| RejectReason::new(code, &[], text);
        let rules = WalkRules::new(ctx)
            .ok_or_else(|| refuse(Code::NotOffered, "This map has no tiles to walk on."))?;
        if self.tiles.is_empty() {
            return Err(refuse(Code::Other, "No tile to walk to."));
        }
        let walker = rules.start(self.guards)?;
        rules.check_load()?;
        self.steps(&rules, walker, &[])
    }

    /// The steps of the order from where `walker` stands; the coins cover them after `paid`.
    fn steps(
        &self,
        rules: &WalkRules,
        mut walker: Walker,
        paid: &[Bill],
    ) -> Result<Walker, RejectReason> {
        for &tile in &self.tiles {
            rules.step(&mut walker, tile)?;
        }
        rules.arrive(&mut walker);
        let bills: Vec<&Bill> = paid.iter().chain([&walker.bill]).collect();
        if !rules.affordable(&bills) {
            let text = "Not enough coins for the way.";
            return Err(RejectReason::new(Code::NoFunds, &[], text));
        }
        Ok(walker)
    }

    /// The order after others of the same week, whose bills are `paid`.
    fn follow(
        &self,
        rules: &WalkRules,
        mut walker: Walker,
        paid: &[Bill],
    ) -> Result<Walker, RejectReason> {
        if self.guards {
            rules.hire_guards(&mut walker);
        }
        self.steps(rules, walker, paid)
    }

    fn pay(ctx: &mut SimContext, walker: &Walker, from: i32) {
        let (currency, turn, bill) = (local_continent(ctx) as i32, ctx.turn(), &walker.bill);
        ctx.events.publish(PlayerWalked {
            from,
            to: walker.place.tile,
            carriage: bill.carriage,
            base_fee: bill.base_fee,
            guards: bill.guards,
            currency,
            turn,
        });
        pay_bill(ctx, bill);
    }
}

/// The player's week on the tiles: where the walks that wait for the week's advance leave it.
pub(crate) struct QueuedWalk {
    /// Before the first of them; `None` when no order can walk now.
    pub start: Option<Walker>,
    /// After the last; its bill is empty.
    pub end: Option<Walker>,
    pub tiles: Vec<i32>,
}

impl QueuedWalk {
    /// An order that would be refused is left out, as the commands phase does. Of the queue only
    /// the walks are counted: the cart, the purse and the place are those of now.
    pub fn of(ctx: &SimContext) -> Self {
        let mut tiles = Vec::new();
        let rules = check_free_mode(ctx).ok().and_then(|()| WalkRules::new(ctx));
        let rules = rules.filter(|rules| rules.check_load().is_ok());
        let start = rules.as_ref().and_then(|rules| rules.start(false).ok());
        let (Some(rules), Some(mut walker)) = (rules, start.clone()) else {
            return Self {
                start,
                end: None,
                tiles,
            };
        };
        let mut paid = Vec::new();
        for command in ctx.commands.queued() {
            let command: &dyn std::any::Any = command.as_ref();
            let Some(order) = command.downcast_ref::<WalkTiles>() else {
                continue;
            };
            let after = order.follow(&rules, walker.clone(), &paid);
            let Some(after) = after.ok().filter(|_| !order.tiles.is_empty()) else {
                continue;
            };
            walker = after;
            paid.push(std::mem::take(&mut walker.bill));
            tiles.extend(&order.tiles);
            if walker.settlement >= 0 {
                break; // The week ends in a settlement.
            }
        }
        Self {
            start,
            end: Some(walker),
            tiles,
        }
    }

    /// The walks end in a settlement, and the week with them.
    pub fn arrives(&self) -> bool {
        !self.tiles.is_empty() && self.end.as_ref().is_some_and(|end| end.settlement >= 0)
    }
}

/// Pays the people of the settlement last left, and each toll to its nation; not the insurance.
pub(crate) fn pay_bill(ctx: &mut SimContext, bill: &Bill) {
    let (node, turn) = (player(ctx).node, ctx.turn());
    let currency = ctx.services.get::<NodeTable>().continent[node as usize];
    pay_makers(ctx, &bill.makers, currency);
    count_untolled(&mut ctx.world, bill.untolled.iter().copied());
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    transfer(
        &mut ctx.world,
        Account::Player(nodes.continent[node as usize]),
        Account::Households(node),
        bill.carriage + bill.base_fee + bill.guards,
        TransferKind::Fee,
    );
    for &Toll { node, coins } in &bill.tolls {
        let currency = nodes.continent[node as usize];
        let payer = Account::Player(currency);
        let customs = state_account(nodes, banks, node);
        let kind = TransferKind::RoadToll;
        let paid = transfer(&mut ctx.world, payer, customs, coins, kind);
        count_toll(&mut ctx.world, node, paid);
        ctx.events.publish(TollPaid {
            node,
            coins,
            currency,
            turn,
        });
    }
}

impl Command for WalkTiles {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match self.walk(ctx) {
            Ok(_) => CommandResult::Ok,
            Err(reason) => CommandResult::Rejected(reason),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(walker) = self.walk(ctx) else {
            return;
        };
        let start = WalkRules::new(ctx).and_then(|rules| rules.start(false).ok());
        let from = start.map_or(-1, |start| start.place.tile);
        Self::pay(ctx, &walker, from);
        let arrival_turn = ctx.turn() + 1;
        let player = ctx.world.get_mut::<PlayerState>();
        (player.week, player.node) = (walker.week, walker.node);
        if walker.settlement >= 0 {
            // As after a route of one week: the market opens with the arrival.
            player.walk = None;
            player.travel_destination = walker.settlement;
            player.arrival_turn = arrival_turn;
            player.week_spent = true;
        } else {
            player.walk = Some(walker.place);
        }
    }
}

/// Leaves goods of the cart on the tile the player stands on, so that a loaded player without
/// coins for the carriage is never stuck. They are lost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaveGoods {
    pub good: i32,
    pub quantity: i32,
}

impl Command for LeaveGoods {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if player(ctx).walk.is_none() {
            let text = "Goods are left behind on the open way only.";
            return fail_code(Code::NotTravelling, &[], text);
        }
        if self.quantity <= 0 {
            return fail_code(Code::InvalidQuantity, &[], "Quantity must be positive.");
        }
        let cargo = ctx.world.get::<CargoTable>();
        if cargo.owned_quantity(PLAYER_CART, self.good) < self.quantity {
            return fail_code(Code::NoStock, &[], "Not enough of the good in the cart.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Some(walk) = player(ctx).walk else {
            return;
        };
        lose_goods(ctx, self.good, self.quantity);
        let turn = ctx.turn();
        ctx.events.publish(GoodsLeft {
            tile: walk.tile,
            good: self.good,
            quantity: self.quantity,
            turn,
        });
    }
}

/// Takes units out of the player's cart as goods lost on the road, as a trip's encounter does.
fn lose_goods(ctx: &mut SimContext, good: i32, quantity: i32) {
    let (node, currency) = (player(ctx).node, local_continent(ctx) as i32);
    let cargo = ctx.world.get_mut::<CargoTable>();
    for lot in cargo.take_with_basis(PLAYER_CART, good, quantity) {
        let units = i64::from(lot.units);
        metal_flows::destroy(&mut ctx.world, good, units);
        let key = CarryingLossKey {
            group: None,
            node,
            good,
            owner: Account::Player(currency),
            currency: lot.basis_currency.unwrap_or(currency),
            cause: CarryingLossCause::RoadTheft,
        };
        ctx.world
            .loss_evidence
            .carrying
            .record(key, units, lot.basis);
    }
}
