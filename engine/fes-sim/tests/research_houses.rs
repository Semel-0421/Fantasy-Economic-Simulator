//! Research houses, their projects and the bars they fill (era change R3 to R6, C4).
use crate::common;

use common::banks::found_player_company;
use common::eras::{build_in, build_with, db, fund, know_one};
use common::{assert_conserved, assert_saved_and_loaded, coin_gap};
use fes_core::{GuidanceAxis, WorldLevel};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::land::LandState;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::research::{
    group_ended, Aim, EraEntered, Giver, House, NodeFinished, Project, Research, ResearchSystem,
};
use fes_sim::agents::{FacilityTable, GroupTable, PurseState};
use fes_sim::commands::facility::{player_company, FoundCompany};
use fes_sim::commands::{Command, CommandResult};
use fes_sim::pipeline::System;
use fes_sim::stats::news::ArticleKind;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{PlayerCommand, SimClock, Simulation};

const ERAS: (u8, u8) = (1, 3);
const PLENTY: i64 = 1_000_000_000;

/// A house: its owner and its number.
type Key = (i32, u8);

/// A world with research houses in which nothing happens but the week of the research.
struct Lab {
    sim: Simulation,
}

impl Lab {
    fn new() -> Self {
        Self {
            sim: build_in(ERAS, 42),
        }
    }

    /// Owners with a home in `nation`, the player aside.
    fn owners(&self, nation: i32) -> Vec<i32> {
        let groups = self.sim.world().get::<GroupTable>();
        let may_own = |&g: &i32| {
            let kind = groups.kind[g as usize];
            matches!(kind, KIND_COMPANY | KIND_PRIVATE_ENTERPRISE) && self.nation_of(g) == nation
        };
        (0..groups.count() as i32).filter(may_own).collect()
    }

    fn tech(&self, trade: &str, era: u8) -> u8 {
        let db = db(&self.sim);
        let is_it = |tech: &fes_data::research::Tech| {
            tech.era == era && Some(tech.trade) == db.category(trade)
        };
        db.techs().iter().position(is_it).expect("a node") as u8
    }

    fn research(&mut self) -> &mut Research {
        self.sim.context_mut().world.get_mut()
    }

    fn house(&self, key: Key) -> Option<&House> {
        self.sim.world().get::<Research>().houses.rows.get(&key)
    }

    fn runs(&self, key: Key) -> Option<&Project> {
        self.house(key).expect("a house").project.as_ref()
    }

    fn points(&self, nation: i32, tech: u8) -> i64 {
        self.sim
            .world()
            .get::<Research>()
            .tree
            .bar(nation, tech)
            .points
    }

