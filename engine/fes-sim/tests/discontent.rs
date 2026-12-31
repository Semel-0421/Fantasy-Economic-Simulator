//! How discontent the people of a place are (regional guilds design 8.5, DC1, DC2 and DC7).
use crate::common::fiscal::systems_of;
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_data::config::RegionalRules;
use fes_sim::agents::buildings::BuildingState;
use fes_sim::agents::discontent::{causes, collected, moved, target, Causes, Discontent};
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::{BankState, FacilityTable, IncomeTaxState};
use fes_sim::agents::{NobleState, PolicyState};
use fes_sim::economy::HouseholdState;
use fes_sim::views::{settlement, DiscontentView};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Simulation, WorldState};

const QUARTER_END: i32 = 12;
const PEOPLE: i64 = 1_000;
const NONE: Causes = Causes {
    want: 0,
    burden: 0,
    work: 0,
};

/// Six places of a thousand people, all with work, under customary tolls. No system runs.
pub(crate) struct Land {
    pub(crate) sim: Simulation,
}

impl Land {
    pub(crate) fn new() -> Self {
        Self::with(&[])
    }

    pub(crate) fn with(rows: &[&str]) -> Self {
        let rows = [&["migration.jobs_per_facility_level,300"], rows].concat();
        let mut land = Self {
            sim: systems_of(&LandMap::new(&rows), &[]),
        };
        let world = land.world();
        world.get_mut::<FacilityTable>().level.fill(0);
        let people = world.get_mut::<HouseholdState>();
        people.population.fill(PEOPLE);
        people.income_per_head.fill(Fx::ONE_RAW);
        world.get_mut::<BuildingState>().wages_week.fill(PEOPLE);
        land
    }

    pub(crate) fn at(&self, place: &str) -> i32 {
        node(&self.sim, place)
    }

    pub(crate) fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    /// The necessities of the year so far.
    fn necessities(&mut self, place: &str, wanted: i64, met: i64) {
        let place = self.at(place) as usize;
        let people = self.world().get_mut::<HouseholdState>();
        (people.necessity_wanted[place], people.necessity_met[place]) = (wanted, met);
    }

    /// As many as find work on the building sites, where each earns one coin.
    pub(crate) fn hired(&mut self, place: &str, hands: i64) {
        let place = self.at(place) as usize;
        self.world().get_mut::<BuildingState>().wages_week[place] = hands;
    }

    fn lord_step(&mut self, place: &str, step: i8) {
        let nodes = self.sim.context().services.get::<NodeTable>();
        let region = nodes.ancestor_at(self.at(place), fes_core::WorldLevel::Region);
        self.world().get_mut::<LocalRule>().toll_step[region as usize] = step;
    }

    fn nation_step(&mut self, place: &str, step: i32) {
        let s = &self.sim.context().services;
        let nation = s
            .get::<NodeBanks>()
            .nation_of(s.get::<NodeTable>(), self.at(place));
        self.world().get_mut::<PolicyState>().toll_step[nation as usize] = step;
    }

    pub(crate) fn set_figure(&mut self, place: &str, figure: i32) {
        let place = self.at(place) as usize;
        self.world().get_mut::<Discontent>().figure[place] = figure;
    }

    pub(crate) fn figure(&self, place: &str) -> i32 {
        self.sim.world().get::<Discontent>().figure[self.at(place) as usize]
    }

    pub(crate) fn causes(&self, place: &str) -> Causes {
        let ctx = self.sim.context();
        causes(&ctx.world, &ctx.services, self.at(place))
    }

    /// Plays the week `turn`, by default the last one of a quarter.
    pub(crate) fn close(&mut self, turn: i32) {
        set_turn(&mut self.sim, turn);
        self.sim.step().unwrap();
    }

    /// Want 500, burden 500 and work 200 in West City.
    fn as_in_the_spec(&mut self) {
        self.necessities(WEST, 1_000, 750);
        self.lord_step(WEST, 2);
        self.hired(WEST, 900);
    }
}

