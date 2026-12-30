//! Research houses, their projects and the bars they fill (era change R3 to R6, C4).
use crate::common;

use common::eras::{build_in, build_with, db, know_one};
use common::research::{Lab, ERAS, PLENTY};
use common::{assert_conserved, assert_saved_and_loaded, coin_gap};
use fes_core::WorldLevel;
use fes_sim::agents::land::LandState;
use fes_sim::agents::research::{group_ended, Aim, EraEntered, Giver, NodeFinished, Research};
use fes_sim::agents::{FacilityTable, GroupTable, PurseState};
use fes_sim::stats::news::ArticleKind;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{PlayerCommand, SimError, Simulation};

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
        // The state gives for the node too.
        let given = |lab: &mut Lab| {
            let bar = lab.research().tree.bar(0, tools);
            bar.givers[&Giver::Group(owner)]
        };
        lab.weeks(stopped_after.unwrap_or(term - 1));
        assert!(lab.runs(house).is_some());
        if stopped_after.is_some() {
            lab.start(house, tools, 1);
        } else {
            assert_eq!(given(&mut lab), i64::from(term - 1) * 100);
            lab.week();
            assert_eq!(lab.runs(house), None);
        }
        given(&mut lab)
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
    let land = lab.sim.world().get::<LandState>();
    assert_eq!(land.used, used);
    assert!(land
        .closed
        .iter()
        .any(|p| p.owner == Account::Group(owner) && p.facility == -1));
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
        (start(Aim::Quality(-1), 1), "negative trade"),
        (start(Aim::Quality(i32::MAX), 1), "unknown trade"),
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
    for command in [
        FOUND,
        RAISE,
        start(Aim::Node(0), 1),
        start(Aim::Quality(0), 1),
        STOP,
    ] {
        assert!(lab.refuses(&command), "{command:?}");
    }
    lab.week();
    let sections = lab.sim.world().sections();
    let section = sections.iter().find(|s| s.key == "agents.research");
    // No node, no bar, no house, no right, no royalty and no use from abroad.
    assert_eq!(section.expect("the section").bytes, [0; 40]);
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

#[test]
fn a_house_outside_every_nation_is_refused() {
    let (mut lab, owner) = Lab::first();
    let key = lab.put_up(owner, 0, 1);
    let (home, continent, beyond) = {
        let nodes = lab.sim.context().services.get::<NodeTable>();
        let continent = nodes.level_start(WorldLevel::Continent);
        let home = lab.house(key).expect("a house").node;
        (home, continent, nodes.count() as i32)
    };
    let mut refused = |node: i32| {
        lab.research().houses.rows.get_mut(&key).unwrap().node = node;
        let services = &lab.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        match Simulation::load(db, map, &lab.sim.save()) {
            Ok(_) => None,
            Err(SimError::Invalid(why)) => Some(why),
            Err(other) => panic!("{other:?}"),
        }
    };
    let why = Some("invalid saved research".to_string());
    assert_eq!(refused(home), None);
    assert_eq!(refused(continent), why, "a continent");
    assert_eq!(refused(beyond), why, "no such node");
}
