//! Spoilage through the public pricing system and whole turns.
use crate::common;

use common::{assert_conserved, build_sample, build_unspoiled};
use fes_sim::agents::InputStore;
use fes_sim::economy::{MarketStore, PricingSystem};
use fes_sim::stats::Account;
use fes_sim::{Simulation, System};

/// The first cell whose good is perishable (or never spoils).
fn cell_of(sim: &Simulation, perishable: bool) -> usize {
    let goods = &sim.context().services.database.goods;
    let m = sim.world().get::<MarketStore>();
    m.cell_good
        .iter()
        .position(|&g| match goods[g as usize].traits.spoil_permille {
            0 => !perishable,
            rate => perishable && rate > 5,
        })
        .expect("a cell")
}

/// One pricing pass over a glut nobody buys, with and without spoilage: units of `owners` kept.
fn kept(perishable: bool, owners: &[(Account, i32)]) -> [Vec<i32>; 2] {
    let cell = cell_of(&build_sample(&[]), perishable);
    [build_unspoiled(&[]), build_sample(&[])].map(|mut sim| {
        let m = sim.context_mut().world.get_mut::<MarketStore>();
        m.good_base_demand.fill(0);
        m.demand.fill(0);
        common::set_owner_offer(m, cell, owners[0].0, owners[0].1);
        for &(owner, units) in &owners[1..] {
            assert!(m.consign_owned(cell, owner, units));
        }
        PricingSystem::default()
            .execute(sim.context_mut())
            .expect("pricing");
        let m = sim.world().get::<MarketStore>();
        owners.iter().map(|o| m.owned_by(cell, o.0)).collect()
    })
}

#[test]
fn a_perishable_loses_its_rate_from_every_owner() {
    let owners = [
        (Account::Facility(0), 60_000),
        (Account::Facility(1), 40_000),
    ];
    let [whole, spoiled] = kept(true, &owners);
    let lost: Vec<i32> = whole.iter().zip(&spoiled).map(|(a, b)| a - b).collect();
    assert!(lost.iter().all(|&units| units > 0));
    // Shares follow the stock to within one unit.
    let (a, b) = (i64::from(lost[0]), i64::from(lost[1]));
    let (x, y) = (i64::from(whole[0]), i64::from(whole[1]));
    assert!((a * y - b * x).abs() <= x + y);
}

#[test]
fn a_good_without_a_rate_keeps_every_unit() {
    let [whole, spoiled] = kept(false, &[(Account::Facility(0), 10_000)]);
    assert_eq!(whole, spoiled);
}

#[test]
fn spoilage_moves_no_coins() {
    let mut sim = build_sample(&[]);
    let cell = cell_of(&sim, true);
    let good = sim.world().get::<MarketStore>().cell_good[cell];
    let world = &mut sim.context_mut().world;
    let m = world.get_mut::<MarketStore>();
    common::set_owner_offer(m, cell, Account::Facility(0), 10_000);
    let store = world.get_mut::<InputStore>();
    store.set_cap(0, good, 10_000);
    store.add(0, good, 10_000);
    for t in 0..10 {
        sim.step().expect("step");
        assert_conserved(&sim, &format!("spoilage, turn {t}"));
    }
    assert!(sim.world().get::<InputStore>().held(0, good) < 10_000);
}