#[test]
fn the_example_of_the_spec() {
    let rules = RegionalRules::default();
    let causes = Causes {
        want: 500,
        burden: 500,
        work: 200,
    };
    assert_eq!(target(causes, 0, &rules), 410);
    assert_eq!(target(causes, 1, &rules), 310);
    assert_eq!(target(NONE, 2, &rules), 0, "never below 0");
    let all = Causes {
        want: 1_000,
        burden: 1_000,
        work: 1_000,
    };
    assert_eq!(target(all, 0, &rules), 1_000);
    let mut land = Land::new();
    land.as_in_the_spec();
    assert_eq!(land.causes(WEST), causes);
    let west = land.at(WEST) as usize;
    land.world().get_mut::<LocalRule>().relief_step[west] = 1;
    land.close(QUARTER_END);
    assert_eq!(land.figure(WEST), 310 / 4);
    assert_saved_and_loaded(&land.sim);
}

#[test]
fn it_moves_a_quarter_of_the_way() {
    assert_eq!(moved(0, 410), 102);
    assert_eq!(moved(102, 410), 179);
    assert_eq!([moved(3, 0), moved(2, 0), moved(1, 0)], [2, 1, 0]);
    assert_eq!(moved(409, 410), 410);
    assert_eq!(moved(410, 410), 410);
}

#[test]
fn only_the_end_of_a_quarter_moves_it() {
    let mut land = Land::new();
    land.as_in_the_spec();
    for turn in [0, QUARTER_END - 1, QUARTER_END + 1] {
        land.close(turn);
        assert_eq!(land.figure(WEST), 0, "week {turn}");
    }
    land.close(QUARTER_END);
    assert_eq!(land.figure(WEST), 102);
    assert_eq!(land.figure(EAST), 0, "nothing presses on it");
}

#[test]
fn the_quarter_reads_its_own_weeks() {
    let mut land = Land::new();
    let mut quarter = |turn: i32, wanted: i64, met: i64| {
        land.necessities(WEST, wanted, met);
        let want = land.causes(WEST).want;
        land.close(turn);
        want
    };
    assert_eq!(quarter(12, 13_000, 13_000), 0);
    assert_eq!(quarter(25, 26_000, 13_000 + 9_750), 500);
    assert_eq!(quarter(38, 39_000, 22_750 + 13_000), 0);
    assert_eq!(quarter(51, 52_000, 35_750), 1_000, "nothing came");
    // The sums start again with the new year.
    assert_eq!(quarter(64, 12_000, 9_000), 500);
    assert_eq!(quarter(77, 25_000, 22_000), 0);
    assert_eq!(quarter(103, 60_000, 57_000), 0);
    assert_eq!(quarter(116, 60_000, 45_000), 500, "more than a year before");
    assert_eq!(quarter(129, 60_000, 45_000), 0, "they wanted nothing");
}

#[test]
fn each_step_above_the_custom_weighs() {
    let mut land = Land::new();
    land.lord_step(WEST, 1);
    assert_eq!(land.causes(WEST).burden, 250);
    land.nation_step(WEST, 3);
    assert_eq!(land.causes(WEST).burden, 550);
    assert_eq!(land.causes(VILLAGE).burden, 550, "of the same lord");
    assert_eq!(land.causes(MIDDLE).burden, 300, "of another");
    assert_eq!(land.causes(EAST).burden, 0, "of another nation");
    land.nation_step(WEST, 5);
    land.lord_step(WEST, 3);
    assert_eq!(land.causes(WEST).burden, 1_000);
}

#[test]
fn steps_under_normal_do_not_please() {
    let mut land = Land::new();
    land.lord_step(WEST, -2);
    assert_eq!(land.causes(WEST), NONE);
    land.nation_step(WEST, 1);
    assert_eq!(
        land.causes(WEST).burden,
        100,
        "nor do they make up for the king's"
    );
    land.lord_step(WEST, 1);
    land.nation_step(WEST, -3);
    assert_eq!(land.causes(WEST).burden, 250);
}

#[test]
fn work_is_counted_as_for_those_who_move() {
    let mut land = Land::new();
    land.hired(WEST, 1_500);
    assert_eq!(land.causes(WEST).work, 0);
    land.hired(WEST, 100);
    assert_eq!(land.causes(WEST).work, 1_000, "twice nine tenths");
    let west = land.at(WEST);
    let facilities = land.world().get_mut::<FacilityTable>();
    let f = (0..facilities.count()).find(|&f| facilities.node[f] == west);
    facilities.level[f.expect("a workshop in the town")] = 2;
    assert_eq!(land.causes(WEST).work, 600, "700 of 1,000 work");
}

