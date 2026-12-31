//! Interest groups and the player's guild memberships, and the starting groups and owners (C#
//! `Groups.cs`: `GroupTable`, `GuildMembershipTable`, `GroupDirectory`, `GroupSetup`).
use super::cargo::{guild_hall_city, CargoTable};
use super::columns::native_table;
use super::companies::company_is_open;
use super::facilities::{FacilityTable, OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use super::merchants::AgentTable;
use super::regional_guilds::opening_guilds;
use crate::stats::{inventory::owner_group, Account};
use crate::world::{NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, IndustryTier, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
use fes_data::SimulationConfig;
use std::collections::{BTreeSet, HashMap};

/// C# `GroupKind`.
pub const KIND_COMPANY: u8 = 0;
pub const KIND_GUILD: u8 = 1;
pub const KIND_STATE_ENTERPRISE: u8 = 2;
pub const KIND_PRIVATE_ENTERPRISE: u8 = 3;
pub const KIND_WHOLESALER: u8 = 4;
pub const KIND_TRADING_COMPANY: u8 = 5;
pub const KIND_CARRIER: u8 = 6;
/// A liquidated company keeps its account ID for history and surviving receivables.
pub const KIND_CLOSED_COMPANY: u8 = 7;
/// A memberless company that still has assets or claims to settle.
pub const KIND_COMPANY_ESTATE: u8 = 8;
/// The two private banks of a nation (Plan 4a): its cash is a bank's own capital.
pub const KIND_POSTAL_BANK: u8 = 9;
pub const KIND_TRADE_BANK: u8 = 10;
/// What a bankrupt merchant left: it sells its goods and pays its creditors, nothing else.
pub const KIND_MERCHANT_ESTATE: u8 = 11;
/// A founded company that winds up or is bankrupt; the book of companies says which.
pub const KIND_STOPPED_COMPANY: u8 = 12;

pub fn is_bank(kind: u8) -> bool {
    matches!(kind, KIND_POSTAL_BANK | KIND_TRADE_BANK)
}

pub(crate) fn business_blocked(world: &WorldState, actor: Account) -> bool {
    matches!(actor, Account::Facility(f) if crate::agents::facilities::closing::is_leaving(world,f as usize))
        || owner_blocked(world, actor)
}

fn owner_blocked(world: &WorldState, actor: Account) -> bool {
    let non_company_actor = match actor {
        Account::Facility(row) => world
            .try_get::<FacilityTable>()
            .is_some_and(|facilities| facilities.owner.get(row as usize) != Some(&OWNER_NPC)),
        Account::Merchant(row) => world
            .try_get::<AgentTable>()
            .is_some_and(|agents| agents.owner.get(row as usize) != Some(&OWNER_NPC)),
        _ => false,
    };
    if non_company_actor {
        return false;
    }
    owner_group(world, actor).is_some_and(|group| {
        world
            .try_get::<GroupTable>()
            .is_some_and(|groups| groups.blocks_new_business(group))
    })
}

/// As `business_blocked`, but the workshop of a stopped company works on until it is sold: it buys
/// what it needs and makes no new contract.
pub(crate) fn work_blocked(world: &WorldState, actor: Account) -> bool {
    let works_on = matches!(actor, Account::Facility(_))
        && owner_group(world, actor).is_some_and(|group| !company_is_open(world, group));
    !works_on && owner_blocked(world, actor)
}

/// Configured opening cash for established groups; unfunded kinds start at zero.
pub fn group_start_cash(config: &SimulationConfig, kind: u8) -> i64 {
    match kind {
        KIND_COMPANY | KIND_GUILD | KIND_STATE_ENTERPRISE | KIND_PRIVATE_ENTERPRISE => {
            config.group_start_cash[kind as usize]
        }
        _ => 0,
    }
}

/// An owner's habit toward aids (aid redesign 5.3): buys when the profit test passes.
pub const HABIT_CALCULATING: u8 = 0;
/// Buys whenever the aid is in stock and affordable.
pub const HABIT_CUSTOMARY: u8 = 1;
/// Never buys an aid.
pub const HABIT_FRUGAL: u8 = 2;
/// A row whose habit is not drawn yet; `GroupTable::draw_habits` draws it.
pub const HABIT_UNDRAWN: u8 = u8::MAX;

/// A group's habit from the world seed and its row, by the configured shares in the order
/// calculating, customary, frugal.
pub fn draw_habit(seed: u64, group: i32, config: &SimulationConfig) -> u8 {
    let stream = det_hash::of("agents.groups.aid_habit");
    let roll = DetRandom::for_key(seed, 0, stream, group, 0).next_fx01();
    if roll < config.aid_habit_calculating {
        HABIT_CALCULATING
    } else if roll < config.aid_habit_calculating + config.aid_habit_customary {
        HABIT_CUSTOMARY
    } else {
        HABIT_FRUGAL
    }
}

/// State enterprises, guilds and the player keep custom, and an estate buys nothing; every other
/// kind is drawn.
fn habit_on_add(kind: u8, player: bool) -> u8 {
    if player
        || matches!(
            kind,
            KIND_STATE_ENTERPRISE | KIND_GUILD | KIND_MERCHANT_ESTATE
        )
    {
        HABIT_CUSTOMARY
    } else {
        HABIT_UNDRAWN
    }
}

native_table! {
    /// Economic interest groups (C# `GroupTable`, version 1; version 2 adds the aid habit, and an
    /// older save reads every group as customary). Rows are never removed.
    GroupTable, "agents.groups", 2,
    {
        kind: u8,
        node: i32,
        category: i32,
        cash: i64,
        is_player: u8,
    }
    since 2 { aid_habit: u8 = HABIT_CUSTOMARY }
}

native_table! {
    /// The player's guild memberships (C# `GuildMembershipTable`, version 1).
    GuildMembershipTable, "agents.guild_memberships", 1,
    {
        guild: i32,
        expires_turn: i32,
    }
}

impl GroupTable {
    /// An estate, a stopped and a closed company only settle what is left; a bank takes no part
    /// in the ordinary groups' business.
    pub(crate) fn blocks_new_business(&self, group: i32) -> bool {
        self.kind.get(group as usize).is_some_and(|&kind| {
            matches!(
                kind,
                KIND_COMPANY_ESTATE
                    | KIND_CLOSED_COMPANY
                    | KIND_MERCHANT_ESTATE
                    | KIND_STOPPED_COMPANY
            ) || is_bank(kind)
        })
    }

    /// The market node's inventory owner starts with stock and no issued coins.
    pub fn add_wholesaler(&mut self, node: i32) -> i32 {
        self.add(KIND_WHOLESALER, node, -1, 0, false)
    }

    /// The first wholesaler of a market node: what is owed for storage there is owed to it.
    pub(crate) fn market_operator(&self, node: i32) -> Option<i32> {
        (0..self.count())
            .find(|&group| self.kind[group] == KIND_WHOLESALER && self.node[group] == node)
            .map(|group| group as i32)
    }

    /// Find a home private enterprise without seeding any cash.
    pub(crate) fn unfunded_private_at(&self, node: i32) -> Option<i32> {
        (0..self.count())
            .rfind(|&id| {
                self.kind[id] == KIND_PRIVATE_ENTERPRISE
                    && self.node[id] == node
                    && self.is_player[id] == 0
            })
            .map(|id| id as i32)
    }

    /// C# `GroupTable.Add`; returns the new row.
    pub fn add(&mut self, kind: u8, node: i32, category: i32, cash: i64, player: bool) -> i32 {
        self.kind.push(kind);
        self.node.push(node);
        self.category.push(category);
        self.cash.push(cash);
        self.is_player.push(u8::from(player));
        self.aid_habit.push(habit_on_add(kind, player));
        self.count() as i32 - 1
    }

    /// Draws the habit of every row added since the last call. A habit depends only on the seed
    /// and the row, so drawing it here equals drawing it when the row was added.
    pub fn draw_habits(&mut self, seed: u64, config: &SimulationConfig) {
        for (g, habit) in self.aid_habit.iter_mut().enumerate() {
            if *habit == HABIT_UNDRAWN {
                *habit = draw_habit(seed, g as i32, config);
            }
        }
    }

    /// C# `GroupSetup.Found`: each nation's state enterprise and companies, then the guilds of
    /// each region.
    pub fn found(nodes: &NodeTable, db: &GameDatabase, facilities: &FacilityTable) -> Self {
        let config = &db.config;
        let mut groups = Self::default();
        let start = nodes.level_start(WorldLevel::Nation);
        for n in start..start + nodes.level_count(WorldLevel::Nation) {
            groups.add(
                KIND_STATE_ENTERPRISE,
                n,
                -1,
                config.group_start_cash[KIND_STATE_ENTERPRISE as usize],
                false,
            );
            for _ in 0..config.companies_per_nation {
                groups.add(
                    KIND_COMPANY,
                    n,
                    -1,
                    config.group_start_cash[KIND_COMPANY as usize],
                    false,
                );
            }
        }
        for ((region, trade), coins) in opening_guilds(nodes, db, facilities) {
            groups.add(KIND_GUILD, region, trade, coins, false);
        }
        groups
    }

    /// C# `GroupSetup.AssignOwners`: an owner for every NPC facility and merchant group without one.
    pub fn assign_owners(
        &mut self,
        nodes: &NodeTable,
        db: &GameDatabase,
        facilities: &mut FacilityTable,
        agents: &mut AgentTable,
    ) {
        let mut directory = GroupDirectory::new(self);
        for f in 0..facilities.count() {
            let owner = facilities.owner[f];
            if facilities.group[f] >= 0 || owner == OWNER_PLAYER || owner == OWNER_BANK {
                continue;
            }
            let node = facilities.node[f];
            let def = &db.facilities[facilities.def_index[f] as usize];
            let nation = nodes.ancestor_at(node, WorldLevel::Nation);
            let group = directory.facility_owner(def, nation, f);
            facilities.group[f] = if group >= 0 {
                group
            } else {
                directory.private_at(self, node, &db.config)
            };
        }
        for a in 0..agents.count() {
            if agents.group[a] >= 0 || agents.owner[a] == OWNER_PLAYER {
                continue;
            }
            let node = agents.home[a];
            let nation = nodes.ancestor_at(node, WorldLevel::Nation);
            let mut group = -1;
            if nation >= 0 && agents.scale[a] <= WorldLevel::Region as u8 {
                group = pick(directory.companies_of(nation), a);
            }
            agents.group[a] = if group >= 0 {
                group
            } else {
                directory.private_at(self, node, &db.config)
            };
        }
    }
}

/// The city of a node: the node itself if a city, its city if a village, else -1.
pub fn city_of(nodes: &NodeTable, node: i32) -> i32 {
    match nodes.level_of(node) {
        WorldLevel::City => node,
        WorldLevel::Village => {
            let parent = nodes.parent[node as usize];
            if nodes.level_of(parent) == WorldLevel::City {
                parent
            } else {
                -1
            }
        }
        _ => -1,
    }
}

fn pick(candidates: &[i32], index: usize) -> i32 {
    if candidates.is_empty() {
        -1
    } else {
        candidates[index % candidates.len()]
    }
}

/// Lookups over the groups (C# `GroupDirectory`), kept current as private enterprises are added.
struct GroupDirectory {
    private_by_node: HashMap<i32, i32>,
    state_by_nation: HashMap<i32, i32>,
    companies_by_nation: HashMap<i32, Vec<i32>>,
}

impl GroupDirectory {
    fn new(groups: &GroupTable) -> Self {
        let mut d = Self {
            private_by_node: HashMap::new(),
            state_by_nation: HashMap::new(),
            companies_by_nation: HashMap::new(),
        };
        for g in 0..groups.count() {
            let node = groups.node[g];
            match groups.kind[g] {
                KIND_PRIVATE_ENTERPRISE => {
                    d.private_by_node.insert(node, g as i32);
                }
                KIND_STATE_ENTERPRISE => {
                    d.state_by_nation.insert(node, g as i32);
                }
                KIND_COMPANY if groups.is_player[g] == 0 => {
                    d.companies_by_nation
                        .entry(node)
                        .or_default()
                        .push(g as i32);
                }
                _ => {}
            }
        }
        d
    }

    fn companies_of(&self, nation: i32) -> &[i32] {
        self.companies_by_nation
            .get(&nation)
            .map_or(&[], Vec::as_slice)
    }

    fn facility_owner(&self, def: &FacilityDef, nation: i32, f: usize) -> i32 {
        if nation >= 0 && def.state_owned {
            return self.state_by_nation.get(&nation).copied().unwrap_or(-1);
        }
        if nation >= 0 && def.tier == IndustryTier::Secondary {
            return pick(self.companies_of(nation), f);
        }
        -1
    }

    /// The node's private enterprise, founded when the node has none yet.
    fn private_at(&mut self, groups: &mut GroupTable, node: i32, config: &SimulationConfig) -> i32 {
        if let Some(g) = self.private_by_node.get(&node) {
            return *g;
        }
        let cash = config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
        let g = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, cash, false);
        self.private_by_node.insert(node, g);
        g
    }
}

/// The node's private enterprise, founded when the node has none (C# `GroupDirectory.PrivateAt`
/// on a freshly built directory: the last such row wins).
pub fn private_enterprise_at(groups: &mut GroupTable, node: i32, config: &SimulationConfig) -> i32 {
    if let Some(g) = (0..groups.count())
        .rposition(|g| groups.kind[g] == KIND_PRIVATE_ENTERPRISE && groups.node[g] == node)
    {
        return g as i32;
    }
    let cash = config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
    groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, cash, false)
}

