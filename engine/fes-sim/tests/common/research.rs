//! A world of research houses, and what the tests do to its nations and owners (era change R3 to
//! R14).
use super::banks::found_player_company;
use super::eras::{build_in, db, fund, know_one};
use fes_core::{GuidanceAxis, WorldLevel};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::research::{Aim, Giver, House, Project, Research, ResearchSystem, Right};
use fes_sim::agents::{GroupTable, PurseState};
use fes_sim::commands::facility::{player_company, FoundCompany};
use fes_sim::commands::{Command, CommandResult};
use fes_sim::pipeline::System;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{PlayerCommand, SimClock, Simulation};

pub const ERAS: (u8, u8) = (1, 3);
pub const PLENTY: i64 = 1_000_000_000;
/// A right runs so many weeks.
pub const TERM: i32 = 260;

/// The node of a trade in an era.
pub fn tech(sim: &Simulation, trade: &str, era: u8) -> u8 {
    let db = db(sim);
    let is_it =
        |tech: &fes_data::research::Tech| tech.era == era && Some(tech.trade) == db.category(trade);
    db.techs().iter().position(is_it).expect("a node") as u8
}

fn nation_of(sim: &Simulation, group: i32) -> i32 {
    let node = sim.world().get::<GroupTable>().node[group as usize];
    sim.world().get::<PurseState>().node_float[node as usize]
}

/// Owners with a home in `nation`, the player aside.
pub fn owners(sim: &Simulation, nation: i32) -> Vec<i32> {
    let groups = sim.world().get::<GroupTable>();
    let may_own = |&g: &i32| {
        let kind = groups.kind[g as usize];
        matches!(kind, KIND_COMPANY | KIND_PRIVATE_ENTERPRISE) && nation_of(sim, g) == nation
    };
    (0..groups.count() as i32).filter(may_own).collect()
}

/// The research of one more week.
pub fn research_week(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn += 1;
    ResearchSystem.execute(ctx).expect("a week");
}

/// Finishes a node in `nation` under a right of five years from now; `free` pay nothing, nor does
/// the holder.
pub fn grant(sim: &mut Simulation, node: (i32, u8), (holder, kept): (Giver, bool), free: &[i32]) {
    let turn = sim.turn();
    let mut free: Vec<Giver> = free.iter().map(|&group| Giver::Group(group)).collect();
    free.push(holder);
    let right = Right {
        holder,
        kept,
        until: turn + TERM,
        free,
    };
    let research = sim.context_mut().world.get_mut::<Research>();
    if !research.tree.finished(node.0, node.1) {
        fes_sim::testing::eras::finish(&mut sim.context_mut().world, node.0, node.1);
    }
    let research = sim.context_mut().world.get_mut::<Research>();
    research.rights.rows.insert(node, right);
}

/// A house: its owner and its number.
pub type Key = (i32, u8);

/// A world with research houses in which nothing happens but the week of the research.
pub struct Lab {
    pub sim: Simulation,
}

impl Lab {
    pub fn new() -> Self {
        Self {
            sim: build_in(ERAS, 42),
        }
    }

    /// A world in which every nation can work on food, which takes 25,000 points; that node.
    pub fn at_food() -> (Self, u8) {
        let mut lab = Self::new();
        (0..2).for_each(|nation| know_one(&mut lab.sim, nation, "tools", 2));
        let food = lab.tech("food", 2);
        (lab, food)
    }

    pub fn owners(&self, nation: i32) -> Vec<i32> {
        owners(&self.sim, nation)
    }

    pub fn tech(&self, trade: &str, era: u8) -> u8 {
        tech(&self.sim, trade, era)
    }

    pub fn research(&mut self) -> &mut Research {
        self.sim.context_mut().world.get_mut()
    }

    pub fn house(&self, key: Key) -> Option<&House> {
        self.sim.world().get::<Research>().houses.rows.get(&key)
    }

    pub fn runs(&self, key: Key) -> Option<&Project> {
        self.house(key).expect("a house").project.as_ref()
    }

    pub fn points(&self, nation: i32, tech: u8) -> i64 {
        self.sim
            .world()
            .get::<Research>()
            .tree
            .bar(nation, tech)
            .points
    }

    /// Puts up a house at the home of `owner`, who has no coin.
    pub fn put_up(&mut self, owner: i32, slot: u8, level: i32) -> Key {
        let node = self.sim.world().get::<GroupTable>().node[owner as usize];
        let house = House {
            node,
            level,
            project: None,
            idle_since: 0,
        };
        self.research().houses.rows.insert((owner, slot), house);
        self.take_coins(owner);
        (owner, slot)
    }

