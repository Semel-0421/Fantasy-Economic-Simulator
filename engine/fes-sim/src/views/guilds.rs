//! What a guild shows besides its type (regional guilds design V3).
use crate::agents::merchants::exits::dormancy::is_dormant;
use crate::agents::regional_guilds::books::GuildBooks;
use crate::agents::regional_guilds::GuildIndex;
use crate::agents::requests::tally::FILLED;
use crate::agents::requests::RequestBoard;
use crate::agents::{AgentTable, FacilityTable, GroupTable, GuildMembershipTable};
use crate::context::SimContext;
use crate::world::NodeTable;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GuildFacts {
    pub region: i32,
    /// The goods category of its craft; -1 for the merchants of the region.
    pub trade: i32,
    /// The open workshops of a craft, or merchants with the player among them.
    pub members: i32,
    /// Orders on the board that the guild received, and the units nobody has taken yet.
    pub orders_open: i32,
    pub units_open: i64,
    /// Units brought in this year.
    pub units_filled: i64,
    /// The base goods it has a name for.
    pub names: Vec<i32>,
    /// A closed guild whose members do not come first in this year.
    pub first_right_off: bool,
}

/// The members and the orders of every guild, counted once for a view.
pub(super) struct GuildRolls<'a> {
    groups: &'a GroupTable,
    books: &'a GuildBooks,
    members: BTreeMap<i32, i32>,
    /// Entries, and their free units.
    orders: BTreeMap<i32, (i32, i64)>,
}

impl<'a> GuildRolls<'a> {
    pub(super) fn of(ctx: &'a SimContext) -> Self {
        let mut orders = BTreeMap::new();
        for entry in ctx.world.get::<RequestBoard>().requests() {
            if entry.is_live() {
                let sums: &mut (i32, i64) = orders.entry(entry.guild).or_default();
                *sums = (sums.0 + 1, sums.1 + entry.open);
            }
        }
        let mut members = BTreeMap::new();
        for guild in workshops(ctx).chain(merchants(ctx)).chain(player(ctx)) {
            *members.entry(guild).or_insert(0) += 1;
        }
        Self {
            groups: ctx.world.get(),
            books: ctx.world.get(),
            members,
            orders,
        }
    }

    pub(super) fn facts(&self, guild: i32) -> GuildFacts {
        let row = guild as usize;
        let (orders_open, units_open) = self.orders.get(&guild).copied().unwrap_or_default();
        let names = self.books.names.iter();
        let own = names.filter(|name| name.is_held() && name.guild == guild);
        GuildFacts {
            region: self.groups.node[row],
            trade: self.groups.category[row],
            members: self.members.get(&guild).copied().unwrap_or(0),
            orders_open,
            units_open,
            units_filled: self.books.units.get(row).map_or(0, |units| units[FILLED]),
            names: own.map(|name| name.good).collect(),
            first_right_off: self.books.right_off.get(row).is_some_and(|&off| off),
        }
    }
}

/// The craft guild of each open workshop.
fn workshops(ctx: &SimContext) -> impl Iterator<Item = i32> + '_ {
    let guilds = GuildIndex::of(ctx.world.get());
    let data = (ctx.services.get::<NodeTable>(), &*ctx.services.database);
    let table = ctx.world.get::<FacilityTable>();
    let open = (0..table.count()).filter(|&f| table.level[f] > 0);
    open.filter_map(move |f| guilds.member_of(&ctx.world, data, f))
}

/// The guild of each merchant who still trades.
fn merchants(ctx: &SimContext) -> impl Iterator<Item = i32> + '_ {
    let groups = ctx.world.get::<GroupTable>();
    let joined = ctx.world.get::<AgentTable>().association.iter().enumerate();
    let trading = joined.filter(|&(row, _)| !is_dormant(&ctx.world, row as i32));
    let guilds = trading.map(|(_, &group)| group);
    guilds.filter(|&group| group >= 0 && groups.is_merchant_guild(group as usize))
}

/// The merchant guilds the player has paid.
fn player(ctx: &SimContext) -> impl Iterator<Item = i32> + '_ {
    let groups = ctx.world.get::<GroupTable>();
    let fees = ctx.world.get::<GuildMembershipTable>();
    let guilds = (0..groups.count()).filter(|&g| groups.is_merchant_guild(g));
    let guilds = guilds.map(|g| g as i32);
    guilds.filter(|&guild| fees.is_member(guild, ctx.turn()))
}