#[test]
fn a_place_without_people_has_none() {
    let mut land = Land::new();
    land.as_in_the_spec();
    land.set_figure(WEST, 400);
    let west = land.at(WEST) as usize;
    land.world().get_mut::<HouseholdState>().population[west] = 0;
    assert_eq!(land.causes(WEST), NONE);
    land.close(QUARTER_END);
    assert_eq!(land.figure(WEST), 0);
}

#[test]
fn it_reads_no_treasury_and_no_collection() {
    let figures = |coins: i64| {
        let mut land = Land::new();
        land.as_in_the_spec();
        let world = land.world();
        world.get_mut::<BankState>().reserve.fill(coins);
        world.get_mut::<NobleState>().cash.fill(coins);
        let collected = world.get_mut::<IncomeTaxState>();
        collected.last_households.fill(coins);
        collected.last_companies.fill(coins);
        let rule = world.get_mut::<LocalRule>();
        rule.income_year.fill(coins);
        rule.income_last.fill(coins);
        rule.toll_year.fill(coins);
        rule.toll_last.fill(coins);
        land.close(QUARTER_END);
        land.sim.world().get::<Discontent>().figure.clone()
    };
    let poor = figures(0);
    assert!(poor.iter().any(|&figure| figure > 0));
    assert_eq!(poor, figures(1_000_000));
}

#[test]
fn a_wrong_figure_is_refused() {
    let load = |land: &Land| {
        let s = &land.sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &land.sim.save())
    };
    let mut land = Land::new();
    land.set_figure(WEST, 1_000);
    assert!(load(&land).is_ok());
    for wrong in [-1, 1_001] {
        land.set_figure(WEST, wrong);
        assert!(load(&land).is_err(), "{wrong}");
    }
    land.set_figure(WEST, 0);
    let west = land.at(WEST) as usize;
    land.world().get_mut::<Discontent>().met_seen[west] = -1;
    assert!(load(&land).is_err());
    land.world().get_mut::<Discontent>().met_seen[west] = 0;
    for wrong in [-1, 1_001] {
        land.world().get_mut::<Discontent>().pull[west] = wrong;
        assert!(load(&land).is_err(), "pull {wrong}");
    }
    land.world().get_mut::<Discontent>().pull[west] = 0;
    land.world().get_mut::<Discontent>().swing[0] = -1;
    assert!(load(&land).is_err());
}

#[test]
fn the_settlement_shows_the_figure_and_its_causes() {
    assert_eq!(collected(1_000, 410, 500, 0), 795);
    let mut land = Land::new();
    land.as_in_the_spec();
    land.set_figure(WEST, 410);
    let west = land.at(WEST);
    let seen_from = |land: &mut Land, place: i32| {
        let player = land.world().get_mut::<PlayerState>();
        (player.node, player.travel_destination) = (place, -1);
        settlement(&land.sim).expect("a settlement").discontent
    };
    let expected = DiscontentView {
        figure: 410,
        causes: Causes {
            want: 500,
            burden: 500,
            work: 200,
        },
        collected_permille: 795,
        pace_permille: None,
    };
    assert_eq!(seen_from(&mut land, west), expected);
    let village = land.at(VILLAGE);
    land.set_figure(VILLAGE, 1_000);
    let bound = seen_from(&mut land, village);
    assert_eq!((bound.figure, bound.collected_permille), (1_000, 1_000));
    land.world().get_mut::<Discontent>().free[village as usize] = true;
    assert_eq!(seen_from(&mut land, village).collected_permille, 500);
}

#[test]
fn one_and_eight_workers_and_a_save_give_the_same_figure() {
    let start = |workers: usize| {
        let mut sim = build_sample(&[]);
        sim.set_workers(workers);
        sim
    };
    let play = |sim: &mut Simulation, weeks: i32| {
        (0..weeks).for_each(|_| {
            sim.step().unwrap();
        });
    };
    let end = |sim: &Simulation| (sim.world().get::<Discontent>().clone(), sim.world_hash());
    let mut one = start(1);
    play(&mut one, 7);
    let s = &one.context().services;
    let save = one.save();
    let mut loaded =
        Simulation::load((*s.database).clone(), (*s.map).clone(), &save).expect("load");
    play(&mut one, 6);
    let (books, hash) = end(&one);
    assert!(books.figure.iter().any(|&figure| figure > 0));
    let mut eight = start(8);
    play(&mut eight, 13);
    assert_eq!(end(&eight), (books.clone(), hash));
    play(&mut loaded, 6);
    assert_eq!(end(&loaded), (books, hash));
}