/// The player's lapsed guild membership was dropped (C# `GuildMembershipExpired`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GuildMembershipExpired {
    pub guild: i32,
    pub turn: i32,
}

/// `agents.groups` (C# `GroupSystem`): drops lapsed guild memberships at the end of the turn.
pub struct GroupSystem;

impl crate::pipeline::System for GroupSystem {
    fn id(&self) -> &'static str {
        "agents.groups"
    }

    fn phase(&self) -> crate::pipeline::SimPhase {
        crate::pipeline::SimPhase::Cleanup
    }

    fn order(&self) -> i32 {
        crate::pipeline::sim_order::DEFAULT
    }

    /// The groups stand at their places, a guild has one membership at most, and a guild hall stands
    /// in a city.
    fn on_loaded(
        &mut self,
        ctx: &mut crate::context::SimContext,
    ) -> Result<(), crate::error::SimError> {
        let (world, nodes) = (&ctx.world, ctx.services.get::<NodeTable>());
        let groups = world.get::<GroupTable>();
        let is_guild = |guild: i32| groups.kind.get(guild as usize) == Some(&KIND_GUILD);
        let mut paid = BTreeSet::new();
        let mut members = world.get::<GuildMembershipTable>().guild.iter();
        let holders = world.get::<CargoTable>().collect_holders().into_iter();
        let is_city = |node: i32| nodes.level.get(node as usize) == Some(&(WorldLevel::City as u8));
        if groups.is_placed(nodes)
            && members.all(|&guild| is_guild(guild) && paid.insert(guild))
            && holders.filter_map(guild_hall_city).all(is_city)
        {
            Ok(())
        } else {
            let error = "invalid saved group, guild membership or hall".into();
            Err(crate::error::SimError::Invalid(error))
        }
    }

    fn execute(
        &mut self,
        ctx: &mut crate::context::SimContext,
    ) -> Result<(), crate::error::SimError> {
        let turn = ctx.turn();
        let mut expired = Vec::new();
        let memberships = ctx.world.get_mut::<GuildMembershipTable>();
        for r in (0..memberships.count()).rev() {
            if turn + 1 < memberships.expires_turn[r] {
                continue;
            }
            expired.push(memberships.guild[r]);
            memberships.remove_row_swap_back(r);
        }
        for guild in expired {
            ctx.events.publish(GuildMembershipExpired { guild, turn });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_cash_preserves_configured_kinds_and_unfunded_groups() {
        let mut config = SimulationConfig::defaults();
        config.group_start_cash = [11, 22, 33, 44];
        for (kind, expected) in [
            (KIND_COMPANY, 11),
            (KIND_GUILD, 22),
            (KIND_STATE_ENTERPRISE, 33),
            (KIND_PRIVATE_ENTERPRISE, 44),
            (KIND_WHOLESALER, 0),
            (KIND_TRADING_COMPANY, 0),
            (KIND_CARRIER, 0),
            (KIND_POSTAL_BANK, 0),
            (KIND_TRADE_BANK, 0),
        ] {
            assert_eq!(group_start_cash(&config, kind), expected);
        }
    }
}
