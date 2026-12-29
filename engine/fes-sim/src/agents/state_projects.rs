//! `agents.state_projects` (C# `StateProjectSystem`, DEC-072, DEC-128, DEC-135): once a year each
//! nation plans land development from its reserve above target, by what holds it back; one project
//! at a time starts as the reserve can pay, and farmland and mines open state-enterprise facilities.
mod on_tiles;
use super::banks::BankState;
use super::development::{DevelopmentState, StateProject};
use super::facilities::{FacilityTable, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use super::groups::{GroupTable, KIND_PRIVATE_ENTERPRISE};
use super::land::LandState;
use super::money_ledger::{family_at_node, state_excess};
use super::places::{add_prices, allowed, is_land, project_kind as kind, state_enterprise_of};
use super::production::first_costs::FirstCosts;
use super::production::seed::SeedSite;
use super::purses::PurseState;
use super::research::may_found;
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
    NodeBanks, NodePorts, NodeSpecialties, NodeTable, RoadState, RouteTable, TileGround, TileWorks,
    Way, WorkKind, WorldState,
};
use fes_core::{Fx, IndustryTier, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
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
    specialties: &'a NodeSpecialties,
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
            specialties: s.get::<NodeSpecialties>(),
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
            if bank.spendable(n) < cost {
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
            let done = self.turn + self.db.config.state_project_weeks;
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
        let excess = state_excess(self.world, self.nodes, self.banks, config, nation);
        let king = self.banks.nation_node(self.nodes, nation);
        let king = self.world.get::<Dispositions>().ruler(king);
        let mut budget = project_share(config, king).mul_int(excess.max(0));
        let mut scores = [0i64; 5];
        scores[kind::FARMLAND as usize] = self.necessity_gap_permille(nation);
        scores[kind::MINE as usize] = self.mined_goods_dearness_permille(nation);
        let imports = self.imports_permille(nation);
        let trade = i64::from(config.state_trade_score);
        scores[kind::HARBOR as usize] = imports + trade;
        scores[kind::HIGHWAY as usize] = imports + trade;
        scores[kind::ROAD as usize] = i64::from(config.state_road_score);
        self.count_facilities();
        for _ in 0..config.state_projects_per_year {
            let Some(best) = best_score(&scores) else {
                return;
            };
            let mut project = self.site(best as u8, nation);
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
            self.world
                .get_mut::<DevelopmentState>()
                .projects
                .push(project);
        }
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
            for line in &self.db.recipes[def.method(self.db.era()).recipe].outputs {
                add_prices(markets, nodes, line.good.0, &mut price, &mut anchor);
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

    fn site(&self, kind: u8, nation: i32) -> StateProject {
        let mut project = StateProject {
            kind,
            nation: 0,
            node: -1,
            to: -1,
            tiles: Vec::new(),
            paves: false,
            def_index: -1,
            done_turn: 0,
        };
        match kind {
            kind::FARMLAND | kind::MINE => self.site_on_land(&mut project, nation),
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
    fn site_on_land(&self, project: &mut StateProject, nation: i32) {
        let free = self.free_land(nation);
        project.node = self.neediest_land(project.kind, nation, free.as_ref());
        if project.node < 0 {
            return;
        }
        let db = self.db;
        let mut best_ratio = i64::MIN;
        for def in self.known_types(nation) {
            let fits = if project.kind == kind::FARMLAND {
                is_farm(def)
            } else {
                is_mine(def)
            };
            if !fits || !allowed(def, self.nodes, project.node) {
                continue;
            }
            let Some(tiles) = FreeLand::tiles_for(free.as_ref(), project.node, def) else {
                continue; // no tile of its land suits it
            };
            let site = SeedSite::new_at(
                self.world,
                project.node,
                def.index,
                self.db.starting_method(def.index),
            );
            let first = FirstCosts::quote(
                self.world,
                (db, self.services),
                site,
                def.methods[0],
                Founder::Nation,
            );
            if first.is_none() {
                continue;
            }
            let ratio = self.output_dearness(project.node, def);
            if ratio <= best_ratio {
                continue;
            }
            best_ratio = ratio;
            project.def_index = def.index;
            project.tiles = tiles;
        }
        if project.def_index < 0 {
            project.node = -1;
        }
    }

    /// The types the nation's state may found.
    fn known_types(&self, nation: i32) -> impl Iterator<Item = &FacilityDef> + '_ {
        let known = move |def: &&FacilityDef| may_found(self.world, self.db, def, -1, nation);
        self.db.facilities.iter().filter(known)
    }

    /// Whether a facility type of the project's kind may stand at the node of the nation.
    fn some_type_fits(
        &self,
        project_kind: u8,
        (nation, node): (i32, i32),
        free: Option<&FreeLand>,
    ) -> bool {
        self.known_types(nation).any(|def| {
            let fits = if project_kind == kind::FARMLAND {
                is_farm(def)
            } else {
                is_mine(def)
            };
            fits && allowed(def, self.nodes, node) && FreeLand::tiles_for(free, node, def).is_some()
        })
    }

    fn neediest_land(&self, kind: u8, nation: i32, free: Option<&FreeLand>) -> i32 {
        let config = &self.db.config;
        let development = self.development();
        let population = self.world.get::<HouseholdState>();
        let mut neediest = -1;
        let mut lowest = i64::MAX;
        for &node in self.nation_nodes(nation) {
            let n = node as usize;
            if development.land_level[n] >= config.state_land_max
                || self.nodes.level[n] <= WorldLevel::Nation as u8
                || !is_land(self.nodes, node)
            {
                continue;
            }
            if self.underway(kind, node, -1)
                || self.count[n] + development.land_projects_at(node) >= config.state_max_per_node
            {
                continue; // DEC-135
            }
            if !self.some_type_fits(kind, (nation, node), free) {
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

    fn output_dearness(&self, node: i32, def: &FacilityDef) -> i64 {
        let markets = self.world.get::<MarketStore>();
        let mut ratio = 0i64;
        for line in &self.db.recipes[def.method(self.db.era()).recipe].outputs {
            if self.specialties.is_specialty(node, line.good.base_index()) {
                ratio += 1000;
            }
            if let Some(cell) = markets.try_find_cell(node as usize, line.good.0) {
                let base = i64::from(markets.good_base_price[line.good.0 as usize]).max(1);
                ratio += i64::from(markets.price[cell]) * 1000 / base;
            }
        }
        ratio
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
            let first = match p.kind {
                kind::FARMLAND | kind::MINE => self.opening_costs(&p),
                _ => Some(FirstCosts::default()),
            };
            // One whose seed or right cannot be bought or paid for waits and tries again next week.
            let Some(first) = first else {
                i += 1;
                continue;
            };
            self.world.get_mut::<DevelopmentState>().projects.remove(i);
            self.finish_work(&p);
            match p.kind {
                kind::FARMLAND | kind::MINE => self.open_facility(&p, first),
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

    /// What the project's facility buys as it opens; `None` while its seed or its right cannot be
    /// bought or the reserve cannot pay them with the start cash and the family's stake (user
    /// rules 2026-12-22 and 2026-12-26; waiting decided by the lead, rework 1).
    fn opening_costs(&self, p: &StateProject) -> Option<FirstCosts> {
        let db = self.db;
        let site = SeedSite::new_at(
            self.world,
            p.node,
            p.def_index,
            self.db.starting_method(p.def_index),
        );
        let method = db.facilities[p.def_index as usize].methods[0];
        let first = FirstCosts::quote(
            self.world,
            (db, self.services),
            site,
            method,
            Founder::Nation,
        )?;
        if first.total() == 0 {
            return Some(first);
        }
        let config = &db.config;
        let stake = if family_at_node(self.world, p.node) < 0 {
            config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
        } else {
            0
        };
        let start = config.facility_start_cash[db.facilities[p.def_index as usize].tier as usize];
        let reserve = self.world.get::<BankState>().reserve[p.nation as usize];
        (reserve >= start + first.total() + stake).then_some(first)
    }

    /// The state enterprise opens it, with its starting cash and its `first` costs from the reserve.
    fn open_facility(&mut self, p: &StateProject, first: FirstCosts) {
        let (node, nation) = (p.node as usize, p.nation as usize);
        self.world.get_mut::<DevelopmentState>().land_level[node] += 1;
        let land = self.world.get_mut::<LandState>();
        land.plots[node] += 1; // the state opens new land for it (DEC-128)
        land.used[node] += 1;
        let config = &self.db.config;
        let def = &self.db.facilities[p.def_index as usize];
        // A family must exist to buy it at auction; the state stakes it, as nothing else made its coins.
        let payer = Account::BankReserve(nation as i32);
        if family_at_node(self.world, p.node) < 0 {
            let family = self.world.get_mut::<GroupTable>().add(
                KIND_PRIVATE_ENTERPRISE,
                p.node,
                -1,
                0,
                false,
            );
            let stake = transfer(
                self.world,
                payer,
                Account::Group(family),
                config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize],
                TransferKind::Subsidy,
            );
            self.world.group_statements.record_founding(
                family as usize,
                stake,
                TransferKind::Subsidy,
            );
        }
        let groups = self.world.get::<GroupTable>();
        let state = state_enterprise_of(groups, self.banks.nation_node(self.nodes, p.nation));
        let facilities = self.world.get_mut::<FacilityTable>();
        let id = facilities.add(NewFacility {
            node: p.node,
            def_index: p.def_index,
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: self.db.starting_method(p.def_index),
            method_turn: -1,
        });
        facilities.group[id] = state;
        transfer(
            self.world,
            payer,
            Account::Facility(id as i32),
            config.facility_start_cash[def.tier as usize] + first.total(),
            TransferKind::Subsidy,
        );
        // `opening_costs` quoted them this turn and nothing has traded since.
        let right = first.buy(self.world, (self.db, self.services), id, self.turn + 1);
        if let Some(right) = right {
            self.events.publish(right);
        }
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

fn best_score(scores: &[i64; 5]) -> Option<usize> {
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
