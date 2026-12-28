//! Who needs machines, and what a founder pays for those of a later method.
use super::*;
use crate::agents::production::first_costs::FirstCosts;
use crate::agents::production::seed::tests::{clear_shelves, offer};
use crate::agents::production::seed::SeedSite;
use crate::agents::FacilityTable;
use crate::economy::mining_rights::Founder;
use crate::economy::MarketStore;
use crate::testing::eras::four_eras;
use crate::Simulation;
use fes_core::QualityGrade;

fn def_of<'d>(db: &'d GameDatabase, key: &str) -> &'d FacilityDef {
    let def = db.facilities.iter().find(|def| def.key == key);
    def.expect("a type")
}

#[test]
fn only_a_later_method_of_an_older_type_needs_machines() {
    let sim = four_eras();
    let db = &sim.context().services.database;
    let needed = |key: &str, (from, to): (Option<u8>, u8), level: i32| {
        let def = def_of(db, key);
        Machines::needed(db, def, def.method(to), from, level)
    };
    let machines = |key: &str, units: i64| {
        let good = db.try_get_good(key, QualityGrade::Mid).expect("a good");
        Some(Machines { good, units })
    };
    assert_eq!(needed("bakery", (Some(1), 2), 1), machines("mill_gear", 26));
    assert_eq!(needed("bakery", (Some(1), 2), 3), machines("mill_gear", 78));
    assert_eq!(
        needed("bakery", (Some(1), 3), 1),
        machines("rune_gears", 26)
    );
    assert_eq!(needed("bakery", (None, 2), 1), machines("mill_gear", 26));
    assert_eq!(needed("bakery", (None, 1), 1), None, "its first method");
    assert_eq!(needed("bakery", (Some(3), 2), 1), None, "a way back");
    assert_eq!(needed("toolsmith", (Some(1), 2), 1), None, "the maker");
    let later = db.facilities.iter().find(|def| def.methods[0].era == 2);
    let later = &later.expect("a type of era 2").key;
    assert_eq!(needed(later, (None, 2), 1), None, "new in this era");
}

/// A bakery alone with 26 gears, and what its founder is asked for a method.
fn bakery() -> (Simulation, usize, usize) {
    let mut sim = four_eras();
    let db = sim.context().services.database.clone();
    let ctx = sim.context_mut();
    let table = ctx.world.get::<FacilityTable>();
    let is_bakery = |&f: &usize| table.def_index[f] == def_of(&db, "bakery").index;
    let f = (0..table.count()).find(is_bakery).expect("a bakery");
    let node = table.node[f];
    let gear = db.machine_need(2).expect("a machine").0;
    for &grade in QualityGrade::ALL {
        clear_shelves(ctx, GoodId::from(gear.base_index(), grade).0);
    }
    let nodes = ctx.services.get();
    let markets = ctx.world.get::<MarketStore>();
    let near = crate::agents::production::lines::find_nearest_market(nodes, markets, node, gear.0);
    let (at, cell) = near.expect("a market");
    offer(ctx, at as i32, cell, 26);
    (sim, f, cell)
}

#[test]
fn a_founder_buys_the_machines_of_a_later_method() {
    let (mut sim, f, cell) = bakery();
    let db = sim.context().services.database.clone();
    let ctx = sim.context_mut();
    let def = def_of(&db, "bakery");
    ctx.world.get_mut::<FacilityTable>().set_method(f, 2, 0);
    let quote = |world: &WorldState, services: &Services, era: u8| {
        let site = SeedSite::of(world, f, def.index, era);
        let method = def.method(era);
        FirstCosts::quote(world, (&db, services), site, method, Founder::Owner)
    };
    let first = quote(&ctx.world, &ctx.services, 1);
    assert_eq!(first.map(FirstCosts::total), Some(0), "the first method");
    let machines = 26 * i64::from(ctx.world.get::<MarketStore>().price[cell]);
    let first = quote(&ctx.world, &ctx.services, 2).expect("26 gears");
    assert_eq!((first.machines, first.total()), (machines, machines));
    ctx.world.get_mut::<FacilityTable>().cash[f] = machines + 40;
    first.buy(&mut ctx.world, (&db, &ctx.services), f, 1);
    assert_eq!(ctx.world.get::<FacilityTable>().cash[f], 40);
    assert_eq!(ctx.world.get::<MarketStore>().owned_units(cell), 0);
    assert_eq!(quote(&ctx.world, &ctx.services, 2), None, "no gears left");
}
