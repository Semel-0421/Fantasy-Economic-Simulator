//! `agents.investment` (C# `InvestmentSystem`, `FacilityExpansion`, `FacilityRepurpose` in
//! `FacilityInvestment.cs`, DEC-080, DEC-097, DEC-125, DEC-128, DEC-135): once a year the richest
//! group that may act at each node takes the projects paying back fastest, an expansion, a change of
//! use or a new facility, raising corporate bonds for what its own money lacks. Then the families
//! that hold facilities there, seated in the town or elsewhere, extend or change their own.
use super::asset_prices::land_price;
use super::bond_desk::{offered, raise, CompanyRooms};
use super::credit::{BondOffers, CreditStats};
use super::development::DevelopmentState;
use super::facilities::closing::is_closing;
use super::facilities::{FacilityTable, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use super::groups::{GroupTable, KIND_COMPANY, KIND_PRIVATE_ENTERPRISE, KIND_STATE_ENTERPRISE};
use super::input_store::consign_unused_store;
use super::land::LandState;
use super::money_ledger::family_at_node;
use super::orders::DemandForecast;
use super::places::{allowed, is_land};
use super::production::first_costs::FirstCosts;
use super::production::lines::{find_nearest_market, input_price, GoodsUsed, OutputMarkets};
use super::production::seed::{needs_seed, seed_cost, SeedSite, SeedTaken};
use super::purses::PurseState;
use super::requests::settle::withdraw_facility;
use super::research::may_found;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::economy::mining_rights::{first_fee, Founder};
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::seasons::offer::{free_stock, kept_weeks};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::{Fx, GoodId, IndustryTier, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{AidKind, FacilityDef, RecipeDef, RecipeLine};
use fes_data::SimulationConfig;
use std::borrow::Cow;

/// C# `FinanceOrder.Investment`.
pub const ORDER: i32 = sim_order::LATE + 21;
const STOCK_WEEKS_ENOUGH: i64 = 26;
const INPUT_WEEKS_AT_HAND: i64 = 4;

/// A facility grew a level (C# `FacilityExpanded`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FacilityExpanded {
    pub facility: i32,
    pub level: i32,
}

/// A group founded a facility (C# `FacilityFounded`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FacilityFounded {
    pub facility: i32,
    pub group: i32,
}

/// A facility changed its use (C# `FacilityRepurposed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FacilityRepurposed {
    pub facility: i32,
    pub def_index: i32,
}

/// C# `FacilityExpansion.Possible`: primary producers are bound by their land.
pub fn expansion_possible(def: &FacilityDef, level: i32, config: &SimulationConfig) -> bool {
    def.tier != IndustryTier::Primary && level < config.facility_max_level
}

/// DEC-139: the per-node cap `investment.max_per_node` limits processors and other secondary
/// buildings; primary producers are bound by their free plots instead.
pub fn counts_toward_node_cap(tier: IndustryTier) -> bool {
    tier != IndustryTier::Primary
}

/// C# `FacilityExpansion.Cost`.
pub fn expansion_cost(def: &FacilityDef, level: i32, config: &SimulationConfig) -> i64 {
    config.facility_value[def.tier as usize] * i64::from(level)
}

/// C# `FacilityExpansion.OutputScale`: output at a level, as a multiple of level one.
pub fn output_scale(level: i32, config: &SimulationConfig) -> Fx {
    Fx::from_int(i64::from(level))
        * (Fx::ONE + config.facility_expansion_bonus * Fx::from_int(i64::from(level - 1)))
}

/// C# `FacilityRepurpose.MayStand`: whether a group could found this type at the node.
pub fn may_stand(def: &FacilityDef, nodes: &NodeTable, node: i32) -> bool {
    !def.state_owned
        && (def.tier != IndustryTier::Primary || nodes.level_of(node) == WorldLevel::Village)
        && allowed(def, nodes, node)
}

/// C# `FacilityRepurpose.Cost`.
pub fn repurpose_cost(def: &FacilityDef, config: &SimulationConfig) -> i64 {
    config
        .facility_repurpose_share
        .mul_int(config.facility_value[def.tier as usize])
}

/// Whether facility `f` has a crop growing or still to bring in, which a change of use would
/// leave without a route.
pub(crate) fn has_crop(world: &WorldState, f: usize) -> bool {
    world
        .try_get::<crate::seasons::crops::StandingCrops>()
        .is_some_and(|crops| crops.is_standing(f))
}

/// The best use of a group's money so far: a facility to expand, or else a type to found.
#[derive(Clone, Copy, Default)]
struct Project {
    facility: i32,
    def: i32,
    cost: i64,
    gain: i64,
    /// DEC-125: the facility changes its use to `def` rather than growing.
    repurpose: bool,
    /// What its first seed costs, within `cost` (user rule 2026-12-22).
    seed: i64,
    /// What a mine's first right costs, within `cost` (user rule 2026-12-26).
    fee: i64,
}

