//! What a work is built of and how it goes forward (building race design, BM1).
use fes_core::testing::free_data_dir;
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::FileDataSource;
use fes_sim::world::{bill_of, Bill, Site};

fn database() -> GameDatabase {
    GameDatabase::load(&FileDataSource::new(free_data_dir())).unwrap()
}

fn bill(db: &GameDatabase, key: &str, price: i64, weeks: i32) -> Bill {
    bill_of(db, db.buildings.get(key), price, weeks)
}

/// The bill of a new kind at the price and weeks of the table.
fn listed(db: &GameDatabase, key: &str) -> Bill {
    let def = db.buildings.get(key);
    bill(db, key, def.price, def.weeks)
}

fn units(db: &GameDatabase, bill: &Bill) -> Vec<(String, i32)> {
    let named = |&(good, units)| {
        let good = GoodId::from(good, QualityGrade::Mid);
        (db.good(good).base_key.clone(), units)
    };
    bill.goods.iter().map(named).collect()
}

fn site(steps: i32, got: &[i32]) -> Site {
    Site {
        id: 0,
        price: 500_000,
        weeks: 16,
        steps,
        got: got.to_vec(),
        idle: 0,
    }
}

#[test]
fn the_bill_of_a_temple() {
    let db = database();
    let temple = listed(&db, "temple");
    let goods = [("cut_stone", 96), ("brick", 38), ("lumber", 28)];
    assert_eq!(units(&db, &temple), goods.map(|(k, n)| (k.to_string(), n)));
    assert_eq!((temple.price, temple.wages), (500_000, 250_000));
    assert_eq!(temple.weeks, 16);
}

#[test]
fn the_other_bills() {
    let db = database();
    let c = &db.config;
    let weeks = c.state_project_weeks;
    for (key, bill, units) in [
        ("wall", listed(&db, "wall"), vec![246, 44]),
        ("checkpoint", listed(&db, "checkpoint"), vec![9, 7]),
        ("villa", listed(&db, "villa"), vec![38, 25, 2]),
        ("castle", listed(&db, "castle"), vec![138, 42, 3]),
        (
            "farmland",
            bill(&db, "farmland", c.state_farmland_cost, weeks),
            vec![83, 8],
        ),
        (
            "mine",
            bill(&db, "mine", c.state_mine_cost, weeks),
            vec![133, 13],
        ),
        (
            "harbour",
            bill(&db, "harbour", c.state_harbor_cost, weeks),
            vec![269, 83],
        ),
    ] {
        let counted: Vec<i32> = bill.goods.iter().map(|&(_, units)| units).collect();
        assert_eq!(counted, units, "{key}");
    }
}

/// Units count over all tiles together: seven tiles need 13 stones, not seven times two.
#[test]
fn three_tiles_of_paving() {
    let db = database();
    let paving = bill(&db, "paving", 15_000, 3);
    assert_eq!(units(&db, &paving), [("cut_stone".to_string(), 6)]);
    assert_eq!(paving.wages, 7_500);
    assert_eq!(bill(&db, "paving", 35_000, 7).goods[0].1, 13);
    let little = bill(&db, "paving", 10, 1);
    assert_eq!(little.goods[0].1, 1, "at least one unit");
}

#[test]
fn a_step_never_outruns_its_stone() {
    let db = database();
    let temple = listed(&db, "temple");
    let needed = [1, 8, 16].map(|steps| temple.needed(0, steps));
    assert_eq!(needed, [6, 48, 96]);
    assert!(!temple.can_step(&site(7, &[47, 38, 28])));
    assert!(temple.can_step(&site(7, &[48, 38, 28])));
    assert!(
        !temple.can_step(&site(7, &[48, 18, 28])),
        "19 bricks by then"
    );
    assert!(!temple.can_step(&site(16, &[96, 38, 28])), "it is done");
}

#[test]
fn the_wages_add_up() {
    let bill = Bill {
        goods: Vec::new(),
        price: 500_002,
        wages: 250_001,
        weeks: 16,
    };
    let steps = (1..=16).map(|step| bill.wage(step));
    assert_eq!(steps.clone().sum::<i64>(), 250_001);
    assert!(steps.clone().max().unwrap() - steps.min().unwrap() <= 1);
}

#[test]
fn promised_falls_to_nothing() {
    let promised = [0, 4, 16].map(|steps| site(steps, &[]).promised());
    assert_eq!(promised, [500_000, 375_000, 0]);
}
