//! What fine goods and treasure add up to (splendour design 8.1).
use crate::common::build_sample;
use crate::common::land::{MIDDLE, WEST};
use crate::common::splendour::Show;
use fes_core::QualityGrade::{Best, High, Low, Mid};
use fes_core::WorldLevel;
use fes_sim::agents::splendour::{count, faded, shows, worth, Host, Row, Splendour};
use fes_sim::agents::GroupTable;
use fes_sim::economy::pricing::luxury_share;
use fes_sim::economy::treasure::{keep, offer, take_back, Holder, Treasure};
use fes_sim::economy::HouseholdState;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;

const YEAR: i32 = 52;

#[test]
fn ten_high_ales() {
    let show = Show::new();
    let config = &show.sim.context().services.database.config;
    let share = luxury_share(config, show.good("ale", High));
    assert_eq!(worth(10, 900, share, 1_000), 8_100);
    assert_eq!(worth(10, 900, share, 1_500), 12_150);
}

#[test]
fn low_and_mid_count_nothing() {
    let mut show = Show::new();
    let house = Host::House(show.at(WEST));
    show.buys(house, "ale", Mid, 10);
    show.buys(house, "luneth_silk", Low, 10);
    assert_eq!(show.figure(house), 0);
    show.buys(house, "ale", High, 10);
    assert!(show.figure(house) > 0);
}

#[test]
fn building_stone_shows_nothing() {
    let mut show = Show::new();
    let place = Host::Place(show.at(WEST));
    show.buys(place, "brick", High, 10);
    show.buys(place, "cut_stone", Best, 10);
    assert_eq!(show.figure(place), 0);
    let db = &show.sim.context().services.database;
    let shown = |key, grade| shows(db, show.good(key, grade).id.0);
    assert!(!shown("brick", High) && !shown("cut_stone", Best));
    assert!(shown("bread", High) && !shown("bread", Mid));
}

#[test]
fn it_fades_to_nothing() {
    assert_eq!(faded(8_100, 52), 7_944);
    assert_eq!(faded(1, 208), 0);
    assert_eq!(faded(0, 52), 0);
}

#[test]
fn silk_lasts_longer_than_ale() {
    let mut show = Show::new();
    let house = Host::House(show.at(WEST));
    show.buys(house, "ale", High, 1);
    show.buys(house, "luneth_silk", High, 1);
    let bought = show.row(house);
    assert_eq!(bought.used, 2_025, "0.9 of 2,250");
    assert_eq!(
        bought.lasting,
        i64::from(show.good("luneth_silk", High).base_price)
    );
    let row = show.row_mut(house);
    (row.used, row.lasting) = (1_000, 1_000);
    show.step(YEAR);
    let left = show.row(house);
    assert!(left.lasting > 700 && left.lasting < 1_000, "{left:?}");
    assert!(left.used < 400 && left.used > 0, "{left:?}");
}

#[test]
fn treasure_counts_a_quarter_and_never_wears() {
    let mut show = Show::new();
    let seat = show.at(WEST);
    let worth = show.keeps(Holder::Noble(seat), "argen", Mid, 5);
    assert_eq!(show.figure(Host::House(seat)), worth / 4);
    show.step(YEAR);
    let row = show.row(Host::House(seat));
    let kept = Row {
        quarters: [worth / 4; 4],
        ..Row::default()
    };
    assert_eq!(row, kept, "nothing of it is in the parts that wear");
    assert_eq!(show.figure(Host::House(seat)), worth / 4);
}

#[test]
fn treasure_offered_for_sale_is_gone() {
    let mut show = Show::new();
    let seat = show.at(WEST);
    let holder = Holder::Noble(seat);
    let worth = show.keeps(holder, "argen_plate", High, 2);
    assert_eq!(offer(show.sim.context_mut(), holder, 1), 1);
    assert_eq!(show.figure(Host::House(seat)), worth / 2 / 4);
    assert_eq!(take_back(show.world(), holder), 1);
    assert_eq!(show.figure(Host::House(seat)), worth / 4);
}

