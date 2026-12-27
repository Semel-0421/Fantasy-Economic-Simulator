use crate::common;

use common::price_gap::allowed_gap;

#[test]
fn allowed_gap_counts_trip_upkeep_per_unit() {
    assert_eq!(
        allowed_gap(3.0, 2.0, 50.0, 150.0, 100.0, 0.25, 40.0),
        3.0 + 2.0 + 2.0 + 10.0
    );
    assert_eq!(
        allowed_gap(3.0, 2.0, 50.0, 0.0, 100.0, 0.25, 40.0),
        3.0 + 2.0 + 0.5 + 10.0
    );
}
