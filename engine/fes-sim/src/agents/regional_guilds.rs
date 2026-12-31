//! Guilds belong to a region (regional guilds design 8.1, 8.2): a craft guild for each trade worked
//! there, and one merchant guild. The node of a guild's row is its region.
pub mod books;
pub mod names;
pub mod types;

use super::banks::sync_group_claims;
use super::dispositions::draw_new;
use super::facilities::{FacilityTable, OWNER_BANK, OWNER_PLAYER};
use super::groups::{city_of, GroupTable, GuildMembershipTable, KIND_GUILD, KIND_STATE_ENTERPRISE};
use crate::context::Services;
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use std::collections::{BTreeMap, BTreeSet};

/// The `category` of a merchant guild.
pub const MERCHANT_TRADE: i32 = -1;

/// The region of a place, or its nation where it lies in none.
pub fn guild_region(nodes: &NodeTable, node: i32) -> i32 {
    let region = nodes.ancestor_at(node, WorldLevel::Region);
    if region >= 0 {
        region
    } else {
        nodes.ancestor_at(node, WorldLevel::Nation)
    }
}

/// The trade of a type: the category of what it makes first, the same in every era. -1 for a type
/// that makes nothing.
pub fn trade_of(db: &GameDatabase, def_index: i32) -> i32 {
    let made = db.starting_recipe(def_index).outputs.first();
    made.map_or(-1, |line| db.good(line.good).category_index)
}

impl GroupTable {
    pub fn is_craft_guild(&self, group: usize) -> bool {
        self.kind[group] == KIND_GUILD && self.category[group] != MERCHANT_TRADE
    }

    pub fn is_merchant_guild(&self, group: usize) -> bool {
        self.kind[group] == KIND_GUILD && self.category[group] == MERCHANT_TRADE
    }

    /// The merchant guild of a region: `GuildIndex::merchants` for a single question.
    pub fn merchant_guild_of(&self, region: i32) -> Option<i32> {
        let found =
            (0..self.count()).find(|&g| self.node[g] == region && self.is_merchant_guild(g));
        found.map(|g| g as i32)
    }

    /// Whether each group stands at a place, and each guild at a region or a nation, one for a trade.
    pub(super) fn is_placed(&self, nodes: &NodeTable) -> bool {
        let places = 0..nodes.count() as i32;
        let mut guilds = BTreeSet::new();
        (0..self.count()).all(|g| {
            let (node, trade) = (self.node[g], self.category[g]);
            let is_guild = self.kind[g] == KIND_GUILD;
            places.contains(&node)
                && (!is_guild
                    || trade >= MERCHANT_TRADE
                        && guild_region(nodes, node) == node
                        && guilds.insert((node, trade)))
        })
    }

    /// Whether a guild recommends for a trade: its own, or for the merchants each trade with a craft
    /// guild in the region.
    pub fn recommends(&self, guild: usize, trade: i32) -> bool {
        if self.is_craft_guild(guild) {
            return self.category[guild] == trade;
        }
        (0..self.count()).any(|g| {
            self.is_craft_guild(g) && (self.node[g], self.category[g]) == (self.node[guild], trade)
        })
    }
}

/// The cities whose hall a guild keeps: all of its region, none for a craft guild.
pub fn halls_of(nodes: &NodeTable, guild: i32, groups: &GroupTable) -> Vec<i32> {
    if !groups.is_merchant_guild(guild as usize) {
        return Vec::new();
    }
    let start = nodes.level_start(WorldLevel::City);
    let cities = start..start + nodes.level_count(WorldLevel::City);
    let region = groups.node[guild as usize];
    cities
        .filter(|&city| guild_region(nodes, city) == region)
        .collect()
}

/// The guilds by region and trade, the first of rows that share both. Read once for a pass that adds
/// no guild.
pub struct GuildIndex(BTreeMap<(i32, i32), i32>);

impl GuildIndex {
    pub fn of(groups: &GroupTable) -> Self {
        let mut guilds = BTreeMap::new();
        for g in (0..groups.count()).filter(|&g| groups.kind[g] == KIND_GUILD) {
            let place = (groups.node[g], groups.category[g]);
            guilds.entry(place).or_insert(g as i32);
        }
        Self(guilds)
    }

    pub fn craft(&self, region: i32, trade: i32) -> Option<i32> {
        let guild = self.0.get(&(region, trade)).copied();
        guild.filter(|_| trade != MERCHANT_TRADE)
    }

    pub fn merchants(&self, region: i32) -> Option<i32> {
        self.0.get(&(region, MERCHANT_TRADE)).copied()
    }

