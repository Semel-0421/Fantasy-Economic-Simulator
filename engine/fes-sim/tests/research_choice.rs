//! What owners put their research houses to work on (era change R8).
use crate::common;

use common::eras::{build_in, build_with, db, fund, know_one, mid, open_rows, still_unlearned};
use common::research::{owners, Key, Lab, PLENTY};
use common::{assert_conserved, coin_gap};
use fes_sim::agents::companies::CompanyState;
use fes_sim::agents::groups::{HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL, KIND_COMPANY};
use fes_sim::agents::research::{Aim, Giver, Research};
use fes_sim::agents::{FacilityTable, GroupTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::testing::companies::stand;
use fes_sim::testing::eras::set_base_price;
use fes_sim::world::NodeBanks;
use fes_sim::Simulation;

/// What brings nothing is worth its cost too.
const ANYTHING: &str = "research.least_return_permille,0";

impl Lab {
    /// A world of two eras in which the first nation can work on the nodes of `trades` alone, each
    /// of 25,000 points, and in which any node is worth its cost.
    fn open_to(trades: &[&str]) -> Self {
        let sim = build_with((1, 2), 42, &[ANYTHING]);
        let mut lab = Self { sim };
        lab.leave_open(0, trades, 2);
        lab
    }

    /// An owner in the first nation with so many coins above its reserve, and no workshop.
    fn owner(&mut self, habit: u8, spare: i64) -> i32 {
        self.owner_in(0, habit, spare)
    }

    fn owner_in(&mut self, nation: i32, habit: u8, spare: i64) -> i32 {
        let owners = self.owners(nation);
        let (owner, other) = (owners[0], owners[1]);
        let world = &mut self.sim.context_mut().world;
        let table = world.get_mut::<FacilityTable>();
        let own = table.group.iter_mut().filter(|group| **group == owner);
        own.for_each(|group| *group = other);
        world.get_mut::<GroupTable>().aid_habit[owner as usize] = habit;
        self.take_coins(owner);
        self.fund(owner, self.reserve(owner) + spare);
        owner
    }

    fn reserve(&self, owner: i32) -> i64 {
        let kind = self.sim.world().get::<GroupTable>().kind[owner as usize];
        db(&self.sim).config.group_start_cash[usize::from(kind)]
    }

    fn give_bakery(&mut self, owner: i32) {
        let bakery = open_rows(&self.sim, "bakery")[0];
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<FacilityTable>().group[bakery] = owner;
    }

    /// Lets the next week come in which `owner` looks for a project.
    fn look(&mut self, owner: i32) {
        let turn = self.sim.turn();
        let mut weeks = turn + 1..=turn + 52;
        let week = weeks.find(|week| (week + owner) % 52 == 0);
        self.set_turn(week.expect("one week of a year") - 1);
        self.week();
    }

    fn houses_of(&self, owner: i32) -> Vec<Key> {
        let houses = &self.sim.world().get::<Research>().houses.rows;
        houses
            .keys()
            .copied()
            .filter(|key| key.0 == owner)
            .collect()
    }

    /// What the first house of `owner` works on, and for how many years.
    fn works_on(&self, owner: i32) -> Option<(Aim, u8)> {
        let project = self.house((owner, 0))?.project.as_ref()?;
        Some((project.aim, project.years))
    }
}

#[test]
fn the_habits_look_at_different_trades() {
    let takes_food = |habit: u8, has_bakery: bool| {
        // Isolate the node decision. Quality has its own competing return in Task 18.
        let mut lab = Lab {
            sim: build_with((1, 2), 42, &[ANYTHING, "research.quality_step_permille,0"]),
        };
        lab.leave_open(0, &["food"], 2);
        let food = lab.tech("food", 2);
        let owner = lab.owner(habit, PLENTY);
        if has_bakery {
            lab.give_bakery(owner);
        }
        lab.look(owner);
        let aim = lab.works_on(owner).map(|(aim, _)| aim);
        assert!(aim.is_none() || aim == Some(Aim::Node(food)));
        aim.is_some()
    };
    assert_eq!(
        [false, true].map(|b| takes_food(HABIT_CALCULATING, b)),
        [true; 2]
    );
    assert_eq!(
        [false, true].map(|b| takes_food(HABIT_CUSTOMARY, b)),
        [false, true]
    );
    assert_eq!(
        [false, true].map(|b| takes_food(HABIT_FRUGAL, b)),
        [false; 2]
    );
}

#[test]
fn it_must_still_be_able_to_lead() {
    // What a rival and the owner have given of 25,000 points.
    for (rivals, own, starts) in [
        (13_000, 0, false),
        (12_500, 0, false),
        (12_000, 0, true),
        (14_000, 5_000, false),
        (12_000, 5_000, true),
    ] {
        let mut lab = Lab::open_to(&["food"]);
        let food = lab.tech("food", 2);
        let owner = lab.owner(HABIT_CALCULATING, PLENTY);
        let rival = lab.owners(0)[1];
        lab.research()
            .tree
            .give(0, food, Giver::Group(rival), rivals);
        if own > 0 {
            lab.research().tree.give(0, food, Giver::Group(owner), own);
        }
        lab.look(owner);
        let given = format!("{rivals} against {own}");
        assert_eq!(lab.works_on(owner).is_some(), starts, "{given}");
    }
}

#[test]
fn it_pays_the_first_year_from_what_it_can_spare() {
    // The coins above the reserve and the price of the house, and the years it chooses: a year is
    // 1,040,000, and after 250 weeks the node is full.
    for (spare, years) in [
        (1_039_999, None),
        (1_040_000, Some(1)),
        (2_079_999, Some(1)),
        (2_080_000, Some(2)),
        (4_160_000, Some(4)),
        (4_999_999, Some(4)),
        (5_000_000, Some(8)),
    ] {
        let mut lab = Lab::open_to(&["food"]);
        let owner = lab.owner(HABIT_CALCULATING, spare);
        let house = lab.price_of_land(owner) + 500_000;
        lab.fund(owner, house);
        let gap = coin_gap(&lab.sim);
        lab.look(owner);
        let chosen = lab.works_on(owner).map(|(_, years)| years);
        assert_eq!(chosen, years, "{spare}");
        let left = lab.cash(Account::Group(owner)) - lab.reserve(owner) - spare;
        assert_eq!(left, if years.is_some() { 0 } else { house });
        assert_eq!(coin_gap(&lab.sim), gap);
    }
}

#[test]
fn research_leaves_the_reserve_of_a_family() {
    const APART: [&str; 3] = [
        ANYTHING,
        "groups.private.start_cash,100000",
        "groups.company.start_cash,900000",
    ];
    for (spare, starts) in [(1_039_999, false), (1_040_000, true)] {
        let mut lab = Lab {
            sim: build_with((1, 2), 42, &APART),
        };
        lab.leave_open(0, &["food"], 2);
        let company = lab.owner(HABIT_CALCULATING, 0);
        lab.take_coins(company);
        let world = &mut lab.sim.context_mut().world;
        world.get_mut::<GroupTable>().kind[company as usize] = KIND_COMPANY;
        stand(world, company, (CompanyState::Open, false));
        let house = lab.price_of_land(company) + 500_000;
        lab.fund(company, 100_000 + spare + house);
        lab.look(company);
        assert_eq!(lab.works_on(company).is_some(), starts, "{spare}");
    }
}

#[test]
fn a_nearly_finished_node_costs_less_than_a_year() {
    let mut lab = Lab::open_to(&["food"]);
    let food = lab.tech("food", 2);
    let owner = lab.owner(HABIT_CALCULATING, 200_000);
    let house = lab.price_of_land(owner) + 500_000;
    lab.fund(owner, house);
    lab.research().tree.gift(0, food, 23_999);
    lab.look(owner);
    assert_eq!(lab.works_on(owner), None, "1,001 points take 11 weeks");
    lab.fund(owner, 20_000);
    lab.look(owner);
    assert_eq!(lab.works_on(owner), Some((Aim::Node(food), 8)));
}

#[test]
fn one_choice_a_year_and_none_while_a_project_runs() {
    let mut lab = Lab::open_to(&["food", "wood"]);
    let owner = lab.owner(HABIT_CALCULATING, PLENTY);
    lab.look(owner);
    let first = lab.works_on(owner).expect("a project");
    assert_eq!(lab.houses_of(owner), [(owner, 0)]);
    lab.look(owner);
    assert_eq!(lab.houses_of(owner), [(owner, 0)]);
    assert_eq!(lab.works_on(owner), Some(first));
    let Aim::Node(tech) = first.0 else {
        panic!("a node");
    };
    lab.fill(0, tech);
    lab.week();
    assert_eq!(lab.works_on(owner), None);
    lab.look(owner);
    assert_eq!(lab.houses_of(owner), [(owner, 0)], "the house was idle");
    let second = lab.works_on(owner).expect("another project");
    assert_ne!(second.0, first.0);
}

#[test]
fn owners_look_once_a_year_in_their_own_week() {
    let mut lab = Lab::open_to(&["food", "wood"]);
    let company = lab.players_company();
    let owner = lab.owner(HABIT_CALCULATING, PLENTY);
    lab.fund(company, PLENTY);
    let mut began = Vec::new();
    for _ in 0..52 {
        let had = lab.houses_of(owner).len();
        lab.week();
        if lab.houses_of(owner).len() > had {
            began.push((lab.sim.turn() + owner) % 52);
        }
    }
    assert_eq!(began, [0]);
    assert_eq!(lab.houses_of(company), [], "the player chooses by hand");
}

/// One bakery of two levels in a nation that has only the node of era 3 for it left, and its owner, at usual
/// prices; the fuel of that method is on no market yet and usually costs `times` its price.
fn before_the_fuel(times: i32) -> (Lab, i32) {
    let (sim, bakery) = still_unlearned((1, 3), &["bakery"]);
    let services = &sim.context().services;
    let place = sim.world().get::<FacilityTable>().node[bakery[0]];
    let nation = services.get::<NodeBanks>().nation_of(services.get(), place);
    let mut lab = Lab { sim };
    lab.leave_open(nation, &["food"], 3);
    let owner = lab.owner_in(nation, HABIT_CALCULATING, PLENTY);
    let fuel = mid(&lab.sim, "aether_fuel");
    let world = &mut lab.sim.context_mut().world;
    let table = world.get_mut::<FacilityTable>();
    (table.group[bakery[0]], table.level[bakery[0]]) = (owner, 2);
    let markets = world.get_mut::<MarketStore>();
    assert_eq!(markets.good_in_trade[fuel.0 as usize], 0);
    let price = markets.good_usual_price[fuel.0 as usize];
    set_base_price(markets, fuel.0, price * times);
    for (asked, &good) in markets.price.iter_mut().zip(&markets.cell_good) {
        *asked = markets.good_usual_price[good as usize];
    }
    (lab, owner)
}

#[test]
fn a_node_whose_fuel_nobody_sells_yet_still_draws() {
    for (times, starts) in [(1, true), (100, false)] {
        let (mut lab, owner) = before_the_fuel(times);
        lab.look(owner);
        assert_eq!(lab.works_on(owner).is_some(), starts, "{times}");
    }
}

/// Sixty weeks of a world of two eras whose groups can pay for everything. The first node, for
/// which all others wait, is done: few owners have the workshops to go for it.
fn sixty_weeks(workers: usize) -> Simulation {
    let mut sim = build_in((1, 2), 42);
    (0..2).for_each(|nation| know_one(&mut sim, nation, "tools", 2));
    sim.set_workers(workers);
    let groups = sim.world().get::<GroupTable>().count();
    (0..groups).for_each(|group| fund(&mut sim, group, 100_000_000));
    for _ in 0..60 {
        sim.step().expect("a week");
    }
    sim
}

#[test]
fn a_small_world_researches_by_itself() {
    let sim = sixty_weeks(1);
    let research = sim.world().get::<Research>();
    assert!(!research.houses.rows.is_empty());
    let given = (0..2).flat_map(|nation| owners(&sim, nation));
    let given = given.map(Giver::Group).any(|giver| {
        let techs = 0..db(&sim).techs().len() as u8;
        let nodes = techs.flat_map(|tech| [(0, tech), (1, tech)]);
        let mut bars = nodes.map(|(nation, tech)| research.tree.bar(nation, tech));
        bars.any(|bar| bar.givers.contains_key(&giver))
    });
    assert!(given, "somebody gave points");
    assert_conserved(&sim, "after sixty weeks");
    assert!(sim.save() == sixty_weeks(8).save(), "1 and 8 workers");
}
