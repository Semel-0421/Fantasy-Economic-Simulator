//! What a state gives for research, and for which node (era change R7).
use crate::common;

use common::credibility::add_supply;
use common::eras::{build_in, db};
use common::fiscal::raw_excess_of;
use common::research::{Lab, ERAS, PLENTY};
use common::{assert_conserved, assert_saved_and_loaded};
use fes_sim::agents::research::{Giver, ResearchSystem};
use fes_sim::agents::state_spending::StateSpendingSystem;
use fes_sim::agents::{BankState, FacilityTable, GroupTable};
use fes_sim::economy::HouseholdState;
use fes_sim::pipeline::System;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable};

/// More than the work of three houses takes.
const RICH: i64 = 52_000_000;

impl Lab {
    /// Both nations can work on food, and the states on nothing yet but what the test names.
    fn for_food(excess: i64) -> (Self, u8) {
        let (mut lab, food) = Self::at_food();
        lab.set_excess(0, excess);
        lab.aim(0, food);
        (lab, food)
    }

    fn aim(&mut self, nation: usize, tech: u8) {
        self.research().state.aim[nation] = Some(tech);
    }

    fn aims(&self) -> Vec<Option<u8>> {
        let research = self
            .sim
            .world()
            .get::<fes_sim::agents::research::Research>();
        research.state.aim.clone()
    }

    fn capital(&self, nation: i32) -> i32 {
        let services = &self.sim.context().services;
        let nodes = services.get::<NodeTable>();
        services.get::<NodeBanks>().nation_node(nodes, nation)
    }

    /// The nation's wallet holds `excess` above its target.
    fn set_excess(&mut self, nation: usize, excess: i64) {
        let coins = excess - raw_excess_of(&self.sim, nation);
        let capital = self.capital(nation as i32) as usize;
        let services = &self.sim.context().services;
        let continent = services.get::<NodeTable>().continent[capital] as usize;
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<BankState>().reserve[nation] += coins;
        add_supply(world, continent, coins);
        assert_eq!(raw_excess_of(&self.sim, nation), excess);
    }

    /// The first week of the next year.
    fn new_year(&mut self) {
        let turn = self.sim.turn();
        self.set_turn(turn - turn % 52 + 51);
        self.week();
    }

    /// The next week: what the states paid, and the points of the first one for `tech`.
    fn paid(&mut self, tech: u8) -> (Vec<Record>, i64) {
        let (first, had) = (self.records().len(), self.of_state(tech));
        self.week();
        let paid = self.records()[first..].iter();
        let paid = paid.filter(|r| matches!(r.payer, Account::BankReserve(_)));
        (paid.copied().collect(), self.of_state(tech) - had)
    }

    fn records(&self) -> &[Record] {
        self.sim.world().journal.records()
    }

    fn of_state(&self, tech: u8) -> i64 {
        let research = self
            .sim
            .world()
            .get::<fes_sim::agents::research::Research>();
        let givers = &research.tree.bar(0, tech).givers;
        givers.get(&Giver::State).copied().unwrap_or(0)
    }

    /// An owner of the first nation, without coins, at work on `tech` with `points` given.
    fn rival(&mut self, i: usize, tech: u8, points: i64) -> (i32, u8) {
        let owner = self.owners(0)[i];
        let house = self.put_up(owner, 0, 1);
        self.start(house, tech, 8);
        if points > 0 {
            let giver = Giver::Group(owner);
            self.research().tree.give(0, tech, giver, points);
        }
        house
    }
}

fn coins(paid: &[Record]) -> i64 {
    paid.iter().map(|r| r.amount).sum()
}

#[test]
fn the_state_opens_the_trunk_first() {
    let mut lab = Lab::new();
    let node = |lab: &Lab, trade| Some(lab.tech(trade, 2));
    assert_eq!(lab.aims(), [None; 2]);
    lab.new_year();
    assert_eq!(
        lab.aims(),
        [node(&lab, "tools"); 2],
        "all others wait for it"
    );
    let tools = lab.tech("tools", 2);
    lab.finish(0, tools);
    lab.week();
    assert_eq!(lab.aims()[0], Some(tools), "kept until the new year");
    lab.new_year();
    // Two of its own era and the tools of era 3, for which the rest of that era waits.
    assert_eq!(lab.aims(), [node(&lab, "metal"), node(&lab, "tools")]);
    for trade in ["metal", "mineral", "wood", "drink"] {
        let tech = lab.tech(trade, 2);
        lab.finish(0, tech);
    }
    lab.new_year();
    // One node waits for each of the others; here the household goods wait too, through crops.
    assert_eq!(lab.aims()[0], node(&lab, "crops"));
    (0..db(&lab.sim).techs().len() as u8).for_each(|tech| lab.finish(0, tech));
    lab.new_year();
    assert_eq!(lab.aims()[0], None, "nothing is left");
}

