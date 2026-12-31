//! `agents.state_projects` (C# `StateProjectSystem`, DEC-072, DEC-128, DEC-135): once a year each
//! nation plans land development from its reserve above target, by what holds it back; one project
//! at a time starts as the reserve can pay, and farmland and mines open state-enterprise facilities.
mod buildings;
pub(crate) mod on_land;
pub(crate) mod on_tiles;
use super::banks::BankState;
use super::buildings::BuildingState;
use super::development::{DevelopmentState, StateProject};
use super::eras::founding::{is_late, method_turn, NewWorkshop};
use super::facilities::{founding, FacilityTable, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use super::groups::{GroupTable, KIND_PRIVATE_ENTERPRISE};
use super::land::LandState;
use super::money_ledger::{family_at_node, state_excess};
use super::places::{add_prices, allowed, is_land, project_kind as kind, state_enterprise_of};
use super::plots;
use super::production::first_costs::FirstCosts;
use super::purses::PurseState;
use super::research::{may_found, Research};
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::road_works::RoadPlan;
use crate::context::{Services, SimContext};
use crate::economy::mining_rights::Founder;
use crate::economy::{HouseholdCash, HouseholdState, MarketStore};
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::roads::MAX_CONDITION;
use crate::world::{
    NodeBanks, NodePorts, NodeTable, RoadState, RouteTable, TileGround, TileWorks, Way, WorkKind,
    WorldState,
};
use fes_core::{Fx, IndustryTier, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
use on_land::{NewLand, Opening};
use on_tiles::FreeLand;

/// C# `FinanceOrder.StateProjects`.
pub const ORDER: i32 = sim_order::LATE + 18;

/// A state project was finished (C# `StateProjectFinished`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StateProjectFinished {
    pub kind: u8,
    pub node: i32,
    pub turn: i32,
}

/// In the data, state-owned primary producers are the mines.
pub fn is_mine(def: &FacilityDef) -> bool {
    def.tier == IndustryTier::Primary && def.state_owned
}

/// Other primary producers work farmland.
pub fn is_farm(def: &FacilityDef) -> bool {
    def.tier == IndustryTier::Primary && !def.state_owned
}

/// G9: the part of the treasury's excess that goes into works, by the king's type.
pub fn project_share(config: &fes_data::SimulationConfig, king: Ruling) -> Fx {
    let tilt = Fx::from_permille(config.dispositions.project_tilt_permille);
    let share = match king {
        Ruling::Improver => config.state_project_share + tilt,
        Ruling::Extractor => config.state_project_share - tilt,
        Ruling::Matcher => config.state_project_share,
    };
    share.clamp(Fx::ZERO, Fx::ONE)
}

/// `agents.state_projects`. `count` is scratch: live facilities per node.
#[derive(Default)]
pub struct StateProjectSystem {
    count: Vec<i32>,
}

impl System for StateProjectSystem {
    fn id(&self) -> &'static str {
        "agents.state_projects"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let new_year = ctx.clock().is_new_year() && ctx.turn() > 0;
        // The first of those who build by the books of a year closes them.
        if let Some(books) = ctx
            .world
            .try_get_mut::<BuildingState>()
            .filter(|_| new_year)
        {
            books.close_year();
        }
        let mut p = Planner::new(ctx, &mut self.count);
        p.finish();
        let nations = p.banks.nation_count(p.nodes);
        if new_year {
            for n in 0..nations {
                p.plan(n);
            }
            p.world.get_mut::<DevelopmentState>().imports.fill(0);
        }
        p.start_next(nations);
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};

        vec![LiveValue::new(
            "StateProjectSystem.count",
            Written::YearOpening,
            self.count.iter().map(|&x| x as i64).collect(),
        )]
    }
}