impl Project {
    fn first_costs(&self) -> FirstCosts {
        FirstCosts {
            seed: self.seed,
            fee: self.fee,
            founder: Founder::Owner,
        }
    }

    /// `cost` without what the facility buys itself.
    fn works(&self) -> i64 {
        self.cost - self.first_costs().total()
    }

    /// By gain per coin; no project yet is beaten by any.
    fn is_beaten_by(&self, gain: i64, cost: i64) -> bool {
        let per_coin = |gain: i64, other: i64| i128::from(gain) * i128::from(other);
        self.cost == 0 || per_coin(gain, self.cost) > per_coin(self.gain, cost)
    }
}

/// Per project, its first seed's cost, or `None` when the reach does not hold it: new types by
/// index, changes of use by facility and type. A type without seed costs 0; one with seed that
/// was not quoted (the group could not pay its other costs) is out.
#[derive(Default)]
struct SeedCosts {
    new: std::collections::BTreeMap<i32, Option<i64>>,
    uses: std::collections::BTreeMap<(usize, i32), Option<i64>>,
}

impl SeedCosts {
    fn new_type(&self, db: &GameDatabase, def: i32) -> Option<i64> {
        let unquoted = (!needs_seed(db, def)).then_some(0);
        self.new.get(&def).copied().unwrap_or(unquoted)
    }

    fn use_of(&self, db: &GameDatabase, f: usize, def: i32) -> Option<i64> {
        let unquoted = (!needs_seed(db, def)).then_some(0);
        self.uses.get(&(f, def)).copied().unwrap_or(unquoted)
    }
}

/// `agents.investment`. The node lists and rooms are rebuilt at the start of each run.
#[derive(Default)]
pub struct InvestmentSystem {
    facilities_at: Vec<Vec<i32>>,
    groups_at: Vec<Vec<i32>>,
    groups_listed: usize,
    rooms: CompanyRooms,
    /// What each node uses, and so where its facilities sell (`OutputMarkets`).
    used: GoodsUsed,
}

impl System for InvestmentSystem {
    fn id(&self) -> &'static str {
        "agents.investment"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let db = &ctx.services.database;
        if !ctx.clock().is_new_year() || ctx.turn() == 0 || db.config.investment_payback_years <= 0
        {
            return Ok(());
        }
        let turn = ctx.turn();
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let s = &ctx.services;
        let nodes = s.get::<NodeTable>();
        let banks = s.get::<NodeBanks>();
        self.list_by_node(&ctx.world, &s.database, nodes.count());
        let mut i = Investor {
            sys: self,
            world: &mut ctx.world,
            events: &mut ctx.events,
            offers: &mut offers,
            db: &s.database,
            services: s,
            nodes,
            turn,
            raised: 0,
        };
        for n in 0..banks.nation_count(nodes) {
            let nation_node = banks.nation_node(nodes, n);
            let towns = i.world.get::<PurseState>().nation_nodes[n as usize].clone();
            for node in towns {
                i.invest_at(node, nation_node);
            }
        }
        let raised = i.raised;
        *ctx.services.get_mut::<BondOffers>() = offers;
        ctx.services.get_mut::<CreditStats>().company_raised += raised;
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};

        vec![
            LiveValue::new(
                "InvestmentSystem.facilities_at",
                Written::YearOpening,
                self.facilities_at
                    .iter()
                    .flat_map(|row| {
                        std::iter::once(row.len() as i64).chain(row.iter().copied().map(i64::from))
                    })
                    .collect(),
            ),
            LiveValue::new(
                "InvestmentSystem.groups_at",
                Written::YearOpening,
                self.groups_at
                    .iter()
                    .flat_map(|row| {
                        std::iter::once(row.len() as i64).chain(row.iter().copied().map(i64::from))
                    })
                    .collect(),
            ),
            LiveValue::new(
                "InvestmentSystem.groups_listed",
                Written::YearOpening,
                vec![self.groups_listed as i64],
            ),
            LiveValue::new(
                "InvestmentSystem.rooms",
                Written::YearOpening,
                self.rooms.live_rooms(),
            ),
            LiveValue::new(
                "InvestmentSystem.used",
                Written::YearOpening,
                self.used.live_rows(),
            ),
        ]
    }
}

impl InvestmentSystem {
    fn list_by_node(&mut self, world: &WorldState, db: &GameDatabase, nodes: usize) {
        self.facilities_at.resize_with(nodes, Vec::new);
        self.groups_at.resize_with(nodes, Vec::new);
        self.facilities_at.iter_mut().for_each(Vec::clear);
        self.groups_at.iter_mut().for_each(Vec::clear);
        let facilities = world.get::<FacilityTable>();
        for f in 0..facilities.count() {
            self.facilities_at[facilities.node[f] as usize].push(f as i32);
        }
        self.used = GoodsUsed::of(db, facilities);
        self.groups_listed = 0;
        self.list_new_groups(world.get::<GroupTable>());
        self.rooms.refresh(world, db);
    }