#[test]
fn it_begins_with_the_first_year() {
    let mut sim = build_in(ERAS, 42);
    assert_eq!(sim.turn(), 0);
    sim.step().expect("a week");
    let lab = Lab { sim };
    assert_eq!(lab.aims(), [Some(lab.tech("tools", 2)); 2]);
}

#[test]
fn it_gives_a_fifty_second_of_a_tenth_of_its_excess() {
    // The coins above its target, what it pays in a week and the points: whole ones only, and no
    // more than three houses would give.
    for (excess, pays, points) in [
        (5_200_000, 10_000, 50),
        (5_250_000, 10_000, 50),
        (5_304_000, 10_200, 51),
        (RICH, 60_000, 300),
        (103_999, 0, 0),
        (0, 0, 0),
        (-1_000, 0, 0),
    ] {
        let (mut lab, food) = Lab::for_food(excess);
        let (paid, given) = lab.paid(food);
        assert_eq!((coins(&paid), given), (pays, points), "{excess}");
        assert_eq!(raw_excess_of(&lab.sim, 0), excess - pays);
        assert_conserved(&lab.sim, "after the week");
    }
}

#[test]
fn it_takes_what_nobody_works_on() {
    let mut lab = Lab {
        sim: build_in((1, 2), 42),
    };
    let [tools, food, wood] = ["tools", "food", "wood"].map(|trade| lab.tech(trade, 2));
    lab.rival(0, tools, 100);
    lab.new_year();
    assert_eq!(lab.aims()[0], Some(tools), "no other node is open");
    lab.leave_open(0, &["food", "wood"], 2);
    lab.rival(0, food, 24_000);
    lab.new_year();
    assert_eq!(lab.aims()[0], Some(wood));
    lab.rival(1, wood, 0);
    lab.new_year();
    assert_eq!(lab.aims()[0], Some(food), "the one nearest to its end");
    lab.research().tree.gift(0, wood, 24_100);
    lab.new_year();
    assert_eq!(lab.aims()[0], Some(wood));
    lab.research().houses.rows.clear();
    let abroad = lab.owners(1)[0];
    let house = lab.put_up(abroad, 0, 1);
    lab.start(house, food, 8);
    lab.new_year();
    assert_eq!(lab.aims()[0], Some(food), "a rival abroad is none here");
    lab.fill(0, food);
    lab.new_year();
    assert_eq!(lab.aims()[0], Some(wood), "a full node needs nobody");
}

#[test]
fn it_never_passes_an_owner_at_work() {
    let (mut lab, food) = Lab::for_food(RICH);
    let house = lab.rival(0, food, 1_000);
    lab.rival(1, food, 700);
    lab.research().tree.give(0, food, Giver::State, 990);
    let (paid, given) = lab.paid(food);
    assert_eq!((coins(&paid), given), (1_800, 9));
    assert_eq!(lab.paid(food), (vec![], 0));
    // Only those at work count, whatever the other has given.
    lab.research().houses.rows.remove(&house);
    assert_eq!(lab.paid(food), (vec![], 0));
    lab.research().houses.rows.clear();
    assert_eq!(lab.paid(food).1, 300);
}

#[test]
fn a_state_that_was_alone_waits_for_the_owner() {
    let (mut lab, food) = Lab::for_food(RICH);
    assert_eq!(lab.paid(food).1, 300);
    let house = lab.rival(0, food, 0);
    lab.fund(house.0, PLENTY);
    // The owner gives its 100 points first in the week.
    assert_eq!([0; 3].map(|_| lab.paid(food).1), [0; 3]);
    assert_eq!(lab.paid(food).1, 99, "399 of the state against 400");
}

#[test]
fn points_of_those_behind_count_more_and_so_does_the_limit() {
    let (mut lab, food) = Lab::for_food(RICH);
    lab.finish(1, food);
    lab.rival(0, food, 500);
    lab.research().tree.give(0, food, Giver::State, 495);
    let (paid, given) = lab.paid(food);
    assert_eq!((coins(&paid), given), (800, 8), "1,000 against 990 and 8");
}

