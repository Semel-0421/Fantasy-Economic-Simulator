use super::crops::{Closing, SeasonNow, StandingCrops};
use crate::agents::facilities::{FacilityTable, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use crate::economy::markets::{InventoryBasis, LotTax};
use crate::stats::set_facility_group;
use crate::world::Component;
use crate::WorldState;
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::Fx;

const GRAIN: i32 = 1;
const PRODUCE: i32 = 5;

fn book(book: i64) -> InventoryBasis {
    InventoryBasis {
        book,
        ..InventoryBasis::FREE
    }
}

fn season(weeks_done: i32) -> SeasonNow {
    SeasonNow {
        harvest: 3,
        yield_permille: 1000,
        length: 6,
        weeks_done,
    }
}

fn grown(units: i64, cost: InventoryBasis, yield_permille: i32) -> StandingCrops {
    let mut crops = StandingCrops::default();
    crops.grow(0, GRAIN, units, Some(cost));
    crops.begin(0, 3, yield_permille);
    crops
}

fn due(crops: &StandingCrops, weeks_done: i32) -> i64 {
    crops
        .due(0, season(weeks_done))
        .iter()
        .map(|&(_, units)| units)
        .sum()
}

/// Every week's units and the cost that went with them.
fn bring_in(crops: &mut StandingCrops) -> Vec<(i64, InventoryBasis)> {
    (1..=6)
        .map(|week| {
            let units = due(crops, week);
            (units, crops.take(0, GRAIN, units).unwrap())
        })
        .collect()
}

#[test]
fn the_target_is_fixed_on_the_total() {
    let mut crops = StandingCrops::default();
    for _ in 0..52 {
        crops.grow(0, GRAIN, 1, None);
    }
    crops.begin(0, 3, 900);
    assert_eq!(crops.lines(0)[0].target, 46);
}

#[test]
fn a_crop_that_grew_yields_at_least_one() {
    assert_eq!(grown(1, InventoryBasis::FREE, 810).lines(0)[0].target, 1);
    let bare = grown(0, InventoryBasis::FREE, 810);
    assert!(bare.lines(0).is_empty() && due(&bare, 6) == 0);
}

#[test]
fn releases_sum_to_the_target_and_the_cost() {
    let weeks = bring_in(&mut grown(100, book(1003), 1210));
    let units: Vec<i64> = weeks.iter().map(|w| w.0).collect();
    let costs: Vec<i64> = weeks.iter().map(|w| w.1.book).collect();
    assert_eq!(units, [10, 20, 30, 30, 20, 11]);
    assert_eq!(costs, [82, 165, 249, 249, 166, 92]);
    assert_eq!(costs.iter().sum::<i64>(), 1003);
}

#[test]
fn each_cost_channel_closes_on_its_own() {
    let raw = 5 * i128::from(Fx::ONE_RAW) + 1;
    let cost = InventoryBasis {
        book: 1003,
        group: Some((4, 700)),
        tax: Some(LotTax { group: 4, raw }),
    };
    let weeks = bring_in(&mut grown(100, cost, 1210));
    let sum = |of: &dyn Fn(InventoryBasis) -> i128| weeks.iter().map(|w| of(w.1)).sum::<i128>();
    assert_eq!(sum(&|c| c.book.into()), 1003);
    assert_eq!(sum(&|c| c.group.unwrap().1.into()), 700);
    assert_eq!(sum(&|c| c.tax.unwrap().raw), raw);
}

/// The lead's R-b: no crop line loses a cost it has, and a tax cost is kept without a book cost.
#[test]
fn a_run_of_unknown_cost_leaves_the_known_cost_alone() {
    let tax = InventoryBasis::tax_only(4, 90);
    let mut crops = StandingCrops::default();
    crops.grow(0, GRAIN, 10, Some(book(50)));
    crops.grow(0, GRAIN, 10, None);
    crops.grow(0, GRAIN, 10, Some(tax));
    let line = crops.lines(0)[0];
    assert_eq!(line.growing, 30);
    assert_eq!(line.growing_cost.book, 50);
    // What has a book cost only is deducted at it.
    let raw = 50 * i128::from(Fx::ONE_RAW) + 90;
    assert_eq!(line.growing_cost.tax, Some(LotTax { group: 4, raw }));
}

#[test]
fn what_is_not_taken_stays_due() {
    let mut crops = grown(100, book(100), 1210);
    crops.take(0, GRAIN, 60);
    assert_eq!(due(&crops, 6), 61);
}

#[test]
fn the_rest_joins_the_next_harvest() {
    let mut crops = grown(100, book(1003), 1210);
    let taken = crops.take(0, GRAIN, 60).unwrap();
    crops.grow(0, GRAIN, 100, Some(book(900)));
    crops.begin(0, 4, 1000);
    let line = crops.lines(0)[0];
    assert_eq!((line.target, line.taken, line.growing), (161, 0, 0));
    assert_eq!(line.cost.book, 1003 - taken.book + 900);
}

#[test]
fn begin_twice_is_once() {
    let mut crops = grown(100, book(10), 1000);
    crops.grow(0, GRAIN, 7, None);
    let before = crops.clone();
    crops.begin(0, 3, 1000);
    assert_eq!(crops, before);
}

#[test]
fn two_goods_of_one_facility_keep_their_own_lines() {
    let mut crops = StandingCrops::default();
    crops.grow(0, PRODUCE, 40, Some(book(7)));
    crops.grow(0, GRAIN, 60, Some(book(9)));
    crops.begin(0, 3, 1000);
    crops.take(0, GRAIN, 60);
    let [line] = crops.lines(0) else {
        panic!("one line is left");
    };
    assert_eq!((line.good, line.target, line.cost.book), (PRODUCE, 40, 7));
    assert!(crops.is_standing(0));
    crops.take(0, PRODUCE, 40);
    assert!(!crops.is_standing(0));
}

fn saved(crops: &StandingCrops) -> Vec<u8> {
    let mut w = DotNetWriter::new(Vec::new());
    crops.write(&mut w);
    w.into_inner()
}

fn load(bytes: &[u8]) -> Result<StandingCrops, fes_core::io::IoError> {
    load_version(bytes, 2)
}

fn load_version(bytes: &[u8], version: i32) -> Result<StandingCrops, fes_core::io::IoError> {
    let mut loaded = StandingCrops::default();
    loaded.read(&mut DotNetReader::new(bytes), version)?;
    Ok(loaded)
}

#[test]
fn a_save_from_before_closings_loads_with_none_due() {
    let mut crops = grown(10, book(5), 1000);
    let bytes = saved(&crops);
    let old = &bytes[..bytes.len() - 4];
    assert_eq!(load_version(old, 1).unwrap(), crops);
    crops.set_closing(0, Closing::AtYearEnd);
    let mut bytes = saved(&crops);
    assert_eq!(load(&bytes).unwrap(), crops);
    *bytes.last_mut().unwrap() = 1;
    assert!(load(&bytes).is_err(), "no such state");
}

#[test]
fn a_crop_survives_save_and_load() {
    let raw = i128::from(i64::MAX) * 3;
    let mut crops = StandingCrops::default();
    crops.grow(2, GRAIN, 100, Some(book(1003)));
    crops.grow(2, PRODUCE, 7, Some(InventoryBasis::tax_only(4, raw)));
    crops.begin(2, 3, 1210);
    crops.take(2, GRAIN, 60);
    crops.grow(2, GRAIN, 5, Some(book(3)));
    assert_eq!(load(&saved(&crops)).unwrap(), crops);
}

#[test]
fn a_save_that_took_more_than_the_harvest_is_refused() {
    let mut crops = grown(10, book(5), 1000);
    crops.take(0, GRAIN, 4);
    let mut bytes = saved(&crops);
    // facility count, harvest flag, harvest, line count, good, growing, target; then taken.
    let taken = 4 * 5 + 8 * 2;
    assert_eq!(bytes[taken], 4);
    bytes[taken] = 11;
    assert!(load(&bytes).is_err());
}

/// `book` coins known to company `group`, which holds `carried` of them, at `tax` coins of tax cost.
fn owned(group: i32, book: i64, carried: i64, tax: Option<i64>) -> InventoryBasis {
    let raw = |coins: i64| i128::from(coins) * i128::from(Fx::ONE_RAW);
    InventoryBasis {
        book,
        group: Some((group, carried)),
        tax: tax.map(|coins| LotTax {
            group,
            raw: raw(coins),
        }),
    }
}

#[test]
fn a_new_owner_takes_the_crop_over_at_book_cost() {
    let first = owned(1, 100, 70, Some(40));
    let cases = [
        (owned(2, 30, 20, None), owned(2, 130, 120, None)),
        (owned(2, 30, 20, Some(10)), owned(2, 130, 120, Some(110))),
        // A player without a company.
        (book(30), book(130)),
        // The first owner itself, which has left company tax.
        (owned(1, 30, 20, None), owned(1, 130, 90, Some(60))),
    ];
    for (new, expected) in cases {
        let mut crops = StandingCrops::default();
        crops.grow(0, GRAIN, 10, Some(first));
        crops.grow(0, GRAIN, 10, Some(new));
        assert_eq!(crops.lines(0)[0].growing_cost, expected, "one season");
        let mut crops = grown(10, first, 1000);
        crops.grow(0, GRAIN, 10, Some(new));
        crops.begin(0, 4, 1000);
        assert_eq!(crops.lines(0)[0].cost, expected, "two harvests");
    }
}

/// What the new owner grows at no cost joins a crop that names no earlier owner.
#[test]
fn a_sold_facility_keeps_only_the_book_cost_of_its_crop() {
    let first = owned(1, 100, 70, Some(40));
    for buyer in [2, -1] {
        let mut world = WorldState::new();
        let mut facilities = FacilityTable::default();
        let mut crops = StandingCrops::default();
        for f in 0..2 {
            let id = facilities.add(NewFacility {
                node: 0,
                def_index: 0,
                owner: OWNER_NPC,
                mode: MODE_AUTOMATED,
                level: 1,
                efficiency: Fx::ONE,
                cash: 0,
                method: 1,
                method_turn: -1,
            });
            facilities.group[id] = 1;
            crops.grow(f, GRAIN, 10, Some(first));
            crops.begin(f, 3, 1000);
            crops.grow(f, GRAIN, 10, Some(first));
            crops.set_closing(f, Closing::AfterHarvest);
        }
        world.add(facilities).unwrap();
        world.add(crops).unwrap();
        set_facility_group(&mut world, 0, buyer);
        set_facility_group(&mut world, 1, 1);
        let crops = world.get_mut::<StandingCrops>();
        assert!(!crops.is_closing(0) && crops.is_closing(1));
        crops.grow(0, GRAIN, 10, None);
        let costs = |f: usize| [crops.lines(f)[0].growing_cost, crops.lines(f)[0].cost];
        assert_eq!(costs(0), [book(100); 2], "sold to {buyer}");
        assert_eq!(costs(1), [first; 2], "not sold");
    }
}

/// A saved line, field by field: good, growing, target, taken and the two costs.
type Row = (i32, [i64; 3], [InventoryBasis; 2]);

fn section(harvest: (i32, i32), rows: &[Row]) -> Vec<u8> {
    let mut w = DotNetWriter::new(Vec::new());
    for head in [1, harvest.0, harvest.1, rows.len() as i32] {
        w.write_i32(head).unwrap();
    }
    for (good, units, costs) in rows {
        w.write_i32(*good).unwrap();
        for units in units {
            w.write_i64(*units).unwrap();
        }
        for cost in costs {
            InventoryBasis::write(Some(*cost), &mut w);
        }
    }
    w.write_i32(Closing::NotDue as i32).unwrap();
    w.into_inner()
}

#[test]
fn a_save_the_engine_cannot_write_is_refused() {
    let free = InventoryBasis::FREE;
    let row = |units, costs| (GRAIN, units, costs);
    let most = super::crops::MOST_UNITS;
    let begun = (1, 3);
    for good in [
        section((0, 0), &[row([5, 0, 0], [book(3), free])]),
        section(begun, &[row([0, 9, 4], [free, book(3)])]),
        section(begun, &[row([most, most, 0], [free, free])]),
    ] {
        assert!(load(&good).is_ok());
    }
    let bad = [
        ("good", section(begun, &[(-1, [5, 0, 0], [free, free])])),
        ("flag", section((2, 3), &[])),
        ("harvest", section((0, 3), &[])),
        ("empty", section(begun, &[row([0, 0, 0], [free, free])])),
        ("finished", section(begun, &[row([5, 9, 9], [free, free])])),
        (
            "its cost",
            section(begun, &[row([5, 0, 0], [free, book(3)])]),
        ),
        (
            "no growth",
            section(begun, &[row([0, 9, 0], [book(3), free])]),
        ),
        (
            "growing",
            section(begun, &[row([most + 1, 0, 0], [free, free])]),
        ),
        (
            "target",
            section(begun, &[row([0, most + 1, 0], [free, free])]),
        ),
    ];
    for (what, bytes) in bad {
        assert!(load(&bytes).is_err(), "{what}");
    }
}

/// Every step the engine takes leaves a crop that its own save reads back.
#[test]
fn every_state_of_a_crop_loads() {
    let mut crops = StandingCrops::default();
    let same = |crops: &StandingCrops| assert_eq!(&load(&saved(crops)).unwrap(), crops);
    for harvest in 0..4 {
        crops.grow(0, GRAIN, 61, (harvest % 2 == 0).then_some(book(900)));
        same(&crops);
        crops.begin(0, harvest, 1210);
        same(&crops);
        for week in 1..=6 {
            let units = due(&crops, week);
            crops.take(0, GRAIN, units / (1 + i64::from(harvest) % 3));
            same(&crops);
            crops.grow(0, GRAIN, 1, Some(book(7)));
            same(&crops);
        }
    }
}

#[test]
fn the_largest_crop_is_counted_without_overflow() {
    let most = super::crops::MOST_UNITS;
    let mut crops = StandingCrops::default();
    crops.grow(0, GRAIN, most, None);
    crops.begin(0, 3, 1210);
    assert_eq!(crops.lines(0)[0].target, most);
    crops.grow(0, GRAIN, most, None);
    crops.grow(0, GRAIN, 1, None);
    assert_eq!(crops.lines(0)[0].growing, most);
    assert_eq!(load(&saved(&crops)).unwrap(), crops);
    crops.begin(0, 4, 1000);
    assert_eq!(crops.lines(0)[0].target, most);
    assert_eq!(load(&saved(&crops)).unwrap(), crops);
    assert_eq!(
        super::calendar::released(most, 40, 39),
        (i128::from(most) * 419 / 420) as i64
    );
}
