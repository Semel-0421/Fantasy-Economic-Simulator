//! Producers and their turn-0 spawn (C# `FacilityTable`, `AgentsModule.SpawnFacilities`;
//! section `agents.facilities`).
use super::columns::native_table;
use super::places::allowed;
use super::start::methods::StartMethods;
use crate::world::{NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, IndustryTier, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method, RecipeDef};
use std::collections::HashSet;

pub(crate) mod closing;
pub mod founding;
pub(crate) mod remote_sale;
#[cfg(test)]
mod remote_sale_tests;
pub(crate) mod rows;

/// C# `OwnerIds`.
pub const OWNER_NPC: i32 = -1;
pub const OWNER_PLAYER: i32 = 0;
pub const OWNER_BANK: i32 = -2;
/// C# `ControlMode.Automated`.
pub const MODE_AUTOMATED: u8 = 1;
const TIERS: usize = 3;

native_table! {
    /// Producers: farms, mines, workshops, services (C# `FacilityTable`).
    FacilityTable, "agents.facilities", 6,
    {
        node: i32,
        def_index: i32,
        owner: i32,
        mode: u8,
        level: i32,
        /// Raw Fx.
        efficiency: i64,
        cash: i64,
        negative_cash_weeks: i32,
        warehouse_claim_until: i32,
        group: i32,
        loss_years: i32,
        repurposable: u8,
    }
    since 6 { method: u8 = 1 }
    since 6 { method_turn: i32 = -1 }
    since 6 { due: i32 = -1 }
    since 6 { closed: i32 = -1 }
}

/// What a new facility starts with (the arguments of C# `FacilityTable.Add`).
pub struct NewFacility {
    pub node: i32,
    pub def_index: i32,
    pub owner: i32,
    pub mode: u8,
    pub level: i32,
    pub efficiency: Fx,
    pub cash: i64,
    /// The era of the method it runs (`Method::era`).
    pub method: u8,
    /// The turn that method was taken up; -1 for the one it was built with.
    pub method_turn: i32,
}

impl NewFacility {
    /// A producer of a new world, its machines long built in.
    pub(super) fn at_start(db: &GameDatabase, def: &FacilityDef, node: i32, method: u8) -> Self {
        Self {
            node,
            def_index: def.index,
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: db.config.facility_start_cash[def.tier as usize],
            method,
            method_turn: -1,
        }
    }
}

impl FacilityTable {
    /// The recipe facility `f` runs: that of its own method, whatever else its type knows.
    pub fn recipe_of<'d>(&self, db: &'d GameDatabase, f: usize) -> &'d RecipeDef {
        &db.recipes[self.def_of(db, f).method(self.method[f]).recipe]
    }

    fn def_of<'d>(&self, db: &'d GameDatabase, f: usize) -> &'d FacilityDef {
        &db.facilities[self.def_index[f] as usize]
    }

    /// Whether the type of every row has the method the row runs, and each was taken up by `turn`;
    /// -1 is none taken up.
    pub(crate) fn methods_are_sound(&self, db: &GameDatabase, turn: i32) -> bool {
        let has = |(&def, &era): (&i32, &u8)| {
            let def = usize::try_from(def)
                .ok()
                .and_then(|def| db.facilities.get(def));
            def.is_some_and(|def| def.methods.iter().any(|method| method.era == era))
        };
        self.def_index.iter().zip(&self.method).all(has)
            && self
                .method_turn
                .iter()
                .all(|taken_up| (-1..=turn).contains(taken_up))
    }

    /// Facility `f` works by the method of `era` from `turn` on.
    pub fn set_method(&mut self, f: usize, era: u8, turn: i32) {
        self.method[f] = era;
        self.method_turn[f] = turn;
    }

    /// Facility `f` becomes a new workshop of another type, built for `method`.
    fn turn_to(&mut self, f: usize, def_index: i32, method: u8) {
        self.def_index[f] = def_index;
        self.level[f] = 1;
        self.repurposable[f] = 0;
        self.set_method(f, method, -1);
    }

    /// A row alone, for tests: `founding::change_use` is the way in a world in play.
    #[cfg(test)]
    pub fn change_use(&mut self, f: usize, def_index: i32, method: u8) {
        self.turn_to(f, def_index, method);
    }

    /// A row alone, for tests: `founding::found` opens a workshop in a world in play.
    #[cfg(any(test, feature = "testing"))]
    pub fn add(&mut self, new: NewFacility) -> usize {
        self.push(new)
    }

    /// C# `FacilityTable.Add`; returns the new row.
    fn push(&mut self, new: NewFacility) -> usize {
        self.node.push(new.node);
        self.def_index.push(new.def_index);
        self.owner.push(new.owner);
        self.mode.push(new.mode);
        self.level.push(new.level);
        self.efficiency.push(new.efficiency.raw());
        self.cash.push(new.cash);
        self.negative_cash_weeks.push(0);
        self.warehouse_claim_until.push(-1);
        self.group.push(-1);
        self.loss_years.push(0);
        self.repurposable.push(0);
        self.method.push(new.method);
        self.method_turn.push(new.method_turn);
        self.due.push(-1);
        self.closed.push(-1);
        self.count() - 1
    }

    /// The NPC producers of a new world (C# `SpawnFacilities`): drawn per node and tier, then the
    /// producers of exclusive terrain and one of every type a continent still lacks.
    pub fn spawn(nodes: &NodeTable, db: &GameDatabase, seed: u64, world: &WorldState) -> Self {
        if db.config.world_sized_start {
            return super::start::spawn::sized(nodes, db, world);
        }
        let mut table = Self::default();
        let methods = StartMethods::new(db, nodes);
        let mut spawn = FacilitySpawn::new(nodes, db, seed, &methods);
        spawn.learn_what_nodes_make();
        spawn.add_producers(&mut table);
        spawn_exclusive(&mut table, nodes, db, &methods);
        spawn_missing(&mut table, nodes, db, &methods);
        table
    }
}