    /// The coins of `owner` go to the households of its home.
    pub fn take_coins(&mut self, owner: i32) {
        let world = &mut self.sim.context_mut().world;
        let node = world.get::<GroupTable>().node[owner as usize];
        let coins = world.get::<GroupTable>().cash[owner as usize];
        fes_sim::stats::transfer(
            world,
            Account::Group(owner),
            Account::Households(node),
            coins,
            fes_sim::stats::TransferKind::Transfer,
        );
    }

    pub fn start(&mut self, key: Key, tech: u8, years: u8) {
        let project = Project::new(Aim::Node(tech), years);
        let house = self.research().houses.rows.get_mut(&key);
        house.expect("a house").project = Some(project);
    }

    pub fn fund(&mut self, owner: i32, coins: i64) {
        fund(&mut self.sim, owner as usize, coins);
    }

    pub fn week(&mut self) {
        research_week(&mut self.sim);
    }

    pub fn set_turn(&mut self, turn: i32) {
        self.sim.context_mut().clock_mut().turn = turn;
    }

    pub fn weeks(&mut self, count: i32) {
        (0..count).for_each(|_| self.week());
    }

    pub fn cash(&self, account: Account) -> i64 {
        account.spendable(self.sim.world()).expect("an account")
    }

    /// The home of `owner` and the first nation, whose tree the tests fill.
    pub fn first() -> (Self, i32) {
        let lab = Self::new();
        let owner = lab.owners(0)[0];
        (lab, owner)
    }
}

/// What the tests do to a nation and to the player.
impl Lab {
    pub fn finish(&mut self, nation: i32, tech: u8) {
        fes_sim::testing::eras::finish(&mut self.sim.context_mut().world, nation, tech);
    }

    /// The nation finishes all but the nodes of `trades` in `era`.
    pub fn leave_open(&mut self, nation: i32, trades: &[&str], era: u8) {
        let open: Vec<u8> = trades.iter().map(|trade| self.tech(trade, era)).collect();
        let techs = 0..db(&self.sim).techs().len() as u8;
        for tech in techs.filter(|tech| !open.contains(tech)) {
            self.finish(nation, tech);
        }
    }

    /// Gives what a node takes, in nobody's name.
    pub fn fill(&mut self, nation: i32, tech: u8) {
        let points = db(&self.sim).techs()[usize::from(tech)].points;
        self.research().tree.gift(nation, tech, points);
    }

    pub fn nation_of(&self, group: i32) -> i32 {
        nation_of(&self.sim, group)
    }

    pub fn players_company(&mut self) -> i32 {
        found_player_company(&mut self.sim);
        player_company(self.sim.world().get())
    }

    /// The player's company at the capital of `nation`.
    pub fn players_company_in(&mut self, nation: i32) -> i32 {
        let ctx = self.sim.context_mut();
        let capitals = ctx.services.get::<NodeTable>();
        let headquarters = capitals.level_start(WorldLevel::Nation) + nation;
        ctx.world.get_mut::<PlayerState>().node = headquarters;
        let found = FoundCompany {
            headquarters,
            focus: GuidanceAxis::Trade as u8,
            cost: 0,
        };
        found.apply(self.sim.context_mut());
        player_company(self.sim.world().get())
    }

    pub fn price_of_land(&self, group: i32) -> i64 {
        let world = self.sim.world();
        let node = world.get::<GroupTable>().node[group as usize];
        let (services, db) = (&self.sim.context().services, db(&self.sim));
        let nodes = services.get::<NodeTable>();
        fes_sim::agents::asset_prices::land_price(world, nodes, &db.config, node as usize)
    }

    pub fn validate(&self, command: &PlayerCommand) -> CommandResult {
        let object = command.clone().into_command();
        let back = PlayerCommand::from_command(object.as_ref());
        assert_eq!(back.as_ref(), Some(command));
        object.validate(self.sim.context())
    }

    pub fn refuses(&self, command: &PlayerCommand) -> bool {
        self.validate(command) != CommandResult::Ok
    }

    pub fn run(&mut self, command: &PlayerCommand) {
        assert_eq!(self.validate(command), CommandResult::Ok, "{command:?}");
        command.clone().into_command().apply(self.sim.context_mut());
    }
}
