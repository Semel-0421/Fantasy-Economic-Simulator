//! `agents.investment` (C# `InvestmentSystem`, `FacilityExpansion`, `FacilityRepurpose` in
//! `FacilityInvestment.cs`, DEC-080, DEC-097, DEC-125, DEC-128, DEC-135): once a year the richest
//! group that may act at each node takes the projects paying back fastest, an expansion, a change of
//! use or a new facility, raising corporate bonds for what its own money lacks. Founded companies
//! take any turns left in their own town, then local purses can found one new company. Families
//! that hold facilities there, seated in the town or elsewhere, extend or change their own.
mod companies;

use super::asset_prices::Refs;
use super::bond_desk::{offered, CompanyRooms};
use super::companies::{founding::Candidates, is_founded, keeps_out, reserve_of};
use super::credit::{BondOffers, CreditStats};
use super::development::DevelopmentState;
use super::eras::founding::{best_start, method_turn, NewWorkshop, Start};
use super::facilities::closing::is_leaving;
use super::facilities::{founding, FacilityTable, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use super::groups::{GroupTable, KIND_COMPANY, KIND_PRIVATE_ENTERPRISE, KIND_STATE_ENTERPRISE};
use super::input_store::consign_unused_store;
use super::money_ledger::family_at_node;
use super::places::{allowed, is_land};
use super::plots::{plot_for, take_plot, Plot};
use super::production::first_costs::FirstCosts;
use super::production::lines::GoodsUsed;
use super::production::seed::SeedSite;
use super::purses::PurseState;
use super::recipe_profit::{RecipeSite, Terms};
use super::requests::settle::withdraw_facility;
use super::research::{terms_of, Dues};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::economy::mining_rights::Founder;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::{Fx, IndustryTier, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method, RecipeDef};
use fes_data::SimulationConfig;
use std::borrow::Cow;

/// C# `FinanceOrder.Investment`.
pub const ORDER: i32 = sim_order::LATE + 21;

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
    /// The method that a new facility or a new use starts on.
    method: Option<Method>,
    /// What that buys before its first week, within `cost`.
    first: FirstCosts,
    /// Where a new facility is built, its price within `cost`.
    plot: Option<Plot>,
}

impl Project {
    fn founding(&self, node: i32, group: i32, turn: i32) -> Founding {
        let plot = self.plot.expect("a new facility has its plot");
        Founding {
            node,
            group,
            def_index: self.def,
            method: self.method.expect("a new facility has its method"),
            equipped: false,
            plot,
            cost: self.works() - plot.cost(),
            opens: turn + 1,
        }
    }

    /// `cost` without what the facility buys itself.
    fn works(&self) -> i64 {
        self.cost - self.first.total()
    }

    /// By gain per coin; no project yet is beaten by any.
    fn is_beaten_by(&self, gain: i64, cost: i64) -> bool {
        let per_coin = |gain: i64, other: i64| i128::from(gain) * i128::from(other);
        self.cost == 0 || per_coin(gain, self.cost) > per_coin(self.gain, cost)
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
        super::local_rule::year_of_works(ctx);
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
            founders: Candidates::of(&ctx.world, s),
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
            if facilities.level[f] > 0 {
                self.facilities_at[facilities.node[f] as usize].push(f as i32);
            }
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

struct Investor<'a> {
    founders: Candidates,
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
    fn site<'s>(&'s self, node: i32, used: Cow<'s, GoodsUsed>) -> RecipeSite<'s> {
        let reads = (&*self.world, self.services);
        RecipeSite::new(reads, self.db, (node, self.turn), used)
    }

    /// The node as its facilities stand. A new facility leaves its own sales where they are: it
    /// is no user of what it makes.
    fn site_at(&self, node: i32) -> RecipeSite<'_> {
        self.site(node, Cow::Borrowed(&self.sys.used))
    }

