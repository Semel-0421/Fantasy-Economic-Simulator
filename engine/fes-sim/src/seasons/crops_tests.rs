use super::crops::{SeasonNow, StandingCrops};
use crate::economy::markets::{InventoryBasis, LotTax};
use crate::world::Component;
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
    let mut loaded = StandingCrops::default();
    loaded.read(&mut DotNetReader::new(bytes), 1)?;
    Ok(loaded)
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
