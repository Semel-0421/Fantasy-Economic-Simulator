//! Physical metal conservation (Y5).
use crate::common::{
    assert_conserved, build_sample, coinage::assert_metal_identity, metals::assert_physical_balance,
};
use fes_core::QualityGrade;
use fes_sim::agents::{cargo::PLAYER_CART, player::PlayerState, CargoTable};
use fes_sim::commands::travel::{trade_licenses_needed, Travel};
use fes_sim::economy::{
    coinage::{ARGEN, SOLITH},
    metal_flows::MetalFlows,
    treasure::{keep, Holder, Treasure},
};
use fes_sim::scenario::{PendingRaid, ScenarioRules};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::{Command, Simulation};

#[test]
fn lost_cargo_is_counted_once() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let good = ctx
        .services
        .database
        .try_get_good("solith", QualityGrade::High)
        .unwrap()
        .0;
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let route = (0..routes.count())
        .find(|&r| !routes.is_trail(r) && trade_licenses_needed(nodes, routes, r).next().is_none())
        .unwrap();
    let trip = Travel {
        destination: routes.to[route],
        way: None,
        guards: false,
        insurance: false,
    };
    let raid = PendingRaid {
        from: routes.from[route],
        to: trip.destination,
        loss_permille: 200,
    };
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = raid.from;
    player.coins.fill(1_000_000);
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 10);
    ctx.world.get_mut::<MetalFlows>().start[SOLITH] += 18_000;
    ctx.services
        .add(ScenarioRules {
            pending_raids: vec![raid],
            ..Default::default()
        })
        .unwrap();
    crate::common::metals::set_turn(&mut sim, 52);
    assert_physical_balance(&sim, "before departure");
    let before = sim.world().get::<MetalFlows>().other_out[SOLITH];
    trip.apply(sim.context_mut());
    assert!(sim.world().get::<PlayerState>().is_travelling());
    assert_eq!(
        sim.world()
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, good),
        8
    );
    assert_eq!(
        sim.world().get::<MetalFlows>().other_out[SOLITH] - before,
        3_600
    );
    assert_physical_balance(&sim, "new year in transit");
}

fn run_with_reload(weeks: i32) {
    let mut sim = build_sample(&[]);
    let db = &sim.context().services.database;
    let plate = db.try_get_good("argen_plate", QualityGrade::Mid).unwrap().0;
    let world = &mut sim.context_mut().world;
    keep(world, Holder::Crown(0), plate, 30);
    world.get_mut::<MetalFlows>().start[ARGEN] += 60_000;
    assert_physical_balance(&sim, "opening");
    for week in 1..=weeks {
        let report = sim.step().expect("step");
        let what = format!("turn {}", report.turn);
        assert_conserved(&sim, &what);
        if week == weeks / 2 {
            let services = &sim.context().services;
            let loaded = Simulation::load(
                (*services.database).clone(),
                (*services.map).clone(),
                &sim.save(),
            )
            .expect("load");
            assert_eq!(
                sim.world().get::<MetalFlows>(),
                loaded.world().get::<MetalFlows>()
            );
            assert_eq!(
                sim.world().get::<Treasure>(),
                loaded.world().get::<Treasure>()
            );
            sim = loaded;
        }
        if report.turn % 52 == 0 {
            assert_metal_identity(&sim, &what);
        }
        if weeks == 52 || report.turn % 52 == 0 {
            assert_physical_balance(&sim, &what);
        }
    }
    let t = sim.world().get::<Treasure>();
    let kept = t.crown[t.items.binary_search(&plate).unwrap()];
    assert!(kept >= 30, "nothing wears: {kept}");
}

#[test]
fn physical_balance_through_new_year() {
    run_with_reload(52);
}

#[test]
#[ignore = "long gate: 10 years"]
fn treasure_is_saved_and_loaded_and_identities_hold() {
    run_with_reload(520);
}