    /// The node of facility `f` once it runs `recipe`.
    fn site_after(&self, f: usize, recipe: &RecipeDef) -> RecipeSite<'_> {
        let facilities = self.world.get::<FacilityTable>();
        let node = facilities.node[f];
        let rows = &self.sys.facilities_at[node as usize];
        let used = GoodsUsed::after_change(self.db, facilities, rows, (f, recipe));
        self.site(node, Cow::Owned(used))
    }

    /// The investor and the founded companies share the town's limit. What a family
    /// did as the investor counts toward its own limit.
    fn invest_at(&mut self, node: i32, nation_node: i32) {
        if !is_land(self.nodes, node) {
            return;
        }
        let companies = self.companies_at(node);
        let limit = self.db.config.investment_projects_per_node;
        let investors: Vec<i32> = (0..limit)
            .map_while(|_| self.invest(node, nation_node))
            .collect();
        let left = self.invest_companies(node, &companies, limit - investors.len() as i32);
        if left > 0 {
            self.found_companies(node);
        }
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
        let count = self.weigh_expansions(node, group, cash, &mut best);
        self.weigh_new_uses(node, group, cash, &mut best);
        if scope == Scope::Town {
            let planned = self.world.get::<DevelopmentState>().land_projects_at(node);
            // Planned land projects hold their places (DEC-135); at the cap only primaries (DEC-139) may still be founded.
            let full = count + planned >= self.db.config.investment_max_per_node;
            self.weigh_new_facilities(node, group, cash, full, None, &mut best);
        }
        best
    }

    /// Carries out the best project of `group` at the node, if it can pay for one.
    fn invest_for(&mut self, group: i32, node: i32, scope: Scope) -> bool {
        if keeps_out(self.world, group) {
            return false;
        }
        let g = group as usize;
        let db = self.db;
        let config = &db.config;
        // Keeps back what staking the node's family could take; corporate bonds may add to it (DEC-097).
        let groups = self.world.get::<GroupTable>();
        let reserve = if is_founded(self.world, group) {
            reserve_of(self.world, config, group)
        } else {
            config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
        };
        let own = groups.cash[g] - reserve;
        let purses = self.world.get::<PurseState>();
        let nation = purses.node_float[groups.node[g] as usize];
        let credit =
            if config.company_debt_share.raw() > 0 && (nation as usize) < purses.nation_count {
                let room = self.sys.rooms.room(self.world, config, g);
                room.min(offered(
                    self.offers,
                    self.world,
                    config,
                    self.turn,
                    nation,
                    group,
                ))
            } else {
                0
            };
        let (bonds, issue) = self.project_funds(group, nation, credit);
        let mut cash = own + bonds;
        // A share issue can pay only for the project, never to replenish the reserve.
        if cash >= 0 {
            cash = cash.saturating_add(issue.as_ref().map_or(0, |i| i.room));
        }
        let best = self.best_project(node, group, cash, scope);
        if best.def < 0 {
            return false;
        }
        let need = best.cost - own;
        if need > 0 && !self.fund_project(group, nation, credit, need, (bonds, issue)) {
            return false;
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
                || is_leaving(self.world, f)
            {
                continue;
            }
            let at = facilities.level[f];
            let grown = output_scale(at + 1, config);
            let recipe = facilities.recipe_of(self.db, f);
            let cost = expansion_cost(def, at, config);
            if cost > cash || !expansion_possible(def, at, config) || !site.wanted(recipe, grown) {
                continue;
            }
            let step = grown - output_scale(at, config);
            let gain = step.mul_int(site.unit_margin(recipe, grown, self.terms(f)))
                - config.facility_upkeep[def.tier as usize];
            if self.pays(gain, cost, cash) && best.is_beaten_by(gain, cost) {
                *best = Project {
                    facility: f as i32,
                    def: def.index,
                    cost,
                    gain,
                    ..Project::default()
                };
            }
        }
        count
    }

    fn node_full(&self, node: i32) -> bool {
        let facilities = self.world.get::<FacilityTable>();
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
        counted + planned >= self.db.config.investment_max_per_node
    }

    /// DEC-125: a facility the group took over after a bankruptcy may become a type that earns
    /// more, for what it gains over what it earns now.
    fn weigh_new_uses(&self, node: i32, group: i32, cash: i64, best: &mut Project) {
        let facilities = self.world.get::<FacilityTable>();
        let full = self.node_full(node);
        let site = self.site_at(node);
        for &f in &self.sys.facilities_at[node as usize] {
            let f = f as usize;
            if facilities.repurposable[f] == 0
                || has_crop(self.world, f)
                || is_leaving(self.world, f)
                || facilities.level[f] == 0
                || facilities.group[f] != group
                || facilities.owner[f] != OWNER_NPC
            {
                continue;
            }
            let current = &self.db.facilities[facilities.def_index[f] as usize];
            let runs = facilities.recipe_of(self.db, f);
            let now = site
                .weekly_gain(current, runs, facilities.level[f], self.terms(f))
                .max(0);
            let adds = full && !counts_toward_node_cap(current.tier);
            self.weigh_uses_of(f, (now, cash), adds, best);
        }
    }

    /// The other types facility `f`, now earning `now`, could become.
    /// With `adds` set, a type that counts toward the node cap is out.
    fn weigh_uses_of(&self, f: usize, (now, cash): (i64, i64), adds: bool, best: &mut Project) {
        for new in self.uses_of(f, adds) {
            let works = repurpose_cost(new.def, &self.db.config);
            self.weigh_start(&new, (works, now, cash), None, best);
        }
    }

    fn weigh_new_facilities(
        &self,
        node: i32,
        group: i32,
        cash: i64,
        full: bool,
        trade: Option<i32>,
        best: &mut Project,
    ) {
        let config = &self.db.config;
        let buyer = Account::Group(group);
        let Some(plot) = plot_for(self.world, (self.nodes, config), node, buyer) else {
            return; // DEC-128: no plot to build on
        };
        for new in self.new_types(node, group, full) {
            if trade.is_some_and(|trade| {
                super::regional_guilds::trade_of(self.db, new.def.index) != trade
            }) {
                continue;
            }
            let tier = new.def.tier as usize;
            let works =
                config.facility_value[tier] + config.facility_start_cash[tier] + plot.cost();
            self.weigh_start(&new, (works, 0, cash), Some(plot), best);
        }
    }

    /// Takes the best way to start `new` as the project if it beats the one so far.
    fn weigh_start(
        &self,
        new: &NewWorkshop,
        (works, now, cash): (i64, i64, i64),
        plot: Option<Plot>,
        best: &mut Project,
    ) {
        let Some(start) = self.best_way(new, (works, now, cash)) else {
            return;
        };
        let cost = works + start.first.total();
        if best.is_beaten_by(start.gain, cost) {
            *best = Project {
                facility: new.row.map_or(-1, |f| f as i32),
                def: new.def.index,
                cost,
                gain: start.gain,
                repurpose: new.row.is_some(),
                method: Some(start.method),
                first: start.first,
                plot,
            };
        }
    }

    /// What the owner of workshop `f` counts on by its method.
    fn terms(&self, f: usize) -> Terms {
        let refs = Refs {
            db: self.db,
            nodes: self.services.get(),
            banks: self.services.get(),
        };
        terms_of(Dues::of_workshop(self.world, refs, f))
    }

    /// The best start of `new` that pays within `cash`, for `works` beside its first costs and for
    /// what it earns more than `now`.
    fn best_way(&self, new: &NewWorkshop, (works, now, cash): (i64, i64, i64)) -> Option<Start> {
        if works > cash {
            return None; // the cheap check first
        }
        let start = |(method, site): (Method, RecipeSite)| {
            // A method whose seed, right or machines are not in reach drops out here, so the next
            // best may win.
            let first = new.first_costs(method)?;
            let recipe = &self.db.recipes[method.recipe];
            let gain = site.weekly_gain(new.def, recipe, 1, new.terms(method)) - now;
            let start = Start {
                method,
                first,
                gain,
            };
            self.pays(gain, works + first.total(), cash)
                .then_some(start)
        };
        best_start(self.ways(new).filter_map(start))
    }

    /// The methods open to `new` that make what its place asks for, each with that place as it is
    /// once `new` stands.
    fn ways<'s>(
        &'s self,
        new: &NewWorkshop<'s>,
    ) -> impl Iterator<Item = (Method, RecipeSite<'s>)> + 's {
        let (node, row) = (new.node, new.row);
        new.methods().into_iter().filter_map(move |method| {
            let recipe = &self.db.recipes[method.recipe];
            let site = row.map_or_else(|| self.site_at(node), |f| self.site_after(f, recipe));
            site.wanted(recipe, Fx::ONE).then_some((method, site))
        })
    }

    /// The types the group could found at the node, before what they make and cost.
    fn new_types(
        &self,
        node: i32,
        group: i32,
        full: bool,
    ) -> impl Iterator<Item = NewWorkshop<'_>> + '_ {
        // Any node may work goods; only villages have the land for primary producers.
        let village = self.nodes.level_of(node) == WorldLevel::Village;
        let fits = move |def: &&FacilityDef| {
            !def.state_owned
                && !(full && counts_toward_node_cap(def.tier))
                && (def.tier != IndustryTier::Primary || village)
                && allowed(def, self.nodes, node)
        };
        let types = self.db.facilities.iter().filter(fits);
        // A prospective private mine has no state exemption for kept methods.
        let group = if group == -1 {
            self.world.get::<GroupTable>().count() as i32
        } else {
            group
        };
        types.map(move |def| NewWorkshop::founded(self.reads(), def, node, Founder::Group(group)))
    }

    /// The other types facility `f` could become, before what they make and cost.
    fn uses_of(&self, f: usize, adds: bool) -> impl Iterator<Item = NewWorkshop<'_>> + '_ {
        let facilities = self.world.get::<FacilityTable>();
        let (current, node) = (facilities.def_index[f], facilities.node[f]);
        let fits = move |def: &&FacilityDef| {
            def.index != current
                && !(adds && counts_toward_node_cap(def.tier))
                && may_stand(def, self.nodes, node)
        };
        let types = self.db.facilities.iter().filter(fits);
        types.map(move |def| NewWorkshop::changed(self.reads(), def, f))
    }

    fn reads(&self) -> (&WorldState, &GameDatabase, &Services) {
        (self.world, self.db, self.services)
    }

    fn repurpose(&mut self, group: i32, project: &Project) {
        let f = project.facility as usize;
        let def = &self.db.facilities[project.def as usize];
        let method = project.method.unwrap_or(def.methods[0]);
        self.world.facility_basis.reset(f);
        founding::change_use(self.world, self.services, f, project.def, method.era);
        self.world.get_mut::<FacilityTable>().method_turn[f] = method_turn(def, method, self.turn);
        let first = project.first;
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
        // `best_project` quoted it this turn and nothing has traded since.
        let right = first.buy(self.world, (self.db, self.services), f, self.turn + 1);
        consign_unused_store(self.world, self.db, self.nodes, f);
        withdraw_facility(self.world, self.events, self.turn, f);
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

    fn found(&mut self, node: i32, group: i32, project: &Project) -> Option<usize> {
        let id = found_facility(
            (self.world, self.events),
            (self.db, self.services),
            project.founding(node, group, self.turn),
        );
        // `best_project` and the raised money stand behind this founding.
        debug_assert!(id.is_some(), "a weighed founding stands");
        if let Some(id) = id {
            self.sys.facilities_at[node as usize].push(id as i32);
            self.read_uses(node);
        }
        id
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
            let is_public = kind == KIND_COMPANY && !is_founded(self.world, g);
            if is_public || kind == KIND_STATE_ENTERPRISE {
                best = richer_of(groups, best, g);
            }
        }
        best
    }

    /// Within the group's cash and the payback limit.
    fn pays(&self, gain: i64, cost: i64, cash: i64) -> bool {
        let years = i64::from(self.db.config.investment_payback_years);
        let earned = gain
            .wrapping_mul(i64::from(WEEKS_PER_YEAR))
            .wrapping_mul(years);
        gain > 0 && cost <= cash && earned >= cost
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

/// A paid new-facility project: `cost` is the building and the start cash; the plot, what `method`
/// buys first and the family's stake come on top of it. `opens` is the first turn it works in.
pub(crate) struct Founding {
    pub node: i32,
    pub group: i32,
    pub def_index: i32,
    pub method: Method,
    /// Before the game: its machines were built in long ago.
    pub equipped: bool,
    pub plot: Plot,
    pub cost: i64,
    pub opens: i32,
}

/// What founding `project` takes from its group now: its cost, the plot, its first costs and the
/// node family's stake; `None` when it cannot buy its seed, its right or its machines.
pub(crate) fn founding_cost(
    world: &WorldState,
    (db, services): (&GameDatabase, &Services),
    project: &Founding,
) -> Option<(i64, FirstCosts)> {
    let def = &db.facilities[project.def_index as usize];
    let site = SeedSite::new_at(world, project.node, def.index, project.method.era);
    // The first method of a type is the one without machines.
    let method = if project.equipped {
        def.methods[0]
    } else {
        project.method
    };
    let founder = Founder::Group(project.group);
    let first = FirstCosts::quote(world, (db, services), site, method, founder)?;
    let stake = if family_at_node(world, project.node) < 0 {
        db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
    } else {
        0
    };
    let total = project.cost + project.plot.cost() + first.total() + stake;
    Some((total, first))
}

impl Founding {
    /// The row it opens as, before its coins.
    fn row(&self, db: &GameDatabase, turn: i32) -> NewFacility {
        let def = &db.facilities[self.def_index as usize];
        NewFacility {
            node: self.node,
            def_index: self.def_index,
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: self.method.era,
            method_turn: if self.equipped {
                -1
            } else {
                method_turn(def, self.method, turn)
            },
        }
    }
}

/// Shared by normal investment and a prehistory boom, including land, family staking and wages.
/// Founds nothing and changes nothing, `None`, unless the group can pay `founding_cost` now.
pub(crate) fn found_facility(
    (world, events): (&mut WorldState, &mut EventBus),
    (db, services): (&GameDatabase, &Services),
    project: Founding,
) -> Option<usize> {
    let (total, first) = founding_cost(world, (db, services), &project)?;
    let (node, group, plot) = (project.node, project.group, project.plot);
    if world.get::<GroupTable>().cash[group as usize] < total {
        return None;
    }
    let config = &db.config;
    let payer = Account::Group(group);
    let kind = TransferKind::Construction;
    let for_plot = take_plot(world, (services.get(), config), plot, node, payer, kind)?;
    if family_at_node(world, node) < 0 {
        stake_family(world, config, node, payer);
    }
    let tier = db.facilities[project.def_index as usize].tier as usize;
    let start = config.facility_start_cash[tier];
    let building = project.cost - start;
    let paid = transfer(world, payer, Account::Households(node), building, kind);
    let turn = world.get::<crate::SimClock>().turn;
    let id = founding::found(world, services, project.row(db, turn), group);
    // A partial payment has no allocation.
    if (for_plot, paid) == (plot.cost(), building) {
        let value = config.facility_value[tier];
        world.facility_basis.found(id, turn, value);
    }
    transfer(
        world,
        payer,
        Account::Facility(id as i32),
        start + first.total(),
        TransferKind::Seeding,
    );
    let right = first.buy_at_founding(world, (db, services), id, project.opens);
    events.publish(FacilityFounded {
        facility: id as i32,
        group,
    });
    if let Some(right) = right {
        events.publish(right);
    }
    Some(id)
}

/// `payer` stakes a first family at the node.
fn stake_family(world: &mut WorldState, config: &SimulationConfig, node: i32, payer: Account) {
    let groups = world.get_mut::<GroupTable>();
    let family = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
    let stake = transfer(
        world,
        payer,
        Account::Group(family),
        config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize],
        TransferKind::Seeding,
    );
    world
        .group_statements
        .record_founding(family as usize, stake, TransferKind::Seeding, false);
}

#[cfg(test)]
pub(crate) mod aid_tests;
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
