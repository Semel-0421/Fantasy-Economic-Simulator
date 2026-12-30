//! Goods and treasure on show (splendour design SR5): fine goods are used up where the player
//! stands, treasure stays in the player's hands and can be taken back there.
use super::support::{cart_room, known_good, local_continent, nodes, player};
use super::trade::{refuse, Refusal};
use crate::agents::cargo::{show_holder, CargoLot, CargoTable, PLAYER_CART};
use crate::agents::regional_guilds::names::is_named;
use crate::agents::splendour::{count, figure, shows, Host};
use crate::commands::{Command, CommandResult, RejectCode as Code};
use crate::context::SimContext;
use crate::economy::metal_flows;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::Account;
use crate::world::NodeBanks;
use fes_core::GoodId;
use fes_data::defs::GoodTags;

/// The player put goods on show; `counted` is what they add to the player's figure in the nation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GoodsShown {
    pub node: i32,
    pub good: i32,
    pub quantity: i32,
    pub counted: i64,
    pub turn: i32,
}

/// The nation in which the player stands at a place, for an order of so many units.
fn nation_here(ctx: &SimContext, good: i32, quantity: i32) -> Result<i32, Refusal> {
    if quantity <= 0 {
        return Err((Code::InvalidQuantity, "Quantity must be positive."));
    }
    if !known_good(ctx, good) {
        return Err((Code::Other, "Unknown good."));
    }
    if player(ctx).is_travelling() {
        return Err((Code::Travelling, "The player is travelling."));
    }
    let banks = ctx.services.get::<NodeBanks>();
    let nation = banks.nation_of(nodes(ctx), player(ctx).node);
    let nowhere = (Code::Other, "Goods are shown at a place of a nation.");
    (nation >= 0).then_some(nation).ok_or(nowhere)
}

fn is_treasure(ctx: &SimContext, good: i32) -> bool {
    let good = ctx.services.database.good(GoodId(good));
    good.tags.has(GoodTags::TREASURE)
}

fn verdict(filled: Result<impl Sized, Refusal>) -> CommandResult {
    filled.map_or_else(refuse, |_| CommandResult::Ok)
}

/// Puts goods of the cart on show where the player stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowGoods {
    pub good: i32,
    pub quantity: i32,
}

impl ShowGoods {
    /// The nation where the goods count and the units that can be shown.
    fn fill(&self, ctx: &SimContext) -> Result<(i32, i32), Refusal> {
        let nation = nation_here(ctx, self.good, self.quantity)?;
        if !is_treasure(ctx, self.good) && !shows(&ctx.services.database, self.good) {
            return Err((Code::Other, "Only fine goods and treasure are shown."));
        }
        let cargo = ctx.world.get::<CargoTable>();
        let units = cargo.untagged_quantity(PLAYER_CART, self.good);
        if units > 0 {
            let room = cargo.quantity_room(show_holder(player(ctx).node), self.good);
            if room <= 0 {
                return Err((Code::Other, "No more of this good can stand here."));
            }
            return Ok((nation, self.quantity.min(units).min(room)));
        }
        Err(if cargo.owned_quantity(PLAYER_CART, self.good) > 0 {
            let text = "This cargo was bought this turn: cancel the purchase instead.";
            (Code::CancelInstead, text)
        } else {
            (Code::NoStock, "The cart holds none of this good.")
        })
    }

    /// The goods leave the world, as those that are left on the way, and count lot by lot.
    fn use_up(&self, ctx: &mut SimContext, nation: i32, units: i32) {
        let cargo = ctx.world.get_mut::<CargoTable>();
        for lot in cargo.take_untagged(PLAYER_CART, self.good, units) {
            let named = is_named(&ctx.world, lot.mark);
            let host = Host::Player(nation);
            let (db, units) = (&ctx.services.database, i64::from(lot.units));
            count(&mut ctx.world, db, host, self.good, units, named);
            self.write_off(ctx, &lot);
        }
    }

    fn write_off(&self, ctx: &mut SimContext, lot: &CargoLot) {
        let (node, currency) = (player(ctx).node, local_continent(ctx) as i32);
        let units = i64::from(lot.units);
        metal_flows::destroy(&mut ctx.world, self.good, units);
        let key = CarryingLossKey {
            group: None,
            node,
            good: self.good,
            owner: Account::Player(currency),
            currency: lot.basis_currency.unwrap_or(currency),
            cause: CarryingLossCause::Shown,
        };
        let losses = &mut ctx.world.loss_evidence.carrying;
        losses.record(key, units, lot.basis);
    }
}

impl Command for ShowGoods {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        verdict(self.fill(ctx))
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((nation, quantity)) = self.fill(ctx) else {
            return;
        };
        let (node, turn) = (player(ctx).node, ctx.turn());
        let shown = |ctx: &SimContext| figure(&ctx.world, &ctx.services, Host::Player(nation));
        let before = shown(ctx);
        if is_treasure(ctx, self.good) {
            let cargo = ctx.world.get_mut::<CargoTable>();
            cargo.put_on_show(node, self.good, quantity);
        } else {
            self.use_up(ctx, nation, quantity);
        }
        let counted = shown(ctx) - before;
        ctx.events.publish(GoodsShown {
            node,
            good: self.good,
            quantity,
            counted,
            turn,
        });
    }
}

/// Takes treasure on show at the player's place back into the cart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeBackTreasure {
    pub good: i32,
    pub quantity: i32,
}

impl TakeBackTreasure {
    /// Where it stands and the units that the cart can take.
    fn fill(&self, ctx: &SimContext) -> Result<(i32, i32), Refusal> {
        nation_here(ctx, self.good, self.quantity)?;
        let show = show_holder(player(ctx).node);
        let held = ctx.world.get::<CargoTable>().quantity_of(show, self.good);
        let room = cart_room(ctx, self.good);
        if held <= 0 {
            Err((Code::NoStock, "None of this good is on show here."))
        } else if room <= 0 {
            Err((Code::CartFull, "The cart has no room."))
        } else {
            Ok((show, self.quantity.min(held).min(room)))
        }
    }
}

impl Command for TakeBackTreasure {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        verdict(self.fill(ctx))
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((show, units)) = self.fill(ctx) else {
            return;
        };
        let cargo = ctx.world.get_mut::<CargoTable>();
        cargo.move_player_lots(show, PLAYER_CART, self.good, units);
    }
}
