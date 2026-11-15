//! The player's side of the request board (economy-flow spec 6.6): take a lot with a bond, and
//! let a facility post requests. Delivery needs no command: standing at the poster's node with the
//! goods in the cart, the weekly step hands them over (`agents::requests::player`).
use super::support::{change_local_coins, fail, local_coins, nodes, player};
use crate::agents::facilities::{FacilityTable, OWNER_PLAYER};
use crate::agents::requests::player::PLAYER_GROUP;
use crate::agents::requests::{settle, Poster, RequestBoard};
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::world::RoadDistances;

/// Reserves a lot of `quantity` units of a request (by its stable id) and pledges the bond out of
/// the local coins; the player delivers by being at the poster's node with the goods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeRequest {
    pub request: i32,
    pub quantity: i64,
}

/// How far the player's node is from a request by road, when the player may take it: at the
/// request's continent and within `request.reach_turns`.
pub fn turns_to(ctx: &SimContext, node: i32) -> Option<i32> {
    let p = player(ctx);
    let nodes = nodes(ctx);
    if nodes.continent[p.node as usize] != nodes.continent[node as usize] {
        return None;
    }
    let reach = ctx.services.database.config.request_reach_turns;
    ctx.services
        .get::<RoadDistances>()
        .turns(p.node, node)
        .filter(|&t| t <= reach)
}

impl TakeRequest {
    /// The request index and its bond, or why the lot cannot be taken.
    fn plan(&self, ctx: &SimContext) -> Result<(usize, i64), &'static str> {
        if self.quantity <= 0 {
            return Err("Quantity must be positive.");
        }
        if player(ctx).is_travelling() {
            return Err("Cannot take a request while travelling.");
        }
        let board = ctx.world.get::<RequestBoard>();
        if board.player_lot().is_some() {
            return Err("You already hold a lot.");
        }
        let r = board.find_id(self.request).ok_or("Unknown request.")?;
        let q = board.requests()[r];
        if ctx.turn() >= q.deadline {
            return Err("The request is past its deadline.");
        }
        if q.open < self.quantity {
            return Err("The request does not have that many units open.");
        }
        if let Poster::Facility(f) = q.poster {
            if ctx.world.get::<FacilityTable>().owner[f as usize] == OWNER_PLAYER {
                return Err("This is your own request.");
            }
        }
        if turns_to(ctx, q.node).is_none() {
            return Err("The request is out of reach.");
        }
        let bond = RequestBoard::bond_for(
            ctx.services.database.config.request_bond_permille,
            q.reward,
            self.quantity,
        );
        if local_coins(ctx) < bond {
            return Err("Not enough coins for the bond.");
        }
        Ok((r, bond))
    }
}

impl Command for TakeRequest {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match self.plan(ctx) {
            Ok(_) => CommandResult::Ok,
            Err(e) => fail(e),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((r, bond)) = self.plan(ctx) else {
            return;
        };
        let continent = super::support::local_continent(ctx) as i32;
        let took = ctx.world.get_mut::<RequestBoard>().take_lot(
            r,
            PLAYER_GROUP,
            self.quantity,
            bond,
            continent,
        );
        if took {
            change_local_coins(ctx, -bond);
        }
    }
}

/// Lets a facility the player owns post requests (or stops it and withdraws what it posted).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetFacilityRequests {
    pub facility: i32,
    pub on: bool,
}

impl Command for SetFacilityRequests {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let facilities = ctx.world.get::<FacilityTable>();
        if self.facility < 0 || self.facility as usize >= facilities.count() {
            return fail("Unknown facility.");
        }
        if facilities.owner[self.facility as usize] != OWNER_PLAYER {
            return fail("Facility is not owned by the player.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        if self.on {
            ctx.world
                .get_mut::<RequestBoard>()
                .set_opted_in(self.facility, true);
        } else {
            let turn = ctx.turn();
            settle::withdraw_facility(
                &mut ctx.world,
                &mut ctx.events,
                turn,
                self.facility as usize,
            );
            ctx.world
                .get_mut::<RequestBoard>()
                .set_opted_in(self.facility, false);
        }
    }
}