struct Planner<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    db: &'a GameDatabase,
    services: &'a Services,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    routes: &'a RouteTable,
    ports: &'a NodePorts,
    /// `None` in a set whose tiles hold no roads.
    ground: Option<TileGround<'a>>,
    count: &'a mut Vec<i32>,
    turn: i32,
}

impl<'a> Planner<'a> {
    fn new(ctx: &'a mut SimContext, count: &'a mut Vec<i32>) -> Self {
        let turn = ctx.turn();
        let s = &ctx.services;
        Self {
            world: &mut ctx.world,
            events: &mut ctx.events,
            db: &s.database,
            services: s,
            nodes: s.get::<NodeTable>(),
            banks: s.get::<NodeBanks>(),
            routes: s.get::<RouteTable>(),
            ports: s.get::<NodePorts>(),
            ground: TileGround::of(s),
            count,
            turn,
        }
    }
}

impl Planner<'_> {
    fn development(&self) -> &DevelopmentState {
        self.world.get::<DevelopmentState>()
    }

    fn nation_nodes(&self, nation: i32) -> &[i32] {
        &self.world.get::<PurseState>().nation_nodes[nation as usize]
    }

    /// In each nation with nothing under way, its next reserved project, as soon as the reserve
    /// can pay for it.
    fn start_next(&mut self, nations: i32) {
        for n in 0..nations as usize {
            let Some(next) = self.next_to_start(n as i32) else {
                continue;
            };
            if !self.renew_way(next) {
                continue;
            }
            let project = self.development().projects[next].clone();
            let cost = self.cost_of(&project);
            let bank = self.world.get::<BankState>();
            let first = project.kind == kind::MINE
                && self
                    .db
                    .facilities
                    .get(project.def_index as usize)
                    .is_some_and(|d| d.key == "aether_mine")
                && !self.has_mine(project.nation, project.def_index);
            let funds = if first {
                state_excess(
                    self.world,
                    self.nodes,
                    self.banks,
                    &self.db.config,
                    project.nation,
                )
            } else {
                bank.spendable(n)
            };
            if funds < cost {
                continue;
            }
            // K-k: without tiles it is paid whole, on them week by week.
            if self.ground.is_none()
                && transfer(
                    self.world,
                    Account::BankReserve(n as i32),
                    Account::Households(project.node),
                    cost,
                    TransferKind::Purchase,
                ) < cost
            {
                continue;
            }
            let done = self.turn + self.weeks_of(&project);
            self.world.get_mut::<DevelopmentState>().projects[next].done_turn = done;
            self.begin_work(&project, done);
        }
    }

    /// The nation's next project not begun, or none while one is under construction. A finished
    /// farm waiting for its seed holds nothing back (lead, rework 2).
    fn next_to_start(&self, nation: i32) -> Option<usize> {
        let mut next = None;
        for (i, p) in self.development().projects.iter().enumerate() {
            if p.nation != nation {
                continue;
            }
            if p.done_turn >= 0 {
                self.built_since(p)?;
                continue; // finished, waiting for its seed
            }
            next = next.or(Some(i));
        }
        next
    }

    fn plan(&mut self, nation: i32) {
        let config = &self.db.config;
        // Unstarted projects make way for this year's; a farm that waited for its seed since an
        // earlier week gives up, freeing its land and room (lead, rework 2: pending the user).
        let turn = self.turn;
        // A6: a held nation keeps what it finished; it opens when the hold ends.
        let held = self.world.get::<BankState>().held(nation as usize);
        let projects = std::mem::take(&mut self.world.get_mut::<DevelopmentState>().projects);
        let is_old = |p: &StateProject| self.built_since(p).is_some_and(|week| week < turn);
        let gives_up =
            |p: &StateProject| p.nation == nation && (p.done_turn < 0 || is_old(p) && !held);
        let (given_up, kept): (Vec<_>, Vec<_>) = projects.into_iter().partition(gives_up);
        self.world.get_mut::<DevelopmentState>().projects = kept;
        given_up.iter().for_each(|p| self.give_up_work(p));
        self.count_facilities();
        if let Some(mine) = self.first_aether(nation) {
            // Reserve the vein before choosing a farm so the two cannot take the same tile.
            let slot = self.development().projects.len();
            self.world.get_mut::<DevelopmentState>().projects.push(mine);
            let farm = (self.necessity_gap_permille(nation) > 0)
                .then(|| self.site(kind::FARMLAND, nation));
            if let Some(farm) = farm.filter(|p| p.node >= 0) {
                self.reserve(slot, farm);
            }
            return;
        }
        let excess = state_excess(self.world, self.nodes, self.banks, config, nation);
        let king = self.banks.nation_node(self.nodes, nation);
        let king = self.world.get::<Dispositions>().ruler(king);
        let mut budget = project_share(config, king).mul_int(excess.max(0));
        let mut scores = [0i64; kind::COUNT];
        scores[kind::FARMLAND as usize] = self.necessity_gap_permille(nation);
        scores[kind::MINE as usize] = self.mined_goods_dearness_permille(nation);
        let imports = self.imports_permille(nation);
        let trade = i64::from(config.state_trade_score);
        scores[kind::HARBOR as usize] = imports + trade;
        scores[kind::HIGHWAY as usize] = imports + trade;
        scores[kind::ROAD as usize] = i64::from(config.state_road_score);
        let mut building = self.building(nation, king);
        if let Some((project, score)) = &building {
            scores[project.kind as usize] = *score;
        }
        for _ in 0..config.state_projects_per_year {
            let Some(best) = best_score(&scores) else {
                return;
            };
            let ready = building.take_if(|(project, _)| usize::from(project.kind) == best);
            let mut project = ready.map_or_else(|| self.site(best as u8, nation), |own| own.0);
            scores[best] = 0; // the next project of the year looks at what else holds it back
            if project.node < 0 {
                continue;
            }
            let cost = self.cost_of(&project);
            if cost > budget {
                continue;
            }
            budget -= cost;
            project.nation = nation;
            project.done_turn = -1;
            self.reserve(self.development().projects.len(), project);
        }
    }

    fn has_mine(&self, nation: i32, mine: i32) -> bool {
        let table = self.world.get::<FacilityTable>();
        (0..table.count()).any(|f| {
            table.level[f] > 0
                && table.def_index[f] == mine
                && self.banks.nation_of(self.nodes, table.node[f]) == nation
        })
    }

    /// The first source of stone cannot wait for the stone to fetch a high price (A2).
    fn first_aether(&self, nation: i32) -> Option<StateProject> {
        if self.db.last_era() < 3 {
            return None;
        }
        let mine = self
            .db
            .facilities
            .iter()
            .find(|def| def.key == "aether_mine")?;
        let power = self.db.tech(mine, 3)?;
        let underway = |p: &StateProject| {
            p.nation == nation && p.kind == kind::MINE && p.def_index == mine.index
        };
        if !self.world.get::<Research>().tree.finished(nation, power)
            || self.has_mine(nation, mine.index)
            || self.development().projects.iter().any(underway)
        {
            return None;
        }
        let project = self.site_for(kind::MINE, nation, Some(mine.index));
        (project.node >= 0).then_some(project)
    }

    fn count_facilities(&mut self) {
        self.count.clear();
        self.count.resize(self.nodes.count(), 0);
        let facilities = self.world.get::<FacilityTable>();
        for f in 0..facilities.count() {
            if facilities.level[f] > 0 {
                self.count[facilities.node[f] as usize] += 1;
            }
        }
    }

    fn necessity_gap_permille(&self, nation: i32) -> i64 {
        let population = self.world.get::<HouseholdState>();
        let (mut wanted, mut met) = (0i64, 0i64);
        for &node in self.nation_nodes(nation) {
            wanted += population.necessity_wanted[node as usize];
            met += population.necessity_met[node as usize];
        }
        if wanted <= 0 || met >= wanted {
            return 0;
        }
        (wanted - met) * 1000 / wanted
    }

    fn mined_goods_dearness_permille(&self, nation: i32) -> i64 {
        let markets = self.world.get::<MarketStore>();
        let nodes = self.nation_nodes(nation);
        let (mut price, mut anchor) = (0i64, 0i64);
        let mines = self.known_types(nation).filter(|def| is_mine(def));
        for def in mines {
            for good in self.traded_outputs(def) {
                add_prices(markets, nodes, good, &mut price, &mut anchor);
            }
        }
        if anchor > 0 && price > anchor {
            (price - anchor) * 1000 / anchor
        } else {
            0
        }
    }

    fn imports_permille(&self, nation: i32) -> i64 {
        let households = self.world.get::<HouseholdCash>();
        let spent: i64 = self
            .nation_nodes(nation)
            .iter()
            .map(|&n| households.spent_year[n as usize])
            .sum();
        self.development().imports[nation as usize] * 1000 / spent.max(1)
    }

    fn reserve(&mut self, at: usize, project: StateProject) {
        if project.kind == kind::FARMLAND {
            plots::hold_farm(self.world, project.node, &project.tiles, true);
        }
        self.world
            .get_mut::<DevelopmentState>()
            .projects
            .insert(at, project);
    }

    fn site(&self, kind: u8, nation: i32) -> StateProject {
        self.site_for(kind, nation, None)
    }

    fn site_for(&self, kind: u8, nation: i32, only: Option<i32>) -> StateProject {
        let mut project = StateProject {
            kind,
            nation,
            node: -1,
            to: -1,
            tiles: Vec::new(),
            paves: false,
            def_index: -1,
            done_turn: -1,
        };
        match kind {
            kind::FARMLAND | kind::MINE => self.site_on_land(&mut project, nation, only),
            kind::HARBOR => {
                let development = self.development();
                project.node = self
                    .nation_nodes(nation)
                    .iter()
                    .copied()
                    .find(|&node| {
                        self.ports.contains(node)
                            && development.harbor_level[node as usize]
                                < self.db.config.state_harbor_max
                            && !self.underway(kind, node, -1)
                            && self.can_supply(node, WorkKind::Harbour)
                    })
                    .unwrap_or(-1);
                project.tiles = self.port_tile(project.node);
            }
            kind::HIGHWAY => self.lead_over(&mut project, self.highway_site(nation)),
            _ => self.lead_over(&mut project, self.road_site(nation)),
        }
        project
    }

    /// The undeveloped node whose households went shortest of necessities, for a type whose
    /// output is dearest there, preferring land with a specialty in it. A type whose seed or right
    /// cannot be bought at the node drops out.
    fn site_on_land(&self, project: &mut StateProject, nation: i32, only: Option<i32>) {
        let free = self.free_land(nation);
        project.node = self.neediest_land(project.kind, nation, free.as_ref(), only);
        if project.node < 0 {
            return;
        }
        let fits = |def: &&FacilityDef| {
            self.land_type(def, project.kind, only) && allowed(def, self.nodes, project.node)
        };
        let types = self.known_types(nation).filter(fits);
        let starts = |def: &FacilityDef| {
            let new = self.new_facility(def, project.node);
            new.of_state(|_, _| true).is_some()
        };
        let land = self.new_land();
        let best = land.dearest(project.node, types, free.as_ref(), starts);
        match best {
            Some((def, tiles)) => (project.def_index, project.tiles) = (def, tiles),
            None => project.node = -1,
        }
    }

    fn new_land(&self) -> NewLand<'_> {
        NewLand {
            world: self.world,
            services: self.services,
        }
    }

    fn new_facility<'s>(&'s self, def: &'s FacilityDef, node: i32) -> NewWorkshop<'s> {
        self.new_land().facility(def, node, Founder::Nation)
    }

    /// The types the nation's state may found.
    fn known_types(&self, nation: i32) -> impl Iterator<Item = &FacilityDef> + '_ {
        let known = move |def: &&FacilityDef| may_found(self.world, self.db, def, -1, nation);
        self.db.facilities.iter().filter(known)
    }

    fn land_type(&self, def: &FacilityDef, kind: u8, only: Option<i32>) -> bool {
        if let Some(index) = only {
            return def.index == index;
        }
        if kind == kind::FARMLAND {
            return is_farm(def);
        }
        is_mine(def) && self.traded_outputs(def).next().is_some()
    }

    fn traded_outputs(&self, def: &FacilityDef) -> impl Iterator<Item = i32> + '_ {
        let markets = self.world.get::<MarketStore>();
        let recipe = &self.db.recipes[def.method(self.db.era()).recipe];
        recipe
            .outputs
            .iter()
            .map(|line| line.good.0)
            .filter(|&good| markets.good_in_trade[good as usize] != 0)
    }

    /// Whether a facility type of the project's kind may stand at the node of the nation.
    fn some_type_fits(
        &self,
        project_kind: u8,
        (nation, node): (i32, i32),
        free: Option<&FreeLand>,
        only: Option<i32>,
    ) -> bool {
        self.known_types(nation).any(|def| {
            self.land_type(def, project_kind, only)
                && allowed(def, self.nodes, node)
                && FreeLand::tiles_for(free, node, def).is_some()
        })
    }

    fn neediest_land(
        &self,
        kind: u8,
        nation: i32,
        free: Option<&FreeLand>,
        only: Option<i32>,
    ) -> i32 {
        let population = self.world.get::<HouseholdState>();
        let mut neediest = -1;
        let mut lowest = i64::MAX;
        for &node in self.nation_nodes(nation) {
            let n = node as usize;
            if self.nodes.level[n] <= WorldLevel::Nation as u8
                || !is_land(self.nodes, node)
                || self.underway(kind, node, -1)
                || (free.is_none() && !self.new_land().has_room(node, self.count[n], false))
            {
                continue;
            }
            if !self.some_type_fits(kind, (nation, node), free, only) {
                continue; // no terrain of the node suits a farm or a mine
            }
            if !self.can_supply(node, land_work(kind)) {
                continue; // nothing to build it of comes there
            }
            let supplied = population.necessity_supplied_permille(n);
            if supplied >= lowest {
                continue;
            }
            lowest = supplied;
            neediest = node;
        }
        neediest
    }

    /// A land route out of a port or the end of a highway, so highways grow inland from the coast.
    fn highway_site(&self, nation: i32) -> i32 {
        for r in 0..self.routes.count() {
            if !self.open_for_work(r, nation) || self.is_highway(r) {
                continue;
            }
            let (from, to) = (self.routes.from[r], self.routes.to[r]);
            let begins = self.ports.contains(from) || self.ends_highway(from);
            if !begins || !self.can_supply(from, WorkKind::Highway) {
                continue;
            }
            let underway = self.underway(kind::HIGHWAY, from, to);
            return if underway { -1 } else { r as i32 };
        }
        -1
    }

    fn is_highway(&self, r: usize) -> bool {
        if self.ground.is_some() {
            // Only to the next city, and as long as a tile of the way is lower.
            return !self.is_town(self.routes.to[r]) || self.way_plan(kind::HIGHWAY, r).is_none();
        }
        self.development().route_grade[r] > 0
    }

    fn ends_highway(&self, node: i32) -> bool {
        if self.ground.is_some() {
            return self.has_highway_tile(node);
        }
        let grade = &self.development().route_grade;
        (0..self.routes.count()).any(|r| self.routes.to[r] == node && grade[r] > 0)
    }

    /// A land route between two of the nation's towns that is not paved.
    fn road_site(&self, nation: i32) -> i32 {
        for r in 0..self.routes.count() {
            if !self.open_for_work(r, nation) || self.is_paved(r) {
                continue;
            }
            let (from, to) = (self.routes.from[r], self.routes.to[r]);
            let plan = self.way_plan(kind::ROAD, r);
            let has_material = plan.is_none_or(|plan| self.can_supply(from, plan.kind));
            if !self.is_town(from) || !self.is_town(to) || !has_material {
                continue;
            }
            if !self.underway(kind::ROAD, from, to) {
                return r as i32;
            }
        }
        -1
    }

    fn is_paved(&self, r: usize) -> bool {
        if self.ground.is_some() {
            return self.way_plan(kind::ROAD, r).is_none();
        }
        self.world.get::<RoadState>().is_paved(r)
    }

    fn is_town(&self, node: i32) -> bool {
        self.nodes.level[node as usize] <= WorldLevel::City as u8
    }

    fn open_for_work(&self, r: usize, nation: i32) -> bool {
        let float = &self.world.get::<PurseState>().node_float;
        !self.routes.is_water(r)
            && float[self.routes.from[r] as usize] == nation
            && float[self.routes.to[r] as usize] == nation
            && !self.is_being_built(r)
    }

    fn is_being_built(&self, r: usize) -> bool {
        if let Some(entry) = self.routes.entry(r) {
            return self.world.get::<TileWorks>().is_road_begun(&entry.tiles);
        }
        // A trail takes no paving in a set whose tiles hold no roads.
        self.routes.is_trail(r) || self.world.get::<RoadState>().build_done_turn[r] >= 0
    }

    /// The project goes over a route; -1 leaves it without a place.
    fn lead_over(&self, project: &mut StateProject, route: i32) {
        let Ok(r) = usize::try_from(route) else {
            return;
        };
        (project.node, project.to) = (self.routes.from[r], self.routes.to[r]);
        let plan = self.way_plan(project.kind, r);
        project.paves = plan.as_ref().is_some_and(RoadPlan::paves);
        project.tiles = plan.map_or_else(Vec::new, |plan| plan.tiles);
    }

    fn underway(&self, kind: u8, node: i32, to: i32) -> bool {
        self.development()
            .projects
            .iter()
            .any(|p| p.kind == kind && p.node == node && p.to == to)
    }

    fn cost_of(&self, project: &StateProject) -> i64 {
        let config = &self.db.config;
        if let Some(plan) = self.plan_of(project) {
            return plan.price;
        }
        if let Some(kind) = project.building() {
            return self.db.buildings.get(kind.key()).price;
        }
        let turns = || {
            let route = self.routes.between(project.node, project.to, Way::Land);
            i64::from(self.routes.travel_turns[route.expect("a planned way")])
        };
        match project.kind {
            kind::FARMLAND => config.state_farmland_cost,
            kind::MINE => config.state_mine_cost,
            kind::HARBOR => config.state_harbor_cost,
            kind::HIGHWAY => config.state_highway_cost_per_turn * turns(),
            _ => config.road_build_cost_per_turn * turns(),
        }
    }

    fn weeks_of(&self, project: &StateProject) -> i32 {
        let building = project.building();
        building.map_or(self.db.config.state_project_weeks, |kind| {
            self.db.buildings.get(kind.key()).weeks
        })
    }

    fn finish(&mut self) {
        let mut i = 0;
        while i < self.development().projects.len() {
            let p = self.development().projects[i].clone();
            if self.built_since(&p).is_none() {
                i += 1;
                continue;
            }
            let opens_facility = matches!(p.kind, kind::FARMLAND | kind::MINE);
            // A6: opening costs a stake and the starting cash; a held nation waits.
            if opens_facility && self.world.get::<BankState>().held(p.nation as usize) {
                i += 1;
                continue;
            }
            let facility = opens_facility.then(|| self.open_facility(&p)).flatten();
            if opens_facility && facility.is_none() {
                i += 1;
                continue;
            }
            self.world.get_mut::<DevelopmentState>().projects.remove(i);
            self.finish_work(&p, facility);
            match p.kind {
                kind::FARMLAND | kind::MINE => {}
                kind::HARBOR => {
                    self.world.get_mut::<DevelopmentState>().harbor_level[p.node as usize] += 1;
                }
                _ if self.ground.is_some() => {} // the work has changed its tiles
                kind::HIGHWAY => self.pave(&p, 1),
                _ => self.pave(&p, 0),
            }
            self.events.publish(StateProjectFinished {
                kind: p.kind,
                node: p.node,
                turn: self.turn,
            });
        }
    }

    /// Leave the site waiting if any part of the quote can no longer be paid.
    fn open_facility(&mut self, p: &StateProject) -> Option<usize> {
        let opening = self.opening(p)?;
        if let Some(plot) = opening.plot {
            plots::take_plot(
                self.world,
                (self.nodes, &self.db.config),
                plot,
                p.node,
                opening.payer,
                opening.kind,
            )?;
        }
        Some(opening.open((self.world, self.events), self.services, self.turn))
    }

    /// How the project's facility opens; `None` while its seed or its right cannot be bought or the
    /// reserve cannot pay them with the start cash and the family's stake (user rules 2026-12-22 and
    /// 2026-12-26; waiting decided by the lead, rework 1). A method later than the type's first is
    /// paid from what lies above the reserve's target.
    fn opening(&self, p: &StateProject) -> Option<Opening> {
        let groups = self.world.get::<GroupTable>();
        let state = state_enterprise_of(groups, self.banks.nation_node(self.nodes, p.nation));
        let def = &self.db.facilities[p.def_index as usize];
        let plot = match plots::farm_plot(self.world, p.node, &p.tiles) {
            Some(at) => Some(self.world.get::<LandState>().at_plot(
                self.world,
                (self.nodes, &self.db.config),
                at,
                Account::BankReserve(p.nation),
            )?),
            None => None,
        };
        let opening = |(method, first)| Opening {
            plot,
            node: p.node,
            def: p.def_index,
            method,
            owner: Some(state),
            payer: Account::BankReserve(p.nation),
            kind: TransferKind::Subsidy,
            first,
        };
        let start = self.new_facility(def, p.node).of_state(|method, first| {
            let coins = opening((method, first)).coins(self.world, self.db);
            if is_late(def, method) {
                let config = &self.db.config;
                state_excess(self.world, self.nodes, self.banks, config, p.nation) >= coins
            } else {
                let reserve = self.world.get::<BankState>().reserve[p.nation as usize];
                (plot.is_none() && first.total() == 0) || reserve >= coins
            }
        });
        start.map(opening)
    }

    fn pave(&mut self, p: &StateProject, grade: i32) {
        let way = |from, to| self.routes.between(from, to, Way::Land);
        let there = [way(p.node, p.to), way(p.to, p.node)];
        for r in there.into_iter().flatten() {
            let roads = self.world.get_mut::<RoadState>();
            roads.condition[r] = MAX_CONDITION;
            roads.owner[r] = p.nation;
            if grade > 0 {
                self.world.get_mut::<DevelopmentState>().route_grade[r] = grade;
            }
        }
    }
}

fn land_work(project_kind: u8) -> WorkKind {
    if project_kind == kind::FARMLAND {
        WorkKind::Farmland
    } else {
        WorkKind::Mine
    }
}

fn best_score(scores: &[i64]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (k, &s) in scores.iter().enumerate() {
        if s > 0 && best.is_none_or(|b| s > scores[b]) {
            best = Some(k);
        }
    }
    best
}

#[cfg(test)]
mod era_tests;

#[cfg(test)]
#[path = "state_projects_seed_tests.rs"]
mod seed_tests;

#[cfg(test)]
mod tile_tests;
