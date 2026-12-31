//! A village shows its opinion by the pace at which its people leave bondage (regional guilds
//! design 8.6, VF1 to VF3; plan Q-n).
use crate::common::assert_saved_and_loaded;
use crate::common::land::{MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::discontent::Land;
use fes_core::{Fx, WorldLevel};
use fes_data::config::RegionalRules;
use fes_sim::agents::discontent::{collected, collected_at, pace, Discontent};
use fes_sim::agents::labor::LaborState;
use fes_sim::agents::migration_system::MigrationSystem;
use fes_sim::agents::{MigrationState, NobleState, PurseState};
use fes_sim::economy::{HouseholdCash, HouseholdState};
use fes_sim::testing::run_alone;
use fes_sim::world::NodeTable;

const PEOPLE: i64 = 100_000;
const QUARTER_END: i32 = 12;

/// Six places in which nobody earned anything, so that nobody wants to move. The people of the
/// village are bound.
fn still(rows: &[&str]) -> Land {
    let mut land = Land::with(rows);
    let village = land.at(VILLAGE) as usize;
    let world = land.world();
    world.get_mut::<LaborState>().employment.fill(Fx::ONE_RAW);
    world.get_mut::<MigrationState>().free_share[village] = 0;
    world.get_mut::<Discontent>().free[village] = false;
    let cash = world.get_mut::<HouseholdCash>();
    for place in 0..cash.cash.len() {
        cash.spent_year[place] -= cash.year_income(place);
    }
    land
}

/// Each of the place earned that many coins in the year that ends.
fn earned(land: &mut Land, place: &str, coins: i64) {
    let place = land.at(place) as usize;
    let world = land.world();
    let people = world.get::<HouseholdState>().population[place];
    let cash = world.get_mut::<HouseholdCash>();
    cash.spent_year[place] += coins * people - cash.year_income(place);
}

fn begin_year(land: &mut Land, year: i32) {
    set_turn(&mut land.sim, 52 * year);
    run_alone(&mut MigrationSystem::default(), land.sim.context_mut()).unwrap();
}

fn free_share(land: &Land) -> i64 {
    land.sim.world().get::<MigrationState>().free_share[land.at(VILLAGE) as usize]
}

fn pull(land: &Land) -> i32 {
    land.sim.world().get::<Discontent>().pull[land.at(VILLAGE) as usize]
}

fn collected_there(land: &Land) -> i64 {
    let ctx = land.sim.context();
    collected_at(&ctx.world, &ctx.services, land.at(VILLAGE), 1_000)
}

#[test]
fn the_pace_runs_from_half_to_double() {
    let rules = RegionalRules::default();
    let paces = [0, 333, 1_000].map(|figure| pace(figure, &rules));
    assert_eq!(paces, [500, 999, 2_000]);
}

/// The law has stood for so long that the first tenth is freed.
#[test]
fn a_squeezed_village_is_free_sooner() {
    let freed = |figure: i32| {
        let mut land = still(&[]);
        land.set_figure(VILLAGE, figure);
        land.world()
            .get_mut::<MigrationState>()
            .enacted_year
            .fill(0);
        begin_year(&mut land, 20);
        free_share(&land)
    };
    let tenth = Fx::from_permille(100).raw();
    assert_eq!(freed(0), tenth / 2);
    assert_eq!(freed(333), tenth * 999 / 1_000);
    assert_eq!(freed(1_000), tenth * 2);
}

/// How many of 100,000 bound people run away to a town that pays.
fn run_away(rows: &[&str], figure: i32, contract_holds: bool) -> i64 {
    let mut land = still(rows);
    let village = land.at(VILLAGE) as usize;
    let world = land.world();
    world.get_mut::<HouseholdState>().population[village] = PEOPLE;
    world.get_mut::<NobleState>().contract_holds[village] = contract_holds;
    earned(&mut land, WEST, 4);
    land.set_figure(VILLAGE, figure);
    begin_year(&mut land, 1);
    assert_eq!(free_share(&land) % Fx::ONE_RAW, 0, "nobody left is free");
    PEOPLE - land.world().get::<HouseholdState>().population[village]
}

#[test]
fn before_the_law_more_run_away() {
    let near = |rows: &[&str], figure, contract_holds, people: i64| {
        let gone = run_away(rows, figure, contract_holds);
        // A share is rounded to parts of 65,536.
        assert!(
            (gone - people).abs() <= 5,
            "{gone} for {people} at {figure}"
        );
    };
    near(&[], 0, true, 500);
    near(&[], 1_000, true, 2_000);
    near(&[], 1_000, false, 6_000);
    let many = ["migration.flee_permille,400"];
    near(&many, 1_000, false, PEOPLE);
}

#[test]
fn the_best_town_pulls_by_its_pay() {
    let mut land = still(&[]);
    earned(&mut land, VILLAGE, 1);
    earned(&mut land, MIDDLE, 2);
    earned(&mut land, WEST, 4);
    land.hired(VILLAGE, 0);
    assert_eq!(
        land.causes(VILLAGE).work,
        0,
        "nothing noted in the first year"
    );
    begin_year(&mut land, 1);
    assert_eq!(pull(&land), 750, "3 of the 4 coins of West City");
    assert_eq!(land.causes(VILLAGE).work, 750);
    land.close(52 + QUARTER_END);
    assert_eq!(land.figure(VILLAGE), 750 * 300 / 1_000 / 4);
    assert_saved_and_loaded(&land.sim);
}

#[test]
fn without_a_town_there_is_no_pull() {
    let left = |spoil: fn(&mut Land)| {
        let mut land = still(&[]);
        earned(&mut land, VILLAGE, 1);
        earned(&mut land, WEST, 4);
        begin_year(&mut land, 1);
        assert_eq!(pull(&land), 750);
        spoil(&mut land);
        begin_year(&mut land, 2);
        pull(&land)
    };
    let no_town = left(|land| {
        let nodes = land.sim.context().services.get::<NodeTable>();
        let village = |&place: &i32| nodes.level_of(place) == WorldLevel::Village;
        let mut places = land.sim.world().get::<PurseState>().nation_nodes.clone();
        places[0].retain(village);
        land.world().get_mut::<PurseState>().nation_nodes = places;
    });
    assert_eq!(no_town, 0);
    assert_eq!(left(|land| earned(land, WEST, 0)), 0, "no town pays more");
    let nobody = left(|land| {
        let village = land.at(VILLAGE) as usize;
        land.world().get_mut::<HouseholdState>().population[village] = 0;
    });
    assert_eq!(nobody, 0);
}

#[test]
fn the_villages_figure_cuts_no_tax() {
    let mut land = still(&[]);
    land.set_figure(VILLAGE, 1_000);
    assert_eq!(collected_there(&land), 1_000);
    let village = land.at(VILLAGE) as usize;
    land.world().get_mut::<MigrationState>().free_share[village] = Fx::ONE_RAW - 1;
    land.close(QUARTER_END);
    assert_eq!((land.figure(VILLAGE), collected_there(&land)), (750, 1_000));
}

/// From the next quarter on.
#[test]
fn a_free_village_counts_like_a_city() {
    let mut land = still(&[]);
    let village = land.at(VILLAGE) as usize;
    land.world().get_mut::<Discontent>().pull[village] = 800;
    land.set_figure(VILLAGE, 1_000);
    land.hired(VILLAGE, 900);
    assert_eq!(land.causes(VILLAGE).work, 800);
    land.world().get_mut::<MigrationState>().free_share[village] = Fx::ONE_RAW;
    assert_eq!(land.causes(VILLAGE).work, 200, "one in ten is without work");
    assert_eq!(
        collected_there(&land),
        1_000,
        "the quarter began in bondage"
    );
    land.close(QUARTER_END);
    let figure = land.figure(VILLAGE);
    assert_eq!(figure, 1_000 - (1_000 - 60) / 4);
    assert_eq!(collected_there(&land), collected(1_000, figure, 500, 0));
}