/// The facilities a world begins with; `GroupTable::found` founds their guilds.
impl FromIterator<NewFacility> for FacilityTable {
    fn from_iter<T: IntoIterator<Item = NewFacility>>(rows: T) -> Self {
        let mut table = Self::default();
        for new in rows {
            table.push(new);
        }
        table
    }
}

// Producers are drawn at random per node and tier. A facility with inputs is drawn only from the
// types whose every input some facility makes in the node's subtree; with none such, a primary
// producer takes the slot.
struct FacilitySpawn<'a> {
    nodes: &'a NodeTable,
    db: &'a GameDatabase,
    seed: u64,
    stream: u32,
    defs_by_tier: [Vec<&'a FacilityDef>; TIERS],
    made: Vec<HashSet<i32>>,
    methods: &'a StartMethods,
}

impl<'a> FacilitySpawn<'a> {
    fn new(
        nodes: &'a NodeTable,
        db: &'a GameDatabase,
        seed: u64,
        methods: &'a StartMethods,
    ) -> Self {
        let mut defs_by_tier: [Vec<&FacilityDef>; TIERS] = Default::default();
        // Facilities on exclusive terrain are spawned by `spawn_exclusive`, not drawn.
        for def in db
            .start_types()
            .filter(|d| d.terrain_mask & db.exclusive_tag_mask() == 0)
        {
            defs_by_tier[def.tier as usize].push(def);
        }
        Self {
            nodes,
            db,
            seed,
            stream: det_hash::of("agents.spawn"),
            defs_by_tier,
            made: vec![HashSet::new(); nodes.count()],
            methods,
        }
    }

    fn method(&self, node: usize, def: &FacilityDef) -> Method {
        self.methods.of(self.nodes.continent[node], def.index)
    }

    fn slots(&self, node: usize, tier: usize) -> i32 {
        self.db.config.producers_per_node[self.nodes.level[node] as usize][tier]
    }

    // Nodes run from the top down, so a town's own slots see the village output below only on a
    // second look.
    fn learn_what_nodes_make(&mut self) {
        for _pass in 0..2 {
            for n in (0..self.nodes.count()).rev() {
                self.learn_node(n);
            }
        }
    }

    fn learn_node(&mut self, n: usize) {
        for t in 0..TIERS {
            if t == IndustryTier::Tertiary as usize {
                continue;
            }
            for k in 0..self.slots(n, t) {
                self.learn_slot(n, t, k);
            }
        }
    }

    fn learn_slot(&mut self, n: usize, t: usize, k: i32) {
        let Some(def) = self.draw(n, t, k) else {
            return;
        };
        for line in &self.db.recipes[self.method(n, def).recipe].outputs {
            let mut m = n as i32;
            while m >= 0 {
                self.made[m as usize].insert(line.good.0);
                m = self.nodes.parent[m as usize];
            }
        }
    }

