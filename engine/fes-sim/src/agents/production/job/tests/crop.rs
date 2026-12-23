//! A seasonal farm's week in the job: what it grows, and where the harvest and its cost go.
use super::*;
use crate::agents::cargo::warehouse_holder;
use crate::seasons::crops::{CropLine, StandingCrops};

const WHEAT: i32 = 1;
const OWN: Account = Account::Facility(0);

/// Half of a four-week harvest is due.
const MID_SEASON: SeasonNow = SeasonNow {
    harvest: 0,
    yield_permille: 1000,
    length: 4,
    weeks_done: 2,
};

const FARM: AidCase = AidCase {
    kind: 0,
    season: Some(MID_SEASON),
    ..AID_CASE
};

fn book(book: i64) -> InventoryBasis {
    InventoryBasis {
        book,
        ..InventoryBasis::FREE
    }
}

/// A harvest of 100 units that cost 1,001, none of it brought in.
fn harvest() -> StandingCrops {
    let mut crops = StandingCrops::default();
    crops.grow(0, WHEAT, 100, Some(book(1001)));
    crops.begin(0, 0, 1000);
    crops
}

/// Where a week's release went.
#[derive(Debug, Default, PartialEq, Eq)]
struct Released {
    due: i64,
    shelf: i64,
    seed: i64,
    warehouse: i64,
    /// What the market's forecast counts.
    counted: i64,
    /// Haul paid.
    paid: i64,
    /// Book cost on the shelf, in the seed store and in the warehouse, and left with the crop.
    cost: [i64; 4],
}

fn release(case: AidCase, prepare: impl FnOnce(&mut ProductionJob)) -> Released {
    let mut out = Released::default();
    let run = run_aid_job(case, |job| {
        *job.harvests.crops = harvest();
        prepare(job);
        let mut marks = super::super::survey::CellMarks::off();
        job.release_harvest(0, &|_, _| false, &mut |_| (), &mut marks);
        let known = |basis: Option<InventoryBasis>| basis.expect("a known cost").book;
        for (_, lot) in job
            .markets
            .titled_lots()
            .filter(|(_, lot)| lot.owner == OWN)
        {
            out.shelf += i64::from(lot.units);
            out.cost[0] += known(lot.basis);
        }
        for lot in job.store.lots(0, WHEAT) {
            out.seed += lot.units;
            out.cost[1] += known(lot.basis);
        }
        for (_, _, lot) in job.cargo.basis_lots() {
            out.warehouse += i64::from(lot.units);
            out.cost[2] += known(lot.basis);
        }
        for line in job.harvests.crops.lines(0) {
            out.due += line.target - line.taken;
            out.cost[3] += line.cost.book;
        }
        out.counted = job.cell_produced.iter().sum();
    });
    out.paid = case.cash - run.cash;
    out
}

#[test]
fn a_released_lot_carries_its_crop_cost() {
    let expected = Released {
        due: 50,
        shelf: 50,
        counted: 50,
        cost: [500, 0, 0, 501],
        ..Released::default()
    };
    assert_eq!(release(FARM, |_| ()), expected);
}

#[test]
fn a_harvest_follows_the_current_route_and_its_haul() {
    let case = AidCase {
        outlet: (1, 3),
        ..FARM
    };
    let mut cell = [0; 2];
    let out = release(case, |_| ());
    run_aid_job(case, |job| {
        *job.harvests.crops = harvest();
        job.execute();
        cell = [0, 1].map(|c| job.markets.owned_by(c, OWN));
    });
    assert_eq!(cell, [0, 50], "the crop goes to the route of the week");
    assert!(out.paid > 0);
    assert_eq!(out.cost, [500 + out.paid, 0, 0, 501]);
}

#[test]
fn a_crop_without_an_outlet_stays_due() {
    let case = AidCase {
        outlet: (-1, 0),
        ..FARM
    };
    let out = release(case, |_| ());
    assert_eq!((out.due, out.shelf, out.cost[3]), (100, 0, 1001));
}

#[test]
fn a_full_market_holds_the_harvest_back_and_a_later_week_brings_it_in() {
    let fill = |left: i32| {
        move |job: &mut ProductionJob| {
            let units = job.markets.consign_room(0) - left;
            assert!(job.markets.consign_owned(0, Account::Households(0), units));
        }
    };
    let none = release(FARM, fill(0));
    assert_eq!((none.due, none.shelf, none.cost[3]), (100, 0, 1001));
    let some = release(FARM, fill(7));
    assert_eq!((some.due, some.shelf), (93, 7));
    assert_eq!(some.cost[0] + some.cost[3], 1001);
    let after = AidCase {
        season: Some(SeasonNow {
            weeks_done: 4,
            ..MID_SEASON
        }),
        ..FARM
    };
    let all = release(after, |job| {
        job.harvests.crops.take(0, WHEAT, 7);
    });
    assert_eq!((all.due, all.shelf), (0, 93));
}

#[test]
fn the_players_farm_fills_its_warehouse_first_and_sells_the_rest() {
    let case = AidCase {
        owner: OWNER_PLAYER,
        ..FARM
    };
    let out = release(case, |job| {
        job.warehouse = CargoCapacity {
            max_weight: 30,
            max_size: i64::MAX,
        };
    });
    assert_eq!((out.warehouse, out.shelf, out.due), (30, 20, 50));
    assert_eq!(
        out.counted, 20,
        "the forecast counts what reached the shelf"
    );
    assert_eq!(out.cost, [200, 0, 300, 501]);
    let both_full = release(case, |job| {
        let holder = warehouse_holder(0);
        job.cargo.add_with_basis(holder, WHEAT, 30, Some(book(0)));
        job.warehouse = CargoCapacity {
            max_weight: 30,
            max_size: i64::MAX,
        };
        let units = job.markets.consign_room(0);
        assert!(job.markets.consign_owned(0, Account::Households(0), units));
    });
    assert_eq!((both_full.due, both_full.shelf), (100, 0));
}