    /// Puts up a house at the home of `owner`, who has no coin.
    fn put_up(&mut self, owner: i32, slot: u8, level: i32) -> Key {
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
    fn take_coins(&mut self, owner: i32) {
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

    fn start(&mut self, key: Key, tech: u8, years: u8) {
        let project = Project::new(Aim::Node(tech), years);
        let house = self.research().houses.rows.get_mut(&key);
        house.expect("a house").project = Some(project);
    }

    fn fund(&mut self, owner: i32, coins: i64) {
        fund(&mut self.sim, owner as usize, coins);
    }

    /// The research of one more week.
    fn week(&mut self) {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn += 1;
        ResearchSystem.execute(ctx).expect("a week");
    }

    fn weeks(&mut self, count: i32) {
        (0..count).for_each(|_| self.week());
    }

    fn cash(&self, account: Account) -> i64 {
        account.spendable(self.sim.world()).expect("an account")
    }

    /// The home of `owner` and the first nation, whose tree the tests fill.
    fn first() -> (Self, i32) {
        let lab = Self::new();
        let owner = lab.owners(0)[0];
        (lab, owner)
    }
}

#[test]
fn a_week_of_a_house_costs_20_000_and_gives_100_points() {
    let (mut lab, owner) = Lab::first();
    let tools = lab.tech("tools", 2);
    let node = lab.sim.world().get::<GroupTable>().node[owner as usize];
    let accounts = [Account::Group(owner), Account::Households(node)];
    // Level, whether it works, and what a week then costs and gives. The upkeep is 5,000 a level.
    for (level, works, coins, points) in [
        (1, false, 5_000, 0),
        (1, true, 25_000, 100),
        (2, true, 50_000, 200),
    ] {
        let house = lab.put_up(owner, 0, level);
        if works {
            lab.start(house, tools, 1);
        }
        lab.fund(owner, PLENTY);
        let before = accounts.map(|account| lab.cash(account));
        let had = lab.points(0, tools);
        lab.week();
        let after = accounts.map(|account| lab.cash(account));
        assert_eq!([before[0] - after[0], after[1] - before[1]], [coins; 2]);
        assert_eq!(lab.points(0, tools) - had, points);
    }
    let bar = lab.research().tree.bar(0, tools);
    assert_eq!(bar.givers, [(Giver::Group(owner), 300)].into());
    assert_conserved(&lab.sim, "after three weeks");
}

#[test]
fn the_longer_term_gives_more_and_only_at_its_end() {
    let points = |years: u8, stopped_after: Option<i32>| {
        let (mut lab, owner) = Lab::first();
        let (tools, house) = (lab.tech("tools", 2), lab.put_up(owner, 0, 1));
        lab.fund(owner, PLENTY);
        lab.start(house, tools, years);
        let term = i32::from(years) * 52;
        lab.weeks(stopped_after.unwrap_or(term - 1));
        assert!(lab.runs(house).is_some());
        if stopped_after.is_some() {
            lab.start(house, tools, 1);
        } else {
            assert_eq!(lab.points(0, tools), i64::from(term - 1) * 100);
            lab.week();
            assert_eq!(lab.runs(house), None);
        }
        lab.points(0, tools)
    };
    assert_eq!(points(1, None), 5_200);
    assert_eq!(points(8, None), 54_080);
    assert_eq!(points(8, Some(200)), 20_000);
}

#[test]
fn thirteen_weeks_without_pay_end_it() {
    let (mut lab, owner) = Lab::first();
    let (tools, house) = (lab.tech("tools", 2), lab.put_up(owner, 0, 1));
    lab.start(house, tools, 1);
    lab.weeks(12);
    assert_eq!(
        lab.runs(house).map(|p| (p.paid_weeks, p.unpaid)),
        Some((0, 12))
    );
    // The upkeep comes first: what is left of 24,999 is one coin short of the week's pay.
    lab.fund(owner, 25_000);
    lab.week();
    assert_eq!(
        lab.runs(house).map(|p| (p.paid_weeks, p.unpaid)),
        Some((1, 0))
    );
    lab.fund(owner, 24_999);
    lab.week();
    assert_eq!(lab.cash(Account::Group(owner)), 19_999);
    lab.take_coins(owner);
    lab.weeks(11);
    assert_eq!(
        lab.runs(house).map(|p| (p.paid_weeks, p.unpaid)),
        Some((1, 12))
    );
    lab.week();
    assert_eq!(lab.runs(house), None);
    assert_eq!(lab.house(house).expect("a house").idle_since, 26);
    assert_eq!(lab.points(0, tools), 100);
}

#[test]
fn a_full_bar_ends_every_project_on_it() {
    let mut lab = Lab::new();
    let tools = lab.tech("tools", 2);
    let (here, abroad) = (lab.owners(0), lab.owners(1)[0]);
    let houses = [(here[0], 0), (here[0], 1), (here[1], 0), (abroad, 0)];
    for (owner, slot) in houses {
        lab.put_up(owner, slot, 1);
        lab.start((owner, slot), tools, 4);
    }
    for owner in [here[0], here[1], abroad] {
        lab.fund(owner, PLENTY);
    }
    let need = db(&lab.sim).techs()[usize::from(tools)].points;
    lab.research().tree.gift(0, tools, need - 201);
    lab.week();
    // All three were paid in the week in which it filled, and all three count.
    let tree = &lab.research().tree;
    assert_eq!(tree.bar(0, tools).points, need + 99);
    assert_eq!([0, 1].map(|n| tree.finished(n, tools)), [true, false]);
    assert_eq!(
        houses.map(|house| lab.runs(house).is_some()),
        [false, false, false, true]
    );
    let had = lab.cash(Account::Group(here[1]));
    lab.week();
    assert_eq!(
        had - lab.cash(Account::Group(here[1])),
        5_000,
        "the upkeep alone"
    );
    assert_eq!(lab.points(0, tools), need + 99);
    // The nation abroad is now behind the only other one: its points count double.
    assert_eq!(lab.points(1, tools), 300);
}

#[test]
fn a_node_waits_for_those_before_it() {
    let mut lab = Lab::new();
    let (tools, food) = (lab.tech("tools", 2), lab.tech("food", 2));
    let house = lab.players_company();
    lab.put_up(house, 0, 1);
    let nation = lab.nation_of(house);
    let start = start(Aim::Node(food), 2);
    // What another nation knows is no help.
    lab.finish(1 - nation, tools);
    assert!(lab.refuses(&start), "tools come first");
    lab.finish(nation, tools);
    assert!(!lab.refuses(&start));
    lab.finish(nation, food);
    assert!(lab.refuses(&start), "it is finished");
}

#[test]
fn a_bar_full_before_its_turn_is_finished_when_it_opens() {
    let mut lab = Lab::new();
    let (tools, food) = (lab.tech("tools", 2), lab.tech("food", 2));
    lab.fill(0, food);
    lab.week();
    assert!(!lab.research().tree.finished(0, food));
    lab.fill(0, tools);
    lab.week();
    let tree = &lab.research().tree;
    assert_eq!([tools, food].map(|t| tree.bar(0, t).finished), [2, 2]);
}

#[test]
fn seven_of_thirteen_enter_the_era() {
    let mut lab = Lab::new();
    let db = db(&lab.sim);
    let (nation, other, power) = (1, 0, lab.tech("power", 3));
    let trades = ["tools", "food", "crops", "drink", "wood", "metal"];
    for trade in trades {
        know_one(&mut lab.sim, nation, trade, 2);
    }
    let open = |lab: &Lab| {
        let tree = &lab.sim.world().get::<Research>().tree;
        [nation, other].map(|n| (tree.entered(&db, n, 2), tree.open(&db, n, power)))
    };
    lab.week();
    assert_eq!(open(&lab), [(false, false); 2]);
    let fish = lab.tech("fish", 2);
    lab.fill(nation, fish);
    let mut told = [0; 2];
    let mut printed = 0;
    for _ in 0..9 {
        lab.sim.step().expect("a week");
        let ctx = lab.sim.context();
        for event in ctx.events.turn_log() {
            let event = (**event).as_any();
            told[0] += i32::from(event.downcast_ref() == Some(&EraEntered { nation, era: 2 }));
            let node = NodeFinished { nation, tech: fish };
            told[1] += i32::from(event.downcast_ref() == Some(&node));
        }
        // An issue stands until the next one: only the week it came out counts.
        let turn = ctx.turn() - 1;
        let fresh = ctx
            .world
            .newspapers
            .issues
            .values()
            .filter(|i| i.turn == turn);
        let articles = fresh.flat_map(|issue| &issue.articles);
        printed += articles
            .filter(|a| a.kind == ArticleKind::EraEntered && a.nation == Some(nation))
            .count();
    }
    assert_eq!((told, printed), ([1, 1], 1));
    assert_eq!(open(&lab), [(true, true), (false, false)]);
}

#[test]
fn an_idle_house_closes_after_two_years_and_the_players_stays() {
    let mut lab = Lab::new();
    let company = lab.players_company();
    let [owner, busy] = [0, 1].map(|i| lab.owners(0)[i]);
    let houses = [company, owner, busy].map(|group| lab.put_up(group, 0, 1));
    lab.fund(busy, PLENTY);
    let tools = lab.tech("tools", 2);
    lab.start(houses[2], tools, 4);
    let used = lab.sim.world().get::<LandState>().used.clone();
    lab.weeks(103);
    assert!(houses.iter().all(|&house| lab.house(house).is_some()));
    lab.week();
    let stands = houses.map(|house| lab.house(house).is_some());
    assert_eq!(stands, [true, false, true]);
    assert_eq!(lab.sim.world().get::<LandState>().used, used);
}

#[test]
fn a_giver_that_ends_leaves_its_points() {
    let mut lab = Lab::new();
    let tools = lab.tech("tools", 2);
    let [gone, stays] = [0, 1].map(|i| lab.owners(0)[i]);
    for key in [(gone, 0), (gone, 1), (stays, 0)] {
        lab.put_up(key.0, key.1, 1);
        lab.start(key, tools, 1);
    }
    lab.fund(gone, PLENTY);
    lab.fund(stays, PLENTY);
    lab.week();
    group_ended(&mut lab.sim.context_mut().world, gone);
    let bar = lab.research().tree.bar(0, tools);
    assert_eq!(bar.points, 300);
    assert_eq!(bar.givers, [(Giver::Group(stays), 100)].into());
    let owners = lab.research().houses.rows.keys().map(|key| key.0);
    assert_eq!(owners.collect::<Vec<_>>(), [stays]);
}

#[test]
fn nations_without_people_or_workshops_are_no_trouble() {
    let mut lab = Lab::new();
    let tools = lab.tech("tools", 2);
    let world = &mut lab.sim.context_mut().world;
    let nation_of = world.get::<PurseState>().node_float.clone();
    let facilities = world.get_mut::<FacilityTable>();
    for f in 0..facilities.count() {
        if nation_of[facilities.node[f] as usize] == 0 {
            facilities.level[f] = 0;
        }
    }
    let people = world.get_mut::<fes_sim::economy::HouseholdState>();
    for (_, count) in nation_of
        .iter()
        .zip(&mut people.population)
        .filter(|(&n, _)| n == 0)
    {
        *count = 0;
    }
    let company = lab.players_company_in(0);
    let abroad = lab.owners(1)[0];
    lab.fund(company, PLENTY);
    lab.run(&FOUND);
    lab.put_up(abroad, 0, 1);
    for owner in [company, abroad] {
        lab.fund(owner, PLENTY);
        lab.start((owner, 0), tools, 1);
    }
    lab.weeks(3);
    assert_eq!([0, 1].map(|nation| lab.points(nation, tools)), [300; 2]);
    assert_conserved(&lab.sim, "an empty nation");
}

const FOUND: PlayerCommand = PlayerCommand::FoundResearchHouse;
const RAISE: PlayerCommand = PlayerCommand::RaiseResearchHouse { slot: 0 };
const STOP: PlayerCommand = PlayerCommand::StopResearch { slot: 0 };

fn start(aim: Aim, years: u8) -> PlayerCommand {
    PlayerCommand::StartResearch {
        slot: 0,
        aim,
        years,
    }
}

#[test]
fn the_player_pays_what_every_owner_pays() {
    let mut lab = Lab::new();
    assert!(lab.refuses(&FOUND), "no company");
    let company = lab.players_company();
    assert!(lab.refuses(&RAISE), "no house");
    // Every price is what the company is short of one coin before it can.
    for (command, price) in [
        (FOUND, lab.price_of_land(company) + 500_000),
        (RAISE, 500_000),
        (RAISE, 1_000_000),
    ] {
        lab.fund(company, price - 1);
        assert!(lab.refuses(&command), "one coin short");
        lab.fund(company, 1);
        lab.run(&command);
        assert_eq!(lab.cash(Account::Group(company)), 0, "{command:?}");
    }
    assert_eq!(lab.house((company, 0)).map(|house| house.level), Some(3));
    lab.fund(company, PLENTY);
    lab.run(&FOUND);
    assert!(lab.refuses(&FOUND), "a third house");
    lab.run(&RAISE);
    lab.run(&RAISE);
    assert!(lab.refuses(&RAISE), "past the last level");
    assert_conserved(&lab.sim, "after the commands");
}

#[test]
fn a_full_place_has_no_house_to_sell() {
    let mut lab = Lab::new();
    let company = lab.players_company();
    lab.fund(company, PLENTY);
    let world = &mut lab.sim.context_mut().world;
    let node = world.get::<GroupTable>().node[company as usize] as usize;
    let land = world.get_mut::<LandState>();
    land.used[node] = land.plots[node] - land.player_plots[node] - 1;
    lab.run(&FOUND);
    assert!(lab.refuses(&FOUND), "its last plot is taken");
}

#[test]
fn the_player_starts_what_the_nation_can_work_on() {
    let mut lab = Lab::new();
    let company = lab.players_company();
    let (tools, food) = (lab.tech("tools", 2), lab.tech("food", 2));
    let node = |tech| Aim::Node(tech);
    lab.finish(1 - lab.nation_of(company), tools);
    assert!(lab.refuses(&start(node(tools), 1)), "no house");
    assert!(lab.refuses(&STOP), "no house");
    lab.put_up(company, 0, 1);
    for (command, why) in [
        (start(node(tools), 0), "no term"),
        (start(node(tools), 3), "no such term"),
        (start(node(food), 1), "open abroad alone"),
        (start(node(u8::MAX), 1), "no such node"),
        (start(Aim::Quality(0), 1), "not before Task 18"),
        (STOP, "nothing runs"),
    ] {
        assert!(lab.refuses(&command), "{why}");
    }
    lab.run(&start(node(tools), 8));
    assert!(lab.refuses(&start(node(tools), 8)), "at work");
    lab.fund(company, PLENTY);
    lab.weeks(2);
    lab.run(&STOP);
    assert_eq!(
        lab.house((company, 0)).map(|house| house.idle_since),
        Some(2)
    );
    assert_eq!(lab.runs((company, 0)), None);
    lab.run(&start(node(tools), 1));
}

#[test]
fn at_era_one_alone_there_is_no_research() {
    let mut lab = Lab {
        sim: build_in((1, 1), 42),
    };
    let company = lab.players_company();
    lab.fund(company, PLENTY);
    for command in [FOUND, RAISE, start(Aim::Node(0), 1), STOP] {
        assert!(lab.refuses(&command), "{command:?}");
    }
    lab.week();
    let sections = lab.sim.world().sections();
    let section = sections.iter().find(|s| s.key == "agents.research");
    // No node, no bar and no house.
    assert_eq!(section.expect("the section").bytes, [0; 12]);
}

#[test]
fn a_project_comes_back_from_a_save() {
    let run = |workers| {
        let mut lab = Lab {
            sim: build_with(ERAS, 42, &["research.break_off_weeks,30"]),
        };
        lab.sim.set_workers(workers);
        let tools = lab.tech("tools", 2);
        let [poor, rich] = [0, 1].map(|i| lab.owners(0)[i]);
        for (owner, coins) in [(poor, 0), (rich, PLENTY)] {
            let house = lab.put_up(owner, 0, 2);
            lab.start(house, tools, 1);
            lab.fund(owner, coins);
        }
        let gap = coin_gap(&lab.sim);
        for week in 1..=60 {
            if week <= 5 {
                lab.take_coins(poor);
            }
            lab.sim.step().expect("a week");
            assert_eq!(coin_gap(&lab.sim), gap, "week {week}");
            if week == 5 {
                let unpaid = [poor, rich].map(|g| lab.runs((g, 0)).map(|p| p.unpaid));
                assert_eq!(unpaid, [Some(5), Some(0)]);
                assert_saved_and_loaded(&lab.sim);
            }
        }
        assert_eq!(lab.runs((rich, 0)), None, "its year is over");
        assert!(lab.points(0, tools) >= 10_400);
        lab.sim.save()
    };
    assert!(run(1) == run(8));
}

/// What the tests do to a nation and to the player.
impl Lab {
    fn finish(&mut self, nation: i32, tech: u8) {
        fes_sim::testing::eras::finish(&mut self.sim.context_mut().world, nation, tech);
    }

    /// Gives what a node takes, in nobody's name.
    fn fill(&mut self, nation: i32, tech: u8) {
        let points = db(&self.sim).techs()[usize::from(tech)].points;
        self.research().tree.gift(nation, tech, points);
    }

    fn nation_of(&self, group: i32) -> i32 {
        let world = self.sim.world();
        let node = world.get::<GroupTable>().node[group as usize];
        world.get::<PurseState>().node_float[node as usize]
    }

    fn players_company(&mut self) -> i32 {
        found_player_company(&mut self.sim);
        player_company(self.sim.world().get())
    }

    /// The player's company at the capital of `nation`.
    fn players_company_in(&mut self, nation: i32) -> i32 {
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

    fn price_of_land(&self, group: i32) -> i64 {
        let world = self.sim.world();
        let node = world.get::<GroupTable>().node[group as usize];
        let (services, db) = (&self.sim.context().services, db(&self.sim));
        let nodes = services.get::<NodeTable>();
        fes_sim::agents::asset_prices::land_price(world, nodes, &db.config, node as usize)
    }

    fn validate(&self, command: &PlayerCommand) -> CommandResult {
        let object = command.clone().into_command();
        let back = PlayerCommand::from_command(object.as_ref());
        assert_eq!(back.as_ref(), Some(command));
        object.validate(self.sim.context())
    }

    fn refuses(&self, command: &PlayerCommand) -> bool {
        self.validate(command) != CommandResult::Ok
    }

    fn run(&mut self, command: &PlayerCommand) {
        assert_eq!(self.validate(command), CommandResult::Ok, "{command:?}");
        command.clone().into_command().apply(self.sim.context_mut());
    }
}