    /// The guild that receives an order for a good at a place: the craft guild of its trade in the
    /// region, or the merchants where the region has none (RB1).
    pub fn receiver(
        &self,
        (nodes, db): (&NodeTable, &GameDatabase),
        node: i32,
        good: i32,
    ) -> Option<i32> {
        let region = guild_region(nodes, node);
        let craft = self.craft(region, db.goods[good as usize].category_index);
        craft.or_else(|| self.merchants(region))
    }

    /// The craft guild a facility belongs to (CG2). State enterprises and facilities in the hands of
    /// a bank stand outside; the player's facility belongs while the player pays that guild's yearly
    /// fee.
    pub fn member_of(
        &self,
        world: &WorldState,
        (nodes, db): (&NodeTable, &GameDatabase),
        facility: usize,
    ) -> Option<i32> {
        let facilities = world.get::<FacilityTable>();
        let owner = facilities.group[facility];
        let kind = world.get::<GroupTable>().kind.get(owner as usize);
        let holder = facilities.owner[facility];
        if kind == Some(&KIND_STATE_ENTERPRISE) || holder == OWNER_BANK {
            return None;
        }
        let region = guild_region(nodes, facilities.node[facility]);
        let guild = self.craft(region, trade_of(db, facilities.def_index[facility]))?;
        let pays = || {
            let turn = world.get::<SimClock>().turn;
            world.get::<GuildMembershipTable>().is_member(guild, turn)
        };
        (holder != OWNER_PLAYER || pays()).then_some(guild)
    }
}

/// `GuildIndex::member_of` for a single question.
pub fn member_of(world: &WorldState, services: &Services, facility: usize) -> Option<i32> {
    let data = (services.get::<NodeTable>(), &*services.database);
    GuildIndex::of(world.get::<GroupTable>()).member_of(world, data, facility)
}

/// CG1: the region of the workshop gets a guild of its trade, without coins, where it has none. As on
/// the first day it does not matter who holds the workshop: a state's works bring one too. Its type
/// is drawn with it, for an order of the same week.
pub(super) fn found_craft_guild(world: &mut WorldState, services: &Services, facility: usize) {
    let (nodes, db) = (services.get::<NodeTable>(), &services.database);
    let facilities = world.get::<FacilityTable>();
    let region = guild_region(nodes, facilities.node[facility]);
    let trade = trade_of(db, facilities.def_index[facility]);
    let groups = world.get_mut::<GroupTable>();
    if region >= 0
        && trade != MERCHANT_TRADE
        && GuildIndex::of(groups).craft(region, trade).is_none()
    {
        groups.add(KIND_GUILD, region, trade, 0, false);
        sync_group_claims(world);
        let seed = world.get::<SimClock>().seed;
        draw_new(world, seed, nodes.count(), &db.config.dispositions);
    }
}

/// The guilds of the first day by region and trade, with their coins (MG4). Each trade made in a
/// city brings one start sum to its region: a part goes to the merchant guild and the rest to the
/// trade's guild, or to the merchants too where the trade is nobody's first.
pub(super) fn opening_guilds(
    nodes: &NodeTable,
    db: &GameDatabase,
    facilities: &FacilityTable,
) -> BTreeMap<(i32, i32), i64> {
    let rows = 0..facilities.count();
    let settled = (0..nodes.count() as i32).filter(|&n| nodes.level_of(n) >= WorldLevel::Region);
    let merchants = settled
        .chain(facilities.node.iter().copied())
        .map(|node| (guild_region(nodes, node), MERCHANT_TRADE));
    let crafts = rows.clone().map(|f| {
        let region = guild_region(nodes, facilities.node[f]);
        (region, trade_of(db, facilities.def_index[f]))
    });
    let known = merchants.chain(crafts).filter(|&(region, _)| region >= 0);
    let mut guilds: BTreeMap<_, _> = known.map(|guild| (guild, 0)).collect();
    let made: BTreeSet<(i32, i32)> = rows
        .flat_map(|f| {
            let city = city_of(nodes, facilities.node[f]);
            let outputs = &facilities.recipe_of(db, f).outputs;
            outputs
                .iter()
                .map(move |line| (city, db.good(line.good).category_index))
        })
        .filter(|&(city, _)| city >= 0)
        .collect();
    let start = db.config.group_start_cash[KIND_GUILD as usize];
    let for_crafts = start * (1000 - db.config.regional.guild_merchant_start_permille) / 1000;
    for (city, trade) in made {
        let region = guild_region(nodes, city);
        let mut rest = start;
        if let Some(craft) = guilds.get_mut(&(region, trade)) {
            *craft += for_crafts;
            rest -= for_crafts;
        }
        if let Some(merchants) = guilds.get_mut(&(region, MERCHANT_TRADE)) {
            *merchants += rest;
        }
    }
    guilds
}
