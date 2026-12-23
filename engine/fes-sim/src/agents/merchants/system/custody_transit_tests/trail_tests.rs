//! Hired carriage over a trail: the load arrives whole and the shipper owes no toll.
use super::*;
use crate::world::NodeTolls;
use fes_core::RouteTerrain;

/// `(delivered units, shipper tolls posted, tolls still owed)` of ten units on the rig's first lane.
fn carried(detail: SimDetail, terrain: RouteTerrain) -> (i32, usize, usize) {
    let mut rig = DispatchRig::new();
    let (origin, destination) = (rig.origin, rig.destinations[0].0);
    let ctx = rig.sim.context_mut();
    ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
    ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(Fx::from_ratio(1, 2).raw());
    tolls.specialty_surcharge.fill(0);
    let routes = ctx.services.get_mut::<RouteTable>();
    let lane = crate::commands::travel::find_route(routes, origin, destination);
    routes.terrain[lane as usize] = terrain as u8;
    let id = rig.sign(0, 10, 50);
    for turn in 0..=3 {
        rig.run(turn);
    }
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let posted = world
        .journal
        .records()
        .iter()
        .filter(|r| r.kind == TransferKind::ShipperToll)
        .count();
    (
        table.intermediation.carriage[&id].delivered_units,
        posted,
        table.carriage_progress[&id].toll_arrears.len(),
    )
}

#[test]
fn hired_carriage_pays_no_toll_by_trail() {
    for detail in [SimDetail::Detailed, SimDetail::Aggregate] {
        let road = carried(detail, RouteTerrain::Road);
        assert_eq!(road.0, 10, "{detail:?}");
        assert!(road.1 + road.2 > 0, "{detail:?}");
        assert_eq!(
            carried(detail, RouteTerrain::Trail),
            (10, 0, 0),
            "{detail:?}"
        );
    }
}