    fn list_new_groups(&mut self, groups: &GroupTable) {
        while self.groups_listed < groups.count() {
            let g = self.groups_listed;
            self.groups_at[groups.node[g] as usize].push(g as i32);
            self.groups_listed += 1;
        }
    }
}

/// What a group may do at a node: any project as the town's investor, or only change what it holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Town,
    Own,
}

/// A node a project is judged at, and where its facilities sell with the project standing.
struct Site<'a> {
    node: i32,
    sold_at: OutputMarkets<'a>,
}

struct Investor<'a> {
    sys: &'a mut InvestmentSystem,
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    offers: &'a mut BondOffers,
    db: &'a GameDatabase,
    services: &'a Services,
    nodes: &'a NodeTable,
    turn: i32,
    raised: i64,
}

impl Investor<'_> {
    fn site<'s>(&'s self, node: i32, used: Cow<'s, GoodsUsed>) -> Site<'s> {
        let sold_at = OutputMarkets::over(self.services, self.world.get(), used);
        Site { node, sold_at }
    }

    /// The node as its facilities stand. A new facility leaves its own sales where they are: it
    /// is no user of what it makes.
    fn site_at(&self, node: i32) -> Site<'_> {
        self.site(node, Cow::Borrowed(&self.sys.used))
    }

    /// A workshop of type `def` founded at `node`, and facility `f` changed into one.
    fn new_site(&self, node: i32, def: i32) -> SeedSite {
        SeedSite::new_at(self.world, node, def, self.db.starting_method(def))
    }

    fn changed_site(&self, f: usize, def: i32) -> SeedSite {
        SeedSite::of(self.world, f, def, self.db.starting_method(def))
    }

    /// The node of facility `f` once it runs `recipe`.
    fn site_after(&self, f: usize, recipe: &RecipeDef) -> Site<'_> {
        let facilities = self.world.get::<FacilityTable>();
        let node = facilities.node[f];
        let rows = &self.sys.facilities_at[node as usize];
        let used = GoodsUsed::after_change(self.db, facilities, rows, (f, recipe));
        self.site(node, Cow::Owned(used))
    }

    /// The town's investor takes its turn, then each family for what it holds here. What a family
    /// did as the investor counts toward its limit.
    fn invest_at(&mut self, node: i32, nation_node: i32) {
        if !is_land(self.nodes, node) {
            return;
        }
        let limit = self.db.config.investment_projects_per_node;
        let investors: Vec<i32> = (0..limit)
            .map_while(|_| self.invest(node, nation_node))
            .collect();
        for family in self.families_at(node) {
            let done = investors.iter().filter(|&&g| g == family).count() as i32;
            self.improve_own(family, node, limit - done);
        }
    }

    /// Up to `projects` extensions and changes of use of what the family holds at the node.
    fn improve_own(&mut self, family: i32, node: i32, projects: i32) {
        for _ in 0..projects {
            if !self.invest_for(family, node, Scope::Own) {
                break;
            }
        }
    }

    /// The town's investor carries out its best project; returns the investor if it did.
    fn invest(&mut self, node: i32, nation_node: i32) -> Option<i32> {
        let group = self.richest_at(node, nation_node);
        (group >= 0 && self.invest_for(group, node, Scope::Town)).then_some(group)
    }

    /// The families that hold a working facility at the node, by id.
    fn families_at(&self, node: i32) -> Vec<i32> {
        let facilities = self.world.get::<FacilityTable>();
        let groups = self.world.get::<GroupTable>();
        let is_family = |&group: &i32| {
            usize::try_from(group).is_ok_and(|g| {
                groups.kind[g] == KIND_PRIVATE_ENTERPRISE && groups.is_player[g] == 0
            })
        };
        let here = &self.sys.facilities_at[node as usize];
        let mut families: Vec<i32> = here
            .iter()
            .map(|&f| f as usize)
            .filter(|&f| facilities.level[f] > 0 && facilities.owner[f] == OWNER_NPC)
            .map(|f| facilities.group[f])
            .filter(is_family)
            .collect();
        families.sort_unstable();
        families.dedup();
        families
    }

    /// The project at the node that pays `group` back fastest within `cash`; its `def` is -1 when
    /// there is none.
    fn best_project(&self, node: i32, group: i32, cash: i64, scope: Scope) -> Project {
        let mut best = Project {
            facility: -1,
            def: -1,
            ..Project::default()
        };
        let seeds = match scope {
            Scope::Town => self.seed_costs(node, group, cash),
            Scope::Own => self.use_seed_costs(node, group, cash),
        };
        let count = self.weigh_expansions(node, group, cash, &mut best);
        self.weigh_new_uses(node, group, cash, &seeds, &mut best);
        if scope == Scope::Town {
            let planned = self.world.get::<DevelopmentState>().land_projects_at(node);
            // Planned land projects hold their places (DEC-135); at the cap only primaries (DEC-139) may still be founded.
            let full = count + planned >= self.db.config.investment_max_per_node;
            self.weigh_new_facilities(node, group, cash, full, &seeds, &mut best);
        }
        best
    }

    /// Carries out the best project of `group` at the node, if it can pay for one.
    fn invest_for(&mut self, group: i32, node: i32, scope: Scope) -> bool {
        let g = group as usize;
        let db = self.db;
        let config = &db.config;
        // Keeps back what staking the node's family could take; corporate bonds may add to it (DEC-097).
        let groups = self.world.get::<GroupTable>();
        let own = groups.cash[g] - config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
        let purses = self.world.get::<PurseState>();
        let nation = purses.node_float[groups.node[g] as usize];
        let mut cash = own;
        if config.company_debt_share.raw() > 0 && (nation as usize) < purses.nation_count {
            let room = self.sys.rooms.room(config, g);
            let offer = offered(self.offers, self.world, config, self.turn, nation, group);
            cash += room.min(offer);
        }
        let best = self.best_project(node, group, cash, scope);
        if best.def < 0 || !self.seed_still_quoted(node, &best) {
            return false;
        }
        if best.cost > own {
            let need = best.cost - own;
            let raised = raise(
                self.world,
                self.offers,
                config,
                self.turn,
                group,
                nation,
                (Account::Group(group), need),
            );
            self.sys.rooms.add_debt(g, raised);
            self.raised += raised;
            if raised < need {
                return false;
            }
        }
        let paid = if best.facility >= 0 {
            transfer(
                self.world,
                Account::Group(group),
                Account::Households(node),
                best.works(),
                TransferKind::Construction,
            )
        } else {
            0
        };
        if best.repurpose {
            self.repurpose(group, &best);
        } else if best.facility >= 0 {
            self.expand(&best, paid);
        } else {
            self.found(node, group, &best);
        }
        let tier = db.facilities[best.def as usize].tier as usize;
        self.sys.rooms.add_value(g, config.facility_value[tier]);
        true
    }

    /// Returns how many facilities that count toward the node cap stand at the node (not primaries).
    fn weigh_expansions(&self, node: i32, group: i32, cash: i64, best: &mut Project) -> i32 {
        let config = &self.db.config;
        let facilities = self.world.get::<FacilityTable>();
        let site = self.site_at(node);
        let mut count = 0;
        for &f in &self.sys.facilities_at[node as usize] {
            let f = f as usize;
            if facilities.level[f] == 0 {
                continue; // closed: its place is free
            }
            let def = &self.db.facilities[facilities.def_index[f] as usize];
            if counts_toward_node_cap(def.tier) {
                count += 1;
            }
            if facilities.group[f] != group
                || facilities.owner[f] != OWNER_NPC
                || is_closing(self.world, f)
            {
                continue;
            }
            let at = facilities.level[f];
            let recipe = facilities.recipe_of(self.db, f);
            let cost = expansion_cost(def, at, config);
            if cost > cash
                || !expansion_possible(def, at, config)
                || !self.wanted(&site, recipe, output_scale(at + 1, config))
            {
                continue;
            }
            let step = output_scale(at + 1, config) - output_scale(at, config);
            let gain = step.mul_int(self.unit_margin(&site, recipe))
                - config.facility_upkeep[def.tier as usize];
            if self.better(gain, cost, best, cash) {
                *best = Project {
                    facility: f as i32,
                    def: def.index,
                    cost,
                    gain,
                    repurpose: false,
                    seed: 0,
                    fee: 0,
                };
            }
        }
        count
    }

    /// DEC-125: a facility the group took over after a bankruptcy may become a type that earns
    /// more, for what it gains over what it earns now.
    fn weigh_new_uses(
        &self,
        node: i32,
        group: i32,
        cash: i64,
        seeds: &SeedCosts,
        best: &mut Project,
    ) {
        let facilities = self.world.get::<FacilityTable>();
        // A use change into a counted type adds to the node's total, so it waits for room (DEC-139).
        let counted = self.sys.facilities_at[node as usize]
            .iter()
            .filter(|&&f| {
                let f = f as usize;
                facilities.level[f] > 0
                    && counts_toward_node_cap(
                        self.db.facilities[facilities.def_index[f] as usize].tier,
                    )
            })
            .count() as i32;
        let planned = self.world.get::<DevelopmentState>().land_projects_at(node);
        let full = counted + planned >= self.db.config.investment_max_per_node;
        let site = self.site_at(node);
        for &f in &self.sys.facilities_at[node as usize] {
            let f = f as usize;
            if facilities.repurposable[f] == 0
                || has_crop(self.world, f)
                || is_closing(self.world, f)
                || facilities.level[f] == 0
                || facilities.group[f] != group
                || facilities.owner[f] != OWNER_NPC
            {
                continue;
            }
            let current = &self.db.facilities[facilities.def_index[f] as usize];
            let runs = (current, facilities.recipe_of(self.db, f));
            let now = self.facility_gain(&site, runs, facilities.level[f]).max(0);
            let adds = full && !counts_toward_node_cap(current.tier);
            self.weigh_uses_of(f, (now, cash), adds, seeds, best);
        }
    }

    /// The other types facility `f`, now earning `now`, could become.
    /// With `adds` set, a type that counts toward the node cap is out.
    fn weigh_uses_of(
        &self,
        f: usize,
        (now, cash): (i64, i64),
        adds: bool,
        seeds: &SeedCosts,
        best: &mut Project,
    ) {
        for (def, site) in self.uses_of(f, adds) {
            // A type whose seed is not in reach drops out here, so the next best may win.
            let Some(seed) = seeds.use_of(self.db, f, def.index) else {
                continue;
            };
            let Some(fee) = first_fee(self.world, self.services, self.changed_site(f, def.index))
            else {
                continue; // no right for sale
            };
            if fee > 0 && self.world.get::<FacilityTable>().cash[f] < 0 {
                continue; // the fee's coins would not buy it
            }
            let cost = repurpose_cost(def, &self.db.config) + seed + fee;
            let gain =
                self.facility_gain(&site, (def, self.db.starting_recipe(def.index)), 1) - now;
            if self.better(gain, cost, best, cash) {
                *best = Project {
                    facility: f as i32,
                    def: def.index,
                    cost,
                    gain,
                    repurpose: true,
                    seed,
                    fee,
                };
            }
        }
    }

    fn facility_gain(
        &self,
        site: &Site,
        (def, recipe): (&FacilityDef, &RecipeDef),
        level: i32,
    ) -> i64 {
        let config = &self.db.config;
        output_scale(level, config).mul_int(self.unit_margin(site, recipe))
            - config.facility_upkeep[def.tier as usize] * i64::from(level)
    }

    fn weigh_new_facilities(
        &self,
        node: i32,
        group: i32,
        cash: i64,
        full: bool,
        seeds: &SeedCosts,
        best: &mut Project,
    ) {
        let config = &self.db.config;
        if self.world.get::<LandState>().free(node as usize) == 0 {
            return; // DEC-128: no plot to build on
        }
        let plot = land_price(self.world, self.nodes, config, node as usize);
        let site = self.site_at(node);
        for def in self.new_types(node, group, full) {
            let tier = def.tier as usize;
            // A type whose seed is not in reach drops out here, so the next best may win.
            let Some(seed) = seeds.new_type(self.db, def.index) else {
                continue;
            };
            let Some(fee) = first_fee(self.world, self.services, self.new_site(node, def.index))
            else {
                continue; // no right for sale
            };
            let building = config.facility_value[tier] + config.facility_start_cash[tier] + plot;
            let cost = building + seed + fee;
            if cost > cash {
                continue;
            }
            let gain = self.facility_gain(&site, (def, self.db.starting_recipe(def.index)), 1);
            if self.better(gain, cost, best, cash) {
                *best = Project {
                    facility: -1,
                    def: def.index,
                    cost,
                    gain,
                    repurpose: false,
                    seed,
                    fee,
                };
            }
        }
    }

    /// The types the group could found at the node, before their cost.
    fn new_types(
        &self,
        node: i32,
        group: i32,
        full: bool,
    ) -> impl Iterator<Item = &FacilityDef> + '_ {
        // Any node may work goods; only villages have the land for primary producers.
        let village = self.nodes.level_of(node) == WorldLevel::Village;
        let site = self.site_at(node);
        self.db.facilities.iter().filter(move |def| {
            let fits = def.tier != IndustryTier::Primary || village;
            !def.state_owned
                && !(full && counts_toward_node_cap(def.tier))
                && fits
                && allowed(def, self.nodes, node)
                && self.is_known(def, group, node)
                && self.wanted(&site, self.db.starting_recipe(def.index), Fx::ONE)
        })
    }

    /// Whether the group may use some method of the type at the node.
    fn is_known(&self, def: &FacilityDef, group: i32, node: i32) -> bool {
        let nation = self.services.get::<NodeBanks>().nation_of(self.nodes, node);
        may_found(self.world, self.db, def, group, nation)
    }

    /// The other types facility `f` could become, before their cost, each with the node as it is
    /// after the change.
    fn uses_of(&self, f: usize, adds: bool) -> impl Iterator<Item = (&FacilityDef, Site<'_>)> + '_ {
        let facilities = self.world.get::<FacilityTable>();
        let (current, node) = (facilities.def_index[f], facilities.node[f]);
        let group = facilities.group[f];
        self.db.facilities.iter().filter_map(move |def| {
            let fits = def.index != current
                && !(adds && counts_toward_node_cap(def.tier))
                && may_stand(def, self.nodes, node)
                && self.is_known(def, group, node);
            let recipe = self.db.starting_recipe(def.index);
            let site = fits.then(|| self.site_after(f, recipe))?;
            self.wanted(&site, recipe, Fx::ONE).then_some((def, site))
        })
    }

    /// The seed every project of the group at the node with seed would buy first, priced in
    /// reach; only for the projects whose other costs `cash` covers.
    fn seed_costs(&self, node: i32, group: i32, cash: i64) -> SeedCosts {
        let mut seeds = self.use_seed_costs(node, group, cash);
        if cash > 0 {
            self.new_seed_costs(node, group, cash, &mut seeds);
        }
        seeds
    }

    /// The seed quote of every new seed type at the node whose other costs `cash` covers.
    fn new_seed_costs(&self, node: i32, group: i32, cash: i64, seeds: &mut SeedCosts) {
        let (db, config) = (self.db, &self.db.config);
        if self.world.get::<LandState>().free(node as usize) <= 0 {
            return;
        }
        let plot = land_price(self.world, self.nodes, config, node as usize);
        for def in self.new_types(node, group, false) {
            let tier = def.tier as usize;
            let cost = config.facility_value[tier] + config.facility_start_cash[tier] + plot;
            if cost <= cash && needs_seed(db, def.index) {
                let site = self.new_site(node, def.index);
                seeds.new.insert(def.index, self.seed_quote(site));
            }
        }
    }

    /// The seed quote of every change of use of the group's facilities at the node to a seed
    /// type, where `cash` covers the conversion.
    fn use_seed_costs(&self, node: i32, group: i32, cash: i64) -> SeedCosts {
        let mut seeds = SeedCosts::default();
        if cash <= 0 {
            return seeds;
        }
        let (db, config) = (self.db, &self.db.config);
        let facilities = self.world.get::<FacilityTable>();
        let own = self.sys.facilities_at[node as usize]
            .iter()
            .map(|&f| f as usize)
            .filter(|&f| {
                facilities.repurposable[f] != 0
                    && !has_crop(self.world, f)
                    && !is_closing(self.world, f)
                    && facilities.level[f] != 0
                    && facilities.group[f] == group
                    && facilities.owner[f] == OWNER_NPC
            });
        for f in own {
            let seeded = self
                .uses_of(f, false)
                .map(|(def, _)| def)
                .filter(|def| repurpose_cost(def, config) <= cash && needs_seed(db, def.index));
            for def in seeded {
                let quote = self.seed_quote(self.changed_site(f, def.index));
                // Seed coins on a negative cash (a loaded save) would not buy it: out.
                let quote = quote.filter(|&q| q == 0 || facilities.cash[f] >= 0);
                seeds.uses.insert((f, def.index), quote);
            }
        }
        seeds
    }

    /// One site's seed quote on the shelves as they stand.
    fn seed_quote(&self, site: SeedSite) -> Option<i64> {
        seed_cost(
            self.world,
            self.services,
            self.db,
            site,
            &mut SeedTaken::new(),
        )
    }

    /// Whether the chosen project's seed still costs what it was weighed at and will be paid,
    /// before anything moves: a converted facility holds its seed's coins only on top of a cash
    /// of at least nothing (a loaded save may hold less).
    fn seed_still_quoted(&self, node: i32, project: &Project) -> bool {
        if project.facility >= 0 && !project.repurpose {
            return true; // an expansion buys no seed
        }
        let site = if project.facility >= 0 {
            let f = project.facility as usize;
            if project.seed > 0 && self.world.get::<FacilityTable>().cash[f] < 0 {
                return false;
            }
            self.changed_site(f, project.def)
        } else {
            self.new_site(node, project.def)
        };
        let quote = seed_cost(
            self.world,
            self.services,
            self.db,
            site,
            &mut SeedTaken::new(),
        );
        quote == Some(project.seed)
    }

    fn repurpose(&mut self, group: i32, project: &Project) {
        let f = project.facility as usize;
        self.world.facility_basis.reset(f);
        self.world.get_mut::<FacilityTable>().change_use(
            f,
            project.def,
            self.db.starting_method(project.def),
        );
        consign_unused_store(self.world, self.db, self.nodes, f);
        withdraw_facility(self.world, self.events, self.turn, f);
        let first = project.first_costs();
        if first.total() > 0 {
            transfer(
                self.world,
                Account::Group(group),
                Account::Facility(f as i32),
                first.total(),
                TransferKind::Seeding,
            );
        }
        self.read_uses(self.world.get::<FacilityTable>().node[f]);
        // `seed_still_quoted` and the raised money stand behind this purchase.
        let right = first.buy(self.world, (self.db, self.services), f, self.turn + 1);
        self.events.publish(FacilityRepurposed {
            facility: project.facility,
            def_index: project.def,
        });
        if let Some(right) = right {
            self.events.publish(right);
        }
    }

    fn expand(&mut self, project: &Project, paid: i64) {
        self.world
            .facility_basis
            .add(project.facility as usize, self.turn, paid);
        let facilities = self.world.get_mut::<FacilityTable>();
        let f = project.facility as usize;
        facilities.level[f] += 1;
        self.events.publish(FacilityExpanded {
            facility: project.facility,
            level: facilities.level[f],
        });
    }

    fn found(&mut self, node: i32, group: i32, project: &Project) {
        let id = found_facility(
            (self.world, self.events),
            (self.db, self.services),
            Founding {
                node,
                group,
                def_index: project.def,
                cost: project.works(),
                opens: self.turn + 1,
            },
        );
        // `seed_still_quoted` and the raised money stand behind this founding.
        debug_assert!(id.is_some(), "a weighed founding stands");
        if let Some(id) = id {
            self.sys.facilities_at[node as usize].push(id as i32);
            self.read_uses(node);
        }
    }

    /// A founded or changed facility brings its own inputs to the node.
    fn read_uses(&mut self, node: i32) {
        let rows = &self.sys.facilities_at[node as usize];
        let used = &mut self.sys.used;
        used.refresh(self.db, self.world.get(), node, rows);
    }

    fn richest_at(&mut self, node: i32, nation_node: i32) -> i32 {
        self.sys.list_new_groups(self.world.get::<GroupTable>());
        let groups = self.world.get::<GroupTable>();
        let mut best = -1;
        for &g in &self.sys.groups_at[node as usize] {
            if groups.kind[g as usize] == KIND_PRIVATE_ENTERPRISE {
                best = richer_of(groups, best, g);
            }
        }
        for &g in &self.sys.groups_at[nation_node as usize] {
            let kind = groups.kind[g as usize];
            if kind == KIND_COMPANY || kind == KIND_STATE_ENTERPRISE {
                best = richer_of(groups, best, g);
            }
        }
        best
    }

    /// Within the group's cash and the payback limit, and a greater gain per coin than the best so far.
    fn better(&self, gain: i64, cost: i64, best: &Project, cash: i64) -> bool {
        if gain <= 0 || cost > cash {
            return false;
        }
        let years = i64::from(self.db.config.investment_payback_years);
        if gain
            .wrapping_mul(i64::from(WEEKS_PER_YEAR))
            .wrapping_mul(years)
            < cost
        {
            return false;
        }
        best.is_beaten_by(gain, cost)
    }

    /// A week's output of one level one facility at what it brings where it sells, less its inputs
    /// where it buys them, run with its aid or without, whichever earns more (aid redesign 5.2);
    /// 0 when an input is not in reach, as it cannot run.
    fn unit_margin(&self, site: &Site, recipe: &RecipeDef) -> i64 {
        let config = &self.db.config;
        let markets = self.world.get::<MarketStore>();
        let roads = self.services.get();
        let cost = |lines: &[RecipeLine]| -> Option<i64> {
            let price = |good| input_price(self.nodes, markets, roads, site.node, good);
            lines
                .iter()
                .map(|l| Some(i64::from(l.quantity) * price(l.good)?))
                .sum()
        };
        let Some(inputs) = cost(&recipe.inputs) else {
            return 0;
        };
        // A new facility's run at the recipe as written: its inputs' lowest grade caps the output.
        let cap = recipe.inputs.iter().map(|l| l.good.grade()).min();
        let cap = cap.unwrap_or(QualityGrade::Best);
        let mut output = 0i64;
        let mut gap = 0i64;
        for line in &recipe.outputs {
            let price = site.sold_at.net_price(site.node, line.good);
            output += i64::from(line.quantity) * price;
            let base_price = markets.good_base_price[line.good.0 as usize];
            let base = i64::from(line.quantity) * i64::from(base_price);
            output -= config.facility_output_wage.mul_int(base);
            if line.good.grade() < cap {
                let moved = config
                    .facility_aided_grade_up
                    .mul_int(i64::from(line.quantity));
                let higher = GoodId(line.good.0 + 1);
                gap += moved * (site.sold_at.net_price(site.node, higher) - price);
            }
        }
        let unaided = match recipe.aid_kind {
            AidKind::Quantity => config.facility_unaided_output.mul_int(output),
            AidKind::None | AidKind::Quality => output,
        };
        let aided = cost(&recipe.aids).map(|aid| match recipe.aid_kind {
            AidKind::None => output,
            AidKind::Quantity => output - aid,
            AidKind::Quality => output + gap - aid,
        });
        aided.map_or(unaided, |aided| aided.max(unaided)) - inputs
    }

    fn wanted(&self, site: &Site, recipe: &RecipeDef, scale: Fx) -> bool {
        let node = site.node;
        let markets = self.world.get::<MarketStore>();
        let min_plan = self.db.config.investment_min_plan.raw();
        for (i, line) in recipe.outputs.iter().enumerate() {
            let Some((at, cell, _)) = site.sold_at.find(node, line.good) else {
                return false;
            };
            // The forecast plans a maker at the market of its first output.
            if i == 0 && self.world.get::<DemandForecast>().plan[cell] < min_plan {
                return false;
            }
            // The market's own price shows it is short; the road charge is `unit_margin`'s.
            if markets.price[cell] < markets.good_base_price[line.good.0 as usize] {
                return false;
            }
            let enough = scale.mul_int(i64::from(line.quantity)) * STOCK_WEEKS_ENOUGH;
            let stock = i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell));
            let weeks = kept_weeks(self.services, at as i32, line.good.0, self.turn);
            let weekly = i64::from(markets.weekly_demand[cell]);
            if free_stock(stock, weekly, weeks) > enough {
                return false;
            }
        }
        for line in &recipe.inputs {
            let nearest = find_nearest_market(self.nodes, markets, node, line.good.0);
            let Some((_, cell)) = nearest else {
                return false;
            };
            // A farm's seed is asked for one week: its harvest feeds it after that.
            let seed = recipe
                .outputs
                .iter()
                .any(|o| o.good.base_index() == line.good.base_index());
            let weeks = if seed { 1 } else { INPUT_WEEKS_AT_HAND };
            let at_hand = scale.mul_int(i64::from(line.quantity)) * weeks;
            if i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell)) < at_hand {
                return false;
            }
        }
        true
    }
}

