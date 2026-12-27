use super::BestTrip;
use crate::agents::intermediation::expected_profit::ExpectedProfit;
use crate::agents::intermediation::tax::TaxAmount;

fn coins(n: i64) -> ExpectedProfit {
    let revenue = TaxAmount::from_coins(n);
    super::super::expected_profit(
        super::super::ProfitForecast {
            revenue,
            ..Default::default()
        },
        0,
        ExpectedProfit::ZERO,
    )
}

fn trip(at: usize, receipt: i64) -> BestTrip<&'static str> {
    BestTrip {
        receipt: coins(receipt),
        at,
        trip: ["first", "second", "third"][at],
    }
}

/// Net of its own home sale: 9 units bring 90, 5 units bring 40.
fn best(trips: &[(i32, BestTrip<&'static str>)]) -> Option<(ExpectedProfit, &'static str)> {
    let local = |units| coins(if units == 9 { 90 } else { 40 });
    let trips = trips.iter().map(|(units, best)| (*units, best));
    BestTrip::first_of(trips, local).map(|(gain, trip)| (gain, *trip))
}

#[test]
fn the_best_load_is_judged_net_of_its_own_home_sale() {
    let loads = [(9, trip(0, 100)), (5, trip(1, 60))];
    assert_eq!(best(&loads), Some((coins(20), "second")));
}

#[test]
fn an_equal_gain_goes_to_the_earlier_destination_whatever_the_load() {
    let loads = [(9, trip(2, 110)), (5, trip(1, 60))];
    assert_eq!(best(&loads), Some((coins(20), "second")));
    let loads = [(5, trip(2, 60)), (9, trip(0, 110))];
    assert_eq!(best(&loads), Some((coins(20), "first")));
}

#[test]
fn an_equal_receipt_of_one_load_keeps_the_earlier_destination() {
    let mut known = trip(0, 50);
    known.keep_better(trip(1, 50));
    assert_eq!(known.trip, "first");
    known.keep_better(trip(2, 51));
    assert_eq!(known.trip, "third");
}

#[test]
fn a_row_without_loads_has_no_best_trip() {
    assert_eq!(best(&[]), None);
}
