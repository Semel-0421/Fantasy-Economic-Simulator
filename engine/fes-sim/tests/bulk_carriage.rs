//! DEC-139: a bigger vehicle pays less per unit of carriage. The fee arithmetic is tested next to
//! the job (`agents/merchants/system/carriage_tests.rs`); here the whole economy runs on wagons.
use crate::common;

use common::{assert_conserved, build, sample_config};

#[test]
fn money_is_conserved_with_wagons() {
    let mut sim = build(
        &sample_config(&[
            "merchants.class0.vehicle,2",
            "merchants.class1.vehicle,2",
            "merchants.class2.vehicle,2",
            "merchants.class3.vehicle,2",
        ]),
        7,
    );
    for t in 0..26 {
        sim.step().expect("step");
        assert_conserved(&sim, &format!("wagons, turn {t}"));
    }
}
