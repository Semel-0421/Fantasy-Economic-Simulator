//! The player's side of the request board (economy-flow spec 6.6): take a lot with a bond, and
//! let a facility post requests. Delivery needs no command: standing at the poster's node with the
//! goods in the cart, the weekly step hands them over (`agents::requests::player`).
use super::support::{fail, local_coins, nodes, player};
use crate::agents::facilities::{FacilityTable, OWNER_PLAYER};
use crate::agents::regional_guilds::GuildIndex;
use crate::agents::requests::player::PLAYER_GROUP;
use crate::agents::requests::settle::poster_account;
use crate::agents::requests::{settle, Poster, Request, RequestBoard, Take};
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::stats::{transfer_to_buffer, Account, Record, TransferKind};
use crate::world::{RoadDistances, WorldState};

/// Reserves a lot of `quantity` units of a request (by its stable id) and pledges the bond out of
/// the local coins; the player delivers by being at the poster's node with the goods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeRequest {
    pub request: i32,
    pub quantity: i64,
}

/// Turns from the settlement the player stands in; None without a way or on the road.
pub fn turns_away(ctx: &SimContext, node: i32) -> Option<i32> {
    let p = player(ctx);
    let roads = ctx.services.get::<RoadDistances>();
    roads.turns(p.node, node).filter(|_| !p.is_travelling())
}

/// Whether the player can take entry `r` of the board from where the player stands. The bond and
/// the reward are coins of the poster's continent, so the player goes there first.
pub fn take_here(ctx: &SimContext, r: usize) -> Take {
    let board = ctx.world.get::<RequestBoard>();
    let (from, q) = (player(ctx).node, board.requests()[r]);
    let to = q.node;
    let Some(turns) = turns_away(ctx, to) else {
        return Take::NoWay;
    };
    let continent = &nodes(ctx).continent;
    if continent[from as usize] != continent[to as usize] {
        return Take::TooFar(turns);
    }
    let reach = ctx.services.database.config.request_reach_turns;
    let roads = ctx.services.get();
    match board.take_from(r, roads, from, ctx.turn(), reach) {
        Take::MembersFirst(_) if is_member(ctx, q.guild) => board.way_from(r, roads, from, reach),
        take => take,
    }
}

/// Whether the player posted it, by a workshop or a site.
pub(crate) fn is_own(world: &WorldState, poster: Poster) -> bool {
    match poster {
        Poster::Facility(f) => world.get::<FacilityTable>().owner[f as usize] == OWNER_PLAYER,
        Poster::Town(_) => false,
        Poster::Site(_) => matches!(poster_account(world, poster, -1), Account::Player(_)),
    }
}

/// Whether the player has a workshop in the guild.
fn is_member(ctx: &SimContext, guild: i32) -> bool {
    let guilds = GuildIndex::of(ctx.world.get());
    let data = (nodes(ctx), &*ctx.services.database);
    let facilities = ctx.world.get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| facilities.owner[f] == OWNER_PLAYER && facilities.level[f] > 0)
        .any(|f| guilds.member_of(&ctx.world, data, f) == Some(guild))
}

fn sea_weeks(ctx: &SimContext) -> i32 {
    ctx.services.database.config.regional.board_sea_weeks as i32
}

/// The entries the player reads, wherever the player is.
pub fn read_entries(ctx: &SimContext) -> impl Iterator<Item = usize> + '_ {
    let board = ctx.world.get::<RequestBoard>();
    board.seen_from(nodes(ctx), player(ctx).node, ctx.turn(), sea_weeks(ctx))
}

fn is_known(ctx: &SimContext, q: &Request) -> bool {
    q.is_seen(nodes(ctx), player(ctx).node, ctx.turn(), sea_weeks(ctx))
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
        let known = board
            .find_id(self.request)
            .filter(|&r| is_known(ctx, &board.requests()[r]));
        let r = known.ok_or("Unknown request.")?;
        let q = board.requests()[r];
        if ctx.turn() >= q.deadline {
            return Err("The request is past its deadline.");
        }
        if q.open < self.quantity {
            return Err("The request does not have that many units open.");
        }
        if is_own(&ctx.world, q.poster) {
            return Err("This is your own request.");
        }
        if let Some(why) = take_here(ctx, r).refusal() {
            return Err(why);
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
        let node = ctx.world.get::<RequestBoard>().requests()[r].node;
        let took = ctx.world.get_mut::<RequestBoard>().take_lot(
            r,
            PLAYER_GROUP,
            self.quantity,
            0,
            continent,
        );
        if took {
            let turn = ctx.turn();
            let mut held = 0;
            transfer_to_buffer(
                &mut ctx.world,
                Record {
                    payer: Account::Player(continent),
                    payee: Account::request_pending(node),
                    amount: bond,
                    kind: TransferKind::Deposit,
                    turn,
                },
                &mut held,
            );
            ctx.world
                .get_mut::<RequestBoard>()
                .set_lot_bond(PLAYER_GROUP, held);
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
        if player(ctx).is_travelling() {
            return super::support::fail_code(
                crate::RejectCode::Travelling,
                &[],
                "Facility settings require a settlement.",
            );
        }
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
