use super::*;
use crate::{Simulation, SimulationBuilder};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};

/// A world and an NPC facility with unsold goods that is free to close.
fn scene(storage_permille: i32) -> (Simulation, usize) {
    let source = FileDataSource::new(fes_core::testing::free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_storage_permille_per_week = storage_permille;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    for _ in 0..3 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let f = (0..ctx.world.get::<FacilityTable>().count())
        .find(|&f| {
            ctx.world.get::<FacilityTable>().group[f] >= 0
                && can_close(&ctx.world, nodes, f)
                && ctx
                    .world
                    .get::<MarketStore>()
                    .has_title(Account::Facility(f as i32))
        })
        .unwrap();
    (sim, f)
}

fn close(sim: &mut Simulation, f: usize) {
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let nodes = ctx.services.get::<NodeTable>();
    close_facility(&mut ctx.world, &mut ctx.events, nodes, turn, f);
}

fn is_free(sim: &Simulation, f: usize) -> bool {
    let ctx = sim.context();
    can_close(&ctx.world, ctx.services.get::<NodeTable>(), f)
}

#[test]
fn storage_fees_follow_the_goods_to_the_owner() {
    let (mut sim, f) = scene(100);
    let (row, heir) = (Account::Facility(f as i32), heir_of(sim.world(), f));
    let owed = |sim: &Simulation, payer| {
        let markets = sim.world().get::<MarketStore>();
        let claims = markets.storage_claims();
        claims.filter(|c| c.1 == payer).map(|c| c.3).sum::<i64>()
    };
    let (own, inherited) = (owed(&sim, row), owed(&sim, heir));
    assert!(own > 0);

    close(&mut sim, f);

    assert_eq!(owed(&sim, row), 0);
    assert_eq!(owed(&sim, heir), own + inherited);
}

#[test]
fn a_pledged_lot_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let (cell, lot) = markets.lots_owned_by(row, None).next().unwrap();
    assert!(markets.pledge(cell, row, lot.units, u64::MAX));
    assert!(!is_free(&sim, f));
}

#[test]
fn goods_in_its_own_warehouse_go_on_sale_for_the_owner() {
    let (mut sim, f) = scene(0);
    let (row, heir) = (Account::Facility(f as i32), heir_of(sim.world(), f));
    let world = &mut sim.context_mut().world;
    let cell = world
        .get::<MarketStore>()
        .lots_owned_by(row, None)
        .next()
        .unwrap()
        .0;
    let good = world.get::<MarketStore>().cell_good[cell];
    let holder = warehouse_holder(f as i32);
    world.get_mut::<CargoTable>().change(holder, good, 4);
    assert!(is_free(&sim, f));

    close(&mut sim, f);

    let world = sim.world();
    assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 0);
    let mut listed = world.get::<MarketStore>().lots_owned_by(heir, None);
    assert!(listed.any(|(_, lot)| lot.units == 4));
}