#[test]
fn a_quarter_is_the_mean_of_its_weeks() {
    let mut show = Show::new();
    let house = Host::House(show.at(WEST));
    *show.row_mut(house) = Row {
        used: 1_300,
        quarters: [5, 6, 7, 8],
        ..Row::default()
    };
    show.close();
    let row = show.row(house);
    assert_eq!((row.quarters, row.sum), ([100, 5, 6, 7], 0));
}

#[test]
fn a_place_without_people_is_zero() {
    let mut show = Show::new();
    let [empty, full] = [WEST, MIDDLE].map(|place| show.at(place));
    let people = show.world().get_mut::<HouseholdState>();
    people.population[empty as usize] = 0;
    people.population[full as usize] = 2_000;
    for place in [empty, full] {
        show.row_mut(Host::Place(place)).used = 13_000;
    }
    show.close();
    assert_eq!(show.row(Host::Place(empty)).quarters[0], 0);
    assert_eq!(show.row(Host::Place(full)).quarters[0], 500);
}

/// Every kind of host shows something, on a world in which all systems run.
fn furnish(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let (db, nodes) = (&ctx.services.database, ctx.services.get::<NodeTable>());
    let town = nodes.level_start(WorldLevel::City);
    let silk = db.try_get_good("luneth_silk", High).unwrap().0;
    let owner = ctx.world.get::<GroupTable>().count() as i32 - 1;
    for host in [
        Host::House(town),
        Host::Place(town),
        Host::Owner(owner),
        Host::Player(0),
    ] {
        count(&mut ctx.world, db, host, silk, 3, true);
    }
    let item = ctx.world.get::<Treasure>().items[0];
    keep(&mut ctx.world, Holder::Noble(town), item, 7);
}

#[test]
fn one_and_eight_workers_and_a_save_give_the_same_rows() {
    let run = |workers: usize, is_saved: bool| {
        let mut sim = build_sample(&[]);
        sim.set_workers(workers);
        furnish(&mut sim);
        for week in 0..14 {
            if is_saved && week == 6 {
                let services = &sim.context().services;
                let (db, map) = (&services.database, &services.map);
                sim = Simulation::load((**db).clone(), (**map).clone(), &sim.save()).unwrap();
            }
            sim.step().unwrap();
        }
        sim.world().get::<Splendour>().clone()
    };
    let alone = run(1, false);
    for rows in [&alone.houses, &alone.places, &alone.owners, &alone.player] {
        assert!(rows.iter().any(|row| row.quarters[0] > 0 && row.sum > 0));
    }
    assert_eq!(run(8, false), alone);
    assert_eq!(run(1, true), alone);
}

#[test]
fn a_damaged_show_is_refused() {
    let refused = |damage: fn(&mut Splendour)| {
        let mut show = Show::new();
        damage(show.world().get_mut());
        let services = &show.sim.context().services;
        let (db, map) = (&services.database, &services.map);
        Simulation::load((**db).clone(), (**map).clone(), &show.sim.save()).is_err()
    };
    assert!(!refused(|_| ()));
    assert!(refused(|books| books.houses[0].used = -1));
    assert!(refused(|books| books.places[0].quarters[3] = -1));
    assert!(refused(|books| books.player[0].lasting = i64::MAX));
    assert!(refused(|books| books.houses[0].pace = 999));
    assert!(refused(|books| books.houses[0].pace = 2_001));
    assert!(
        refused(|books| books.owners.push(Row::default())),
        "of no group"
    );
    assert!(refused(|books| {
        books.houses.pop();
    }));
    assert!(refused(|books| books.costs[0][4] = -1));
    assert!(refused(|books| books.closed[0] = 5));
    assert!(refused(|books| {
        books.costs.pop();
    }));
    assert!(refused(|books| {
        books.closed.pop();
    }));
}