/// The first group in table order wins a tie, whichever list it came from.
fn richer_of(groups: &GroupTable, best: i32, g: i32) -> i32 {
    let gi = g as usize;
    if groups.is_player[gi] != 0 {
        return best;
    }
    if best < 0 || groups.cash[gi] > groups.cash[best as usize] {
        return g;
    }
    if groups.cash[gi] == groups.cash[best as usize] && g < best {
        g
    } else {
        best
    }
}

/// A paid new-facility project: `cost` is the building, the plot and the start cash; the first
/// seed and a mine's first right come on top of it. `opens` is the first turn it works in.
pub(crate) struct Founding {
    pub node: i32,
    pub group: i32,
    pub def_index: i32,
    pub cost: i64,
    pub opens: i32,
}

/// What founding `project` takes from its group now: its cost, its first costs and the node
/// family's stake; `None` when it cannot buy its seed or its right.
pub(crate) fn founding_cost(
    world: &WorldState,
    (db, services): (&GameDatabase, &Services),
    project: &Founding,
) -> Option<(i64, FirstCosts)> {
    let site = SeedSite::new_at(
        world,
        project.node,
        project.def_index,
        db.starting_method(project.def_index),
    );
    let first = FirstCosts::quote(world, (db, services), site, Founder::Owner)?;
    let stake = if family_at_node(world, project.node) < 0 {
        db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
    } else {
        0
    };
    Some((project.cost + first.total() + stake, first))
}

