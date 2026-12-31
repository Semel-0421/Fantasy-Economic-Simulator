//! Guilds, land and roads (C# `Guilds.cs`, `Land.cs` and `Roads.cs` commands).
use super::facility::coins_at;
use super::support::{
    fail, fail_code, known_good, load_capacity, local_coins, local_continent, nodes, player,
};
use crate::agents::asset_prices::land_price;
use crate::agents::cargo::{guild_hall_holder, CargoCapacity, CargoTable, PLAYER_CART};
use crate::agents::groups::{GroupTable, GuildMembershipTable, KIND_GUILD};
use crate::agents::land::LandState;
use crate::agents::plots::{plot_for, take_plot, Plot};
use crate::agents::regional_guilds::{guild_region, halls_of};
use crate::agents::road_works::RoadPlan;
use crate::agents::sites::{can_supply, open_site, orders::promised};
use crate::commands::{Command, CommandResult, RejectCode as Code};
use crate::context::SimContext;
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::roads::MAX_CONDITION;
use crate::world::{
    NodeTable, RoadState, RouteTable, TileGround, TileWorks, Way, Work, WorkHolder,
};
use fes_core::WorldLevel;

/// The player joined or renewed a guild (C# `GuildJoined`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GuildJoined {
    pub guild: i32,
    pub expires_turn: i32,
    pub fee: i64,
}

impl GuildMembershipTable {
    /// C# `Find`.
    pub fn find(&self, guild: i32) -> Option<usize> {
        (0..self.count()).find(|&r| self.guild[r] == guild)
    }

    /// C# `IsMember`.
    pub fn is_member(&self, guild: i32, turn: i32) -> bool {
        self.find(guild)
            .is_some_and(|r| turn < self.expires_turn[r])
    }

    /// C# `Extend`: adds a year, counted from the current expiry when still valid.
    pub fn extend(&mut self, guild: i32, turn: i32) {
        let year = crate::clock::WEEKS_PER_YEAR;
        match self.find(guild) {
            None => {
                self.guild.push(guild);
                self.expires_turn.push(turn + year);
            }
            Some(r) => self.expires_turn[r] = turn.max(self.expires_turn[r]) + year,
        }
    }
}

/// C# `PlayerGuild.Check`.
fn guild_check(ctx: &SimContext, guild: i32) -> Option<&'static str> {
    let groups = ctx.world.get::<GroupTable>();
    if guild < 0 || guild as usize >= groups.count() || groups.kind[guild as usize] != KIND_GUILD {
        return Some("Unknown guild.");
    }
    let (p, nodes) = (player(ctx), nodes(ctx));
    let here = !p.is_travelling()
        && nodes.level_of(p.node) == WorldLevel::City
        && guild_region(nodes, p.node) == groups.node[guild as usize];
    (!here).then_some("Guilds are joined in a city of their region.")
}

/// Joins or renews a guild in any city of its region (C# `JoinGuildCommand`, DEC-056).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinGuild {
    pub guild: i32,
}

impl Command for JoinGuild {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if let Some(e) = guild_check(ctx, self.guild) {
            return fail(e);
        }
        if local_coins(ctx) >= ctx.services.database.config.guild_fee {
            CommandResult::Ok
        } else {
            fail_code(Code::NoFunds, &[], "Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let fee = ctx.services.database.config.guild_fee;
        let turn = ctx.turn();
        let payer = Account::Player(local_continent(ctx) as i32);
        transfer(
            &mut ctx.world,
            payer,
            Account::Group(self.guild),
            fee,
            TransferKind::Fee,
        );
        let m = ctx.world.get_mut::<GuildMembershipTable>();
        m.extend(self.guild, turn);
        let expires_turn = m.find(self.guild).map_or(0, |r| m.expires_turn[r]);
        ctx.events.publish(GuildJoined {
            guild: self.guild,
            expires_turn,
            fee,
        });
    }
}

/// An immediate transfer between the cart and the player's guild warehouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GuildHallCargoMoved {
    pub guild: i32,
    pub good: i32,
    pub to_hall: bool,
    pub requested: i32,
    pub moved: i32,
    pub source_before: i32,
    pub source_after: i32,
    pub destination_after: i32,
}

/// Moves goods between the cart and the guild hall of the player's city (C#
/// `MoveGuildHallCargoCommand`, DEC-057).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveGuildHallCargo {
    pub guild: i32,
    pub good: i32,
    pub quantity: i32,
    pub to_hall: bool,
}

impl MoveGuildHallCargo {
    fn ends(&self, ctx: &SimContext) -> (i32, i32) {
        let hall = guild_hall_holder(player(ctx).node);
        if self.to_hall {
            (PLAYER_CART, hall)
        } else {
            (hall, PLAYER_CART)
        }
    }