/// The seed store takes what it has room for; the rest of the week's release is sold.
#[test]
fn the_seed_store_takes_its_part_of_a_release() {
    let case = AidCase {
        input: Some(WHEAT),
        ..FARM
    };
    let out = release(case, |job| {
        job.store.take(0, WHEAT, 1);
    });
    assert_eq!((out.seed, out.shelf, out.due), (8, 42, 50));
    assert_eq!((out.counted, out.cost), (42, [420, 80, 0, 501]));
    let first_week = AidCase {
        season: Some(SeasonNow {
            length: 40,
            weeks_done: 6,
            ..MID_SEASON
        }),
        ..case
    };
    let out = release(first_week, |job| {
        job.store.take(0, WHEAT, 1);
    });
    assert!(
        out.seed > 0 && out.shelf == 0 && out.counted == 0,
        "{out:?}"
    );
}

/// A whole week: the crop afterwards, the units paid as work, and the week.
fn week(case: AidCase) -> (Vec<CropLine>, i64, AidWeek) {
    let mut grown = (Vec::new(), 0);
    let run = run_aid_job(case, |job| {
        *job.harvests.crops = harvest();
        job.execute();
        grown = (job.harvests.crops.lines(0).to_vec(), job.facility_handed[0]);
    });
    (grown.0, grown.1, run.week)
}

#[test]
fn a_farm_releases_and_grows_in_the_same_week() {
    let (crop, worked, week) = week(FARM);
    assert_eq!((crop[0].target, crop[0].taken), (100, 50));
    assert_eq!(week.made, [50, 0], "only the release reaches the market");
    assert_eq!((crop[0].growing, worked), (100, 100));
}

#[test]
fn a_full_market_does_not_stop_the_growth() {
    let mut growing = 0;
    run_aid_job(FARM, |job| {
        let units = job.markets.consign_room(0);
        assert!(job.markets.consign_owned(0, Account::Households(0), units));
        job.execute();
        growing = job.harvests.crops.lines(0)[0].growing;
    });
    assert_eq!(growing, 100);
}

#[test]
fn an_unaided_week_grows_less() {
    let aided = AidCase {
        kind: 1,
        up: false,
        ..FARM
    };
    let unaided = AidCase {
        aid_stock: 0,
        ..aided
    };
    assert_eq!(week(aided).0[0].growing, 100);
    assert_eq!(week(unaided).0[0].growing, 70);
}

#[test]
fn a_farm_without_seed_still_brings_its_harvest_in() {
    let case = AidCase {
        input: Some(5),
        ..FARM
    };
    let mut seen = (0, 0);
    run_aid_job(case, |job| {
        *job.harvests.crops = harvest();
        job.store.take(0, 5, 1);
        job.execute();
        let line = job.harvests.crops.lines(0)[0];
        seen = (line.growing, line.taken);
    });
    assert_eq!(seen, (0, 50));
}

/// A farm sold with its crop standing: the week of the new owner joins what the first one grew.
#[test]
fn a_sold_farms_crop_is_the_new_owners() {
    let first = InventoryBasis {
        book: 500,
        group: Some((1, 300)),
        tax: None,
    }
    .with_tax(1, 7);
    let sold_to = |group: &'static [i32]| {
        let mut cost = InventoryBasis::FREE;
        run_aid_job(FARM, |job| {
            job.harvests.crops.grow(0, WHEAT, 100, Some(first));
            job.harvests.crops.begin(0, 0, 1000);
            job.harvests.crops.grow(0, WHEAT, 100, Some(first));
            job.facility_group = group;
            job.facility_base_wage = &[40];
            job.execute();
            cost = job.harvests.crops.lines(0)[0].growing_cost;
        });
        cost
    };
    let company = sold_to(&[2]);
    assert!(company.book > 500, "the week cost something");
    assert_eq!(
        (company.group, company.tax),
        (Some((2, company.book)), None)
    );
    let player = sold_to(&[-1]);
    assert_eq!((player.group, player.tax), (None, None));
    assert_eq!(player.book, company.book);
}

/// The idle log counts what grew, the production accounts what was brought in: each unit once.
#[test]
fn a_release_is_output_but_no_run() {
    let brought_in = Observation::goods(ProductionClass::FacilityListOutput, WHEAT, 50, Some(500));
    let logged = |case: AidCase, seed_out: bool| {
        let (mut idle, mut events) = ((0, 0), Vec::new());
        run_aid_job(case, |job| {
            *job.harvests.crops = harvest();
            if seed_out {
                job.store.take(0, 5, 1);
            }
            job.execute_observed(|_| true, |_, _| false, |_, event| events.push(event));
            idle = (job.idle.outcome[0], job.idle.made[0]);
        });
        events.retain(|event| event.class == ProductionClass::FacilityListOutput);
        assert_eq!(events, [brought_in]);
        idle
    };
    assert_eq!(logged(FARM, false), (Outcome::Ran as u8, 100));
    let unsown = AidCase {
        input: Some(5),
        ..FARM
    };
    assert_eq!(logged(unsown, true), (Outcome::MissingInput as u8, 0));
}
