//! Merchant plan Task 2: with `merchants.era_start_vehicle` on, a group starts on the best
//! vehicle the era has loaded, so a wagon class in era 1 starts on a cart.
use crate::common;

use common::build_sample;
use fes_sim::agents::merchant_vehicles::{vehicle_good, CART, WAGON};
use fes_sim::agents::AgentTable;
use fes_sim::Simulation;

fn count(sim: &Simulation, vehicle: u8) -> usize {
    let a = sim.world().get::<AgentTable>();
    (0..a.count()).filter(|&i| a.vehicle[i] == vehicle).count()
}

#[test]
fn wagon_class_starts_on_a_cart_when_wagons_are_not_loaded() {
    let base = build_sample(&[]);
    let db = &base.context().services.database;
    assert!(
        vehicle_good(db, WAGON).is_none(),
        "the sample era must lack wagons"
    );
    assert!(
        vehicle_good(db, CART).is_some(),
        "the sample era must have carts"
    );
    let wagons = count(&base, WAGON);
    assert!(
        wagons > 0,
        "the sample config must start some class on a wagon"
    );

    let clamped = build_sample(&["merchants.era_start_vehicle,1"]);
    assert_eq!(count(&clamped, WAGON), 0);
    assert_eq!(count(&clamped, CART), count(&base, CART) + wagons);
}

#[test]
fn key_off_keeps_the_configured_vehicle() {
    let a = build_sample(&[]);
    let b = build_sample(&["merchants.era_start_vehicle,0"]);
    let (x, y) = (a.world().get::<AgentTable>(), b.world().get::<AgentTable>());
    assert_eq!(x.vehicle, y.vehicle);
}