#[test]
fn behind_on_its_bonds_it_gives_nothing() {
    let (mut lab, food) = Lab::for_food(RICH);
    let world = &mut lab.sim.context_mut().world;
    let bank = world.get_mut::<BankState>();
    bank.debt_hold.resize(2, false);
    bank.debt_hold[0] = true;
    assert_eq!(lab.paid(food), (vec![], 0));
    let world = &mut lab.sim.context_mut().world;
    world.get_mut::<BankState>().debt_hold[0] = false;
    lab.week();
    // The wages of the state come after it and see what is left.
    let (research, wages) = (ResearchSystem, StateSpendingSystem);
    assert_eq!(research.phase(), wages.phase());
    assert!(research.order() < wages.order());
    let left = raw_excess_of(&lab.sim, 0);
    assert_eq!(left, RICH - 60_000);
    let first = lab.records().len();
    run_alone(&mut StateSpendingSystem, lab.sim.context_mut()).expect("the wages");
    let share = db(&lab.sim).config.state_spending_share;
    let of_first = |r: &&Record| r.payer == Account::BankReserve(0);
    let paid: i64 = lab.records()[first..]
        .iter()
        .filter(of_first)
        .map(|r| r.amount)
        .sum();
    let wages = share.mul_int(left);
    let public = db(&lab.sim).config.state_public_wage_share;
    assert_eq!(paid, wages + public.mul_int(left - wages));
}

#[test]
fn the_scholars_live_in_its_capital() {
    let (mut lab, food) = Lab::for_food(RICH);
    lab.set_excess(1, 5_200_000);
    lab.aim(1, food);
    let (paid, _) = lab.paid(food);
    let to = |nation: i32, coins: i64| {
        let home = Account::Households(lab.capital(nation)).node(lab.sim.world());
        (
            Account::BankReserve(nation),
            Account::Households(home),
            coins,
            TransferKind::Wage,
        )
    };
    let paid: Vec<_> = paid
        .iter()
        .map(|r| (r.payer, r.payee, r.amount, r.kind))
        .collect();
    assert_eq!(paid, [to(0, 60_000), to(1, 10_000)]);
}

/// What a nation can be without.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lack {
    People,
    Workshops,
    Owners,
}

impl Lab {
    /// Takes from the first nation what it is to lack.
    fn without(&mut self, lack: Lack) {
        let owners = self.owners(0);
        let services = &self.sim.context().services;
        let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
        let is_there = (0..nodes.count() as i32).map(|node| banks.nation_of(nodes, node) == 0);
        let is_there: Vec<bool> = is_there.collect();
        let abroad = self.capital(1);
        let world = &mut self.sim.context_mut().world;
        match lack {
            Lack::People => {
                let people = &mut world.get_mut::<HouseholdState>().population;
                let homes = people.iter_mut().zip(&is_there).filter(|(_, &there)| there);
                homes.for_each(|(people, _)| *people = 0);
            }
            Lack::Workshops => {
                let table = world.get_mut::<FacilityTable>();
                let rows = table.level.iter_mut().zip(&table.node);
                let rows = rows.filter(|(_, &node)| is_there[node as usize]);
                rows.for_each(|(level, _)| *level = 0);
            }
            Lack::Owners => {
                let homes = &mut world.get_mut::<GroupTable>().node;
                owners
                    .iter()
                    .for_each(|&group| homes[group as usize] = abroad);
            }
        }
    }
}

#[test]
fn a_nation_without_people_workshops_or_companies_holds_nobody_up() {
    let year = |lacks: &[Lack]| {
        let mut lab = Lab::new();
        lacks.iter().for_each(|&lack| lab.without(lack));
        (0..2).for_each(|nation| lab.set_excess(nation, RICH));
        lab.new_year();
        lab.weeks(52);
        let tools = lab.tech("tools", 2);
        assert_eq!(lab.aims(), [Some(tools); 2], "{lacks:?}");
        [0, 1].map(|nation| lab.points(nation, tools))
    };
    let all = [Lack::People, Lack::Workshops, Lack::Owners];
    let [here, abroad] = year(&[]);
    assert!(here > 0 && here == abroad);
    for lack in all {
        let scholars = if lack == Lack::People { 0 } else { here };
        assert_eq!(year(&[lack]), [scholars, abroad], "{lack:?}");
    }
    assert_eq!(year(&all), [0, abroad]);
}

#[test]
fn the_choice_of_a_state_comes_back_from_a_save() {
    let mut lab = Lab::new();
    lab.new_year();
    lab.finish(0, lab.tech("tools", 2));
    assert_saved_and_loaded(&lab.sim);
}