    fn add_producers(&self, table: &mut FacilityTable) {
        for n in 0..self.nodes.count() {
            for t in 0..TIERS {
                self.add_slots(table, n, t);
            }
        }
    }

    fn add_slots(&self, table: &mut FacilityTable, n: usize, t: usize) {
        for k in 0..self.slots(n, t) {
            self.add_producer(table, n, t, k);
        }
    }

    fn add_producer(&self, table: &mut FacilityTable, node: usize, tier: usize, k: i32) {
        let Some(def) = self.draw(node, tier, k) else {
            return;
        };
        // Classes' producers stand at their core, and fine workshops only at a core.
        let nodes = self.nodes;
        let mut at = nodes.core[node];
        if nodes.absorbed() && def.core_only && !nodes.is_seat(at) {
            at = nodes.core[nodes.ancestor_at(node as i32, WorldLevel::Region) as usize];
        }
        let method = self.method(node, def).era;
        table.push(NewFacility::at_start(self.db, def, at, method));
    }

    fn draw(&self, node: usize, tier: usize, k: i32) -> Option<&'a FacilityDef> {
        let made = &self.made[node];
        let db = self.db;
        let terrain = self.nodes.tag_mask[node];
        let fits_terrain =
            |def: &&FacilityDef| def.terrain_mask == 0 || terrain & def.terrain_mask != 0;
        let mut eligible: Vec<&'a FacilityDef> = self.defs_by_tier[tier]
            .iter()
            .copied()
            .filter(fits_terrain)
            .filter(|def| {
                db.recipes[self.method(node, def).recipe]
                    .inputs
                    .iter()
                    .all(|line| made.contains(&line.good.0))
            })
            .collect();
        if eligible.is_empty() && !self.defs_by_tier[tier].is_empty() {
            eligible = self.defs_by_tier[IndustryTier::Primary as usize]
                .iter()
                .copied()
                .filter(fits_terrain)
                .collect();
        }
        if eligible.is_empty() {
            return None;
        }
        // Salt packs (tier, index) without collisions for up to 2^24 producers per tier and node.
        let salt = ((tier as u32) << 24) | k as u32;
        let mut rng = DetRandom::for_key(self.seed, 0, self.stream, node as i32, salt);
        Some(eligible[rng.next_int(eligible.len() as i32) as usize])
    }
}

// A facility on exclusive terrain (its tag makes a good only such facilities output) starts with
// producers spread over the villages carrying the tag, as the continental ones are.
fn spawn_exclusive(
    table: &mut FacilityTable,
    nodes: &NodeTable,
    db: &GameDatabase,
    methods: &StartMethods,
) {
    let per = db.config.continental_producers;
    for def in db.start_types() {
        let tags = def.terrain_mask & db.exclusive_tag_mask();
        if tags == 0 {
            continue;
        }
        let villages: Vec<i32> = (0..nodes.count() as i32)
            .filter(|&n| {
                nodes.level_of(n) == WorldLevel::Village && nodes.tag_mask[n as usize] & tags != 0
            })
            .collect();
        let count = villages.len() as i32;
        let mut k = 0;
        while k < per && count > 0 {
            let at = villages[((def.index + k * count / per) % count) as usize];
            let method = methods.of(nodes.continent[at as usize], def.index).era;
            table.push(NewFacility::at_start(db, def, at, method));
            k += 1;
        }
    }
}

// A facility type that no producer of a continent runs gets one, at the first node (by index)
// of that continent where it may stand and whose level has a slot for its tier, so every chain
// the data names exists on every continent. Types of exclusive terrain are placed by
// `spawn_exclusive`.
fn spawn_missing(
    table: &mut FacilityTable,
    nodes: &NodeTable,
    db: &GameDatabase,
    methods: &StartMethods,
) {
    for def in db.start_types() {
        if def.terrain_mask & db.exclusive_tag_mask() != 0 {
            continue;
        }
        for continent in 0..nodes.continent_count() {
            let has = (0..table.count()).any(|f| {
                table.def_index[f] == def.index
                    && nodes.continent[table.node[f] as usize] == continent
            });
            if has {
                continue;
            }
            let site = (0..nodes.count() as i32).find(|&n| {
                nodes.continent[n as usize] == continent
                    && db.config.producers_per_node[nodes.level[n as usize] as usize]
                        [def.tier as usize]
                        > 0
                    && allowed(def, nodes, n)
            });
            if let Some(node) = site {
                let method = methods.of(continent, def.index).era;
                table.push(NewFacility::at_start(db, def, node, method));
            }
        }
    }
}