    fn fill(&self, ctx: &SimContext) -> i32 {
        let cargo = ctx.world.get::<CargoTable>();
        let markets = ctx.world.get::<MarketStore>();
        let config = &ctx.services.database.config;
        let (from, to) = self.ends(ctx);
        let capacity = if self.to_hall {
            CargoCapacity {
                max_weight: config.guild_hall_max_weight,
                max_size: config.guild_hall_max_size,
            }
        } else {
            load_capacity(ctx)
        };
        let held = cargo.quantity_of(from, self.good);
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

impl Command for MoveGuildHallCargo {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.quantity <= 0 {
            return fail("Quantity must be positive.");
        }
        if !known_good(ctx, self.good) {
            return fail("Unknown good.");
        }
        if let Some(e) = guild_check(ctx, self.guild) {
            return fail(e);
        }
        if !ctx
            .world
            .get::<GuildMembershipTable>()
            .is_member(self.guild, ctx.turn())
        {
            return fail("Only members use the guild hall.");
        }
        let groups = ctx.world.get::<GroupTable>();
        if !halls_of(nodes(ctx), self.guild, groups).contains(&player(ctx).node) {
            return fail("Only the merchant guild has a hall.");
        }
        if self.fill(ctx) > 0 {
            CommandResult::Ok
        } else {
            fail("Nothing to move, or no room.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let moved = self.fill(ctx);
        let (from, to) = self.ends(ctx);
        let cargo = ctx.world.get_mut::<CargoTable>();
        let source_before = cargo.quantity_of(from, self.good);
        cargo.move_player_lots(from, to, self.good, moved);
        ctx.events.publish(GuildHallCargoMoved {
            guild: self.guild,
            good: self.good,
            to_hall: self.to_hall,
            requested: self.quantity,
            moved,
            source_before,
            source_after: cargo.quantity_of(from, self.good),
            destination_after: cargo.quantity_of(to, self.good),
        });
    }
}

fn households_of(nodes: &NodeTable, node: i32) -> usize {
    if nodes.absorbed() {
        nodes.core[node as usize] as usize
    } else {
        node as usize
    }
}

fn plot_price(ctx: &SimContext, node: i32) -> i64 {
    land_price(
        &ctx.world,
        nodes(ctx),
        &ctx.services.database.config,
        node as usize,
    )
}

/// The plot the player could buy at `node`.
fn plot_on_sale(ctx: &SimContext, node: i32) -> Option<Plot> {
    let config = &ctx.services.database.config;
    let buyer = Account::Player(local_continent(ctx) as i32);
    plot_for(&ctx.world, (nodes(ctx), config), node, buyer)
}

/// Buys an offered plot where the player stands (C# `BuyPlotCommand`, DEC-128).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyPlot;

impl Command for BuyPlot {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let p = player(ctx);
        if p.is_travelling() {
            return fail_code(Code::Travelling, &[], "The player is travelling.");
        }
        let Some(plot) = plot_on_sale(ctx, p.node) else {
            return fail("No land is for sale here.");
        };
        if coins_at(ctx, p.node) >= plot.cost() {
            CommandResult::Ok
        } else {
            fail_code(Code::NoFunds, &[], "Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let n = player(ctx).node;
        let Some(plot) = plot_on_sale(ctx, n) else {
            return;
        };
        let payer = Account::Player(local_continent(ctx) as i32);
        let place = (
            ctx.services.get::<NodeTable>(),
            &ctx.services.database.config,
        );
        if take_plot(
            &mut ctx.world,
            place,
            plot,
            n,
            payer,
            TransferKind::Purchase,
        )
        .is_some()
        {
            let land = ctx.world.get_mut::<LandState>();
            land.used[n as usize] -= 1;
            land.player_plots[n as usize] += 1;
        }
    }
}

/// Sells a plot back to the households where the player stands (C# `SellPlotCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellPlot;

impl Command for SellPlot {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let p = player(ctx);
        if p.is_travelling() {
            return fail("The player is travelling.");
        }
        if ctx.world.get::<LandState>().player_plots[p.node as usize] <= 0 {
            return fail("The player holds no land here.");
        }
        let cash = ctx.world.get::<HouseholdCash>().cash[households_of(nodes(ctx), p.node)];
        if cash >= plot_price(ctx, p.node) {
            CommandResult::Ok
        } else {
            fail("No one here can pay for it.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let n = player(ctx).node;
        let price = plot_price(ctx, n);
        let payee = Account::Player(local_continent(ctx) as i32);
        transfer(
            &mut ctx.world,
            Account::Households(n),
            payee,
            price,
            TransferKind::Purchase,
        );
        ctx.world.get_mut::<LandState>().player_plots[n as usize] -= 1;
    }
}

/// Commissions a road to a neighbour (C# `BuildRoadCommand`, DEC-061): on tiles one over the open
/// ground of the way, or paving where the whole way is road; else paving of the route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildRoad {
    pub destination: i32,
}

impl BuildRoad {
    /// What there is to build on tiles.
    fn plan(ctx: &SimContext, route: usize) -> Option<RoadPlan> {
        let way = &ctx.services.get::<RouteTable>().entry(route)?.tiles;
        RoadPlan::road(way, ctx.world.get(), &ctx.services.database.config)
    }

    /// A road is being built there, and it is paved.
    fn state(ctx: &SimContext, route: usize) -> (bool, bool) {
        if let Some(entry) = ctx.services.get::<RouteTable>().entry(route) {
            let begun = ctx.world.get::<TileWorks>().is_road_begun(&entry.tiles);
            return (begun, Self::plan(ctx, route).is_none());
        }
        let roads = ctx.world.get::<RoadState>();
        let whole = roads.condition[route] == MAX_CONDITION;
        (roads.build_done_turn[route] >= 0, whole)
    }

    fn begin_on_tiles(ctx: &mut SimContext, plan: RoadPlan, ends: (i32, i32), done: i32) {
        if let Some(ground) = TileGround::of(&ctx.services) {
            let work = ground.work(plan.kind, plan.tiles, WorkHolder::Player, ends, done);
            open_site(&mut ctx.world, &ctx.services, work);
        }
    }

    /// K-j: whether the material of what is built on tiles can come to its start.
    fn has_material(ctx: &SimContext, route: usize) -> bool {
        let from = ctx.services.get::<RouteTable>().from[route];
        Self::plan(ctx, route)
            .is_none_or(|plan| can_supply(&ctx.world, &ctx.services, from, plan.kind))
    }

    /// What the player's works under way still need of the coins of this continent (K-g).
    fn promised(ctx: &SimContext) -> i64 {
        let continent = &nodes(ctx).continent;
        let here = local_continent(ctx) as i32;
        let own = |work: &Work| {
            work.holder == WorkHolder::Player && continent[work.from as usize] == here
        };
        promised(&ctx.world, own)
    }

    /// The base cost used for eligibility, and whether the road is paid week by week.
    pub fn quote(&self, ctx: &SimContext) -> Option<(i64, bool)> {
        let route = ctx.services.get::<RouteTable>().between(
            player(ctx).node,
            self.destination,
            Way::Land,
        )?;
        Some((Self::cost(ctx, route), Self::plan(ctx, route).is_some()))
    }

    fn cost(ctx: &SimContext, route: usize) -> i64 {
        if let Some(plan) = Self::plan(ctx, route) {
            return plan.price;
        }
        ctx.services.database.config.road_build_cost_per_turn
            * i64::from(ctx.services.get::<RouteTable>().travel_turns[route])
    }
}

impl Command for BuildRoad {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let p = player(ctx);
        if p.is_travelling() {
            return fail("Roads are commissioned on the spot, not on the road.");
        }
        let routes = ctx.services.get::<RouteTable>();
        let known = self.destination >= 0 && (self.destination as usize) < nodes(ctx).count();
        let route = known.then(|| routes.trip(p.node, self.destination, None));
        let Some(r) = route.flatten() else {
            return fail("No route to destination.");
        };
        if routes.is_water(r) {
            return fail("Water routes cannot be paved.");
        }
        if routes.is_trail(r) && !routes.on_tiles() {
            return fail_code(Code::Other, &[], "A trail cannot be paved.");
        }
        let (is_begun, is_paved) = Self::state(ctx, r);
        if is_begun {
            return fail("A road is already being built there.");
        }
        if is_paved {
            return fail("The road is already paved.");
        }
        if !Self::has_material(ctx, r) {
            return fail_code(Code::Other, &[], "No market in reach sells the material.");
        }
        if local_coins(ctx) >= Self::cost(ctx, r) + Self::promised(ctx) {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let node = player(ctx).node;
        let routes = ctx.services.get::<RouteTable>();
        let Some(route) = routes.between(node, self.destination, Way::Land) else {
            return;
        };
        let back = routes.between(self.destination, node, Way::Land);
        let done = ctx.turn() + ctx.services.database.config.road_build_weeks;
        if let Some(plan) = Self::plan(ctx, route) {
            return Self::begin_on_tiles(ctx, plan, (node, self.destination), done);
        }
        let cost = Self::cost(ctx, route);
        let continent = local_continent(ctx) as i32;
        let paid = transfer(
            &mut ctx.world,
            Account::Player(continent),
            Account::Households(node),
            cost,
            TransferKind::Purchase,
        );
        ctx.events.publish(crate::agents::sites::PlayerRoadWeek {
            from: node,
            to: self.destination,
            continent,
            paid,
            reserved: 0,
            estimate: cost,
            remaining: 0,
            steps: 0,
            weeks: ctx.services.database.config.road_build_weeks,
            given_up: false,
            staged: false,
            turn: ctx.turn(),
        });
        let roads = ctx.world.get_mut::<RoadState>();
        roads.build_done_turn[route] = done;
        if let Some(back) = back.filter(|&back| roads.build_done_turn[back] < 0) {
            roads.build_done_turn[back] = done;
        }
    }
}