/// Shared by normal investment and a prehistory boom, including land, family staking and wages.
/// Founds nothing and changes nothing, `None`, unless the group can pay `founding_cost` now.
pub(crate) fn found_facility(
    (world, events): (&mut WorldState, &mut EventBus),
    (db, services): (&GameDatabase, &Services),
    project: Founding,
) -> Option<usize> {
    let (total, first) = founding_cost(world, (db, services), &project)?;
    let Founding {
        node,
        group,
        def_index,
        cost,
        opens,
    } = project;
    if world.get::<GroupTable>().cash[group as usize] < total {
        return None;
    }
    let config = &db.config;
    let payer = Account::Group(group);
    if family_at_node(world, node) < 0 {
        let family = world
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
        let stake = transfer(
            world,
            payer,
            Account::Group(family),
            config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize],
            TransferKind::Seeding,
        );
        world
            .group_statements
            .record_founding(family as usize, stake, TransferKind::Seeding);
    }
    let tier = db.facilities[def_index as usize].tier as usize;
    let start = config.facility_start_cash[tier];
    let land = world.get_mut::<LandState>();
    if land.free(node as usize) > 0 {
        land.used[node as usize] += 1;
    }
    let paid = transfer(
        world,
        payer,
        Account::Households(node),
        cost - start,
        TransferKind::Construction,
    );
    let facilities = world.get_mut::<FacilityTable>();
    let id = facilities.add(NewFacility {
        node,
        def_index,
        owner: OWNER_NPC,
        mode: MODE_AUTOMATED,
        level: 1,
        efficiency: Fx::ONE,
        cash: 0,
        method: db.starting_method(def_index),
        method_turn: -1,
    });
    facilities.group[id] = group;
    // This payment combines the building and land. A partial payment has no allocation.
    if paid == cost - start {
        let turn = world.get::<crate::SimClock>().turn;
        world
            .facility_basis
            .found(id, turn, config.facility_value[tier]);
    }
    transfer(
        world,
        payer,
        Account::Facility(id as i32),
        start + first.total(),
        TransferKind::Seeding,
    );
    let right = first.buy(world, (db, services), id, opens);
    events.publish(FacilityFounded {
        facility: id as i32,
        group,
    });
    if let Some(right) = right {
        events.publish(right);
    }
    Some(id)
}

#[cfg(test)]
mod aid_tests;
#[cfg(test)]
mod cap_tests;
#[cfg(test)]
mod far_owner_tests;
#[cfg(test)]
mod margin_tests;
#[cfg(test)]
mod method_tests;
#[cfg(test)]
mod plan_tests;
#[cfg(test)]
pub(crate) mod right_tests;
#[cfg(test)]
mod seed_tests;
