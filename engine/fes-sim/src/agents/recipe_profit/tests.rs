//! The terms an owner counts on, and what is at hand at a place.
use super::*;
use crate::agents::investment::aid_tests::{
    def_with, node, open_markets, price_aid, price_grades, world,
};
use crate::world::{RoadDistances, RouteTable};
use crate::Simulation;

const THRIFTY: Terms = Terms {
    aids: AidUse::Never,
    ..Terms::PLAIN
};

/// `ask` of the place of the first facility.
fn at_first<T>(sim: &Simulation, ask: impl FnOnce(&RecipeSite) -> T) -> T {
    let (ctx, db) = (sim.context(), &*sim.context().services.database);
    let used = GoodsUsed::of(db, ctx.world.get());
    let place = (node(sim), ctx.turn());
    ask(&RecipeSite::new(
        (&ctx.world, &ctx.services),
        db,
        place,
        Cow::Owned(used),
    ))
}

fn recipe(sim: &Simulation, def: &FacilityDef) -> RecipeDef {
    let db = &sim.context().services.database;
    db.starting_recipe(def.index).clone()
}

fn margin(sim: &Simulation, def: &FacilityDef, terms: Terms) -> i64 {
    at_first(sim, |site| site.unit_margin(&recipe(sim, def), terms))
}

#[test]
fn thrifty_owners_count_no_aid() {
    let mut sim = world();
    let def = def_with(&sim, AidKind::Quantity);
    price_grades(&mut sim, &def, 0);
    price_aid(&mut sim, &def, 1_000_000);
    let unaided = margin(&sim, &def, Terms::PLAIN);
    price_aid(&mut sim, &def, 0);
    assert!(margin(&sim, &def, Terms::PLAIN) > unaided, "the aid pays");
    assert_eq!(margin(&sim, &def, THRIFTY), unaided);
}

#[test]
fn an_input_out_of_reach_makes_no_profit() {
    let mut sim = world();
    let ctx = sim.context();
    let (db, markets) = (&ctx.services.database, ctx.world.get::<MarketStore>());
    let here = node(&sim) as usize;
    let far = |line: &RecipeLine| markets.try_find_cell(here, line.good.0).is_none();
    let brought = |d: &&FacilityDef| db.starting_recipe(d.index).inputs.iter().any(far);
    let def = db.facilities.iter().find(brought);
    let def = def
        .expect("a type with an input from another market")
        .clone();
    let gain = |sim: &Simulation| {
        let recipe = recipe(sim, &def);
        at_first(sim, |site| site.weekly_gain(&def, &recipe, 1, Terms::PLAIN))
    };
    let upkeep = db.config.facility_upkeep[def.tier as usize];
    assert_ne!(gain(&sim), -upkeep);
    let services = &mut sim.context_mut().services;
    let cut = RoadDistances::build(services.get(), services.get::<RouteTable>(), 0);
    *services.get_mut::<RoadDistances>() = cut;
    assert_eq!(gain(&sim), -upkeep);
}

#[test]
fn the_own_store_counts_as_at_hand() {
    let mut sim = world();
    let db = sim.context().services.database.clone();
    let def = db.facilities.iter().find(|d| d.key == "bakery").unwrap();
    let recipe = recipe(&sim, def);
    let at_hand = |sim: &Simulation, store_of| {
        at_first(sim, |site| site.inputs_at_hand(&recipe, Fx::ONE, store_of))
    };
    let (f, at) = (0, node(&sim));
    open_markets(&mut sim, at, def, 3);
    assert_eq!([None, Some(f)].map(|s| at_hand(&sim, s)), [false; 2]);
    for line in &recipe.inputs {
        let store = sim.context_mut().world.get_mut::<InputStore>();
        store.set_cap(f, line.good.0, i64::MAX);
        store.add(f, line.good.0, i64::from(line.quantity));
    }
    assert_eq!([None, Some(f)].map(|s| at_hand(&sim, s)), [false, true]);
    assert!(!at_hand(&sim, Some(f + 1)), "a store of its own only");
}

#[test]
fn a_royalty_comes_off_the_gain() {
    let mut sim = world();
    let db = sim.context().services.database.clone();
    let def = def_with(&sim, AidKind::None);
    let mut recipe = db.starting_recipe(def.index).clone();
    recipe.outputs.truncate(1);
    recipe.outputs[0].quantity = 100;
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    markets.good_base_price[recipe.outputs[0].good.0 as usize] = 100;
    let patent = Terms {
        royalty_permille: 50,
        ..Terms::PLAIN
    };
    let [free, owing] = [Terms::PLAIN, patent]
        .map(|terms| at_first(&sim, |site| site.weekly_gain(&def, &recipe, 1, terms)));
    assert_eq!(free - owing, 500);
}
