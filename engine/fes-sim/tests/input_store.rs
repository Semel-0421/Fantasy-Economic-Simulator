//! The facility input store (economy-flow spec 6.7-6.9): used before the market, filled at world
//! start, capped, and kept by the facility.
mod common;

use common::{assert_saved_and_loaded, build_sample};
use fes_core::IndustryTier;
use fes_sim::agents::facilities::OWNER_BANK;
use fes_sim::agents::input_store::sell_unused_store;
use fes_sim::agents::production::lines::build_lines;
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::{DevelopmentState, FacilityTable, InputStore, NpcLoanTable};
use fes_sim::economy::{MarketFlows, MarketStore};
use fes_sim::world::{NodeBanks, NodeSpecialties, NodeTable, RoadDistances};
use fes_sim::Simulation;
use std::sync::{Arc, Mutex};

/// One required input of a facility: its good, market cell and units a week at level 1.
struct Input {
    good: i32,
    cell: usize,
    quantity: i64,
}

fn required_inputs(sim: &Simulation, f: usize) -> Vec<Input> {
    let s = &sim.context().services;
    let w = sim.world();
    let lines = build_lines(
        &s.database,
        s.get::<NodeTable>(),
        w.get::<MarketStore>(),
        s.get::<MarketFlows>(),
        s.get::<NodeSpecialties>(),
        s.get::<RoadDistances>(),
        w.get::<FacilityTable>(),
        w.get::<DevelopmentState>(),
    );
    (lines.start[f]..lines.start[f + 1])
        .filter(|&k| lines.is_input[k] == 1 && lines.cell[k] >= 0)
        .map(|k| Input {
            good: lines.good[k],
            cell: lines.cell[k] as usize,
            quantity: i64::from(lines.quantity[k]),
        })
        .collect()
}

/// The first non-state facility with exactly one required input, a market for it and no aids.
fn one_input_facility(sim: &Simulation) -> (usize, Input) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let mut inputs = required_inputs(sim, f);
        if inputs.len() == 1 {
            return (f, inputs.remove(0));
        }
    }
    panic!("no facility with exactly one required input");
}

fn held(sim: &Simulation, f: usize, good: i32) -> i64 {
    sim.world().get::<InputStore>().held(f, good)
}

fn set_held(sim: &mut Simulation, f: usize, good: i32, qty: i64) {
    let store = sim.context_mut().world.get_mut::<InputStore>();
    let have = store.held(f, good);
    store.take(f, good, have);
    store.set_cap(f, good, qty.max(store.cap(f, good)));
    store.add(f, good, qty);
}

fn set_stock(sim: &mut Simulation, cell: usize, stock: i32) {
    sim.context_mut().world.get_mut::<MarketStore>().stock[cell] = stock;
}

#[test]
fn store_is_used_before_the_market() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    // The market could serve the facility in full; the store still goes first.
    set_stock(&mut sim, input.cell, 1_000_000);
    let before = held(&sim, f, input.good);
    assert!(before > 0);
    sim.step().unwrap();
    assert!(held(&sim, f, input.good) < before);

    // With no store, the same facility buys from the market.
    let mut sim = build_sample(&["request.start_store_weeks,0"]);
    let (f, input) = one_input_facility(&sim);
    set_stock(&mut sim, input.cell, 1_000_000);
    sim.step().unwrap();
    assert_eq!(held(&sim, f, input.good), 0);
}

#[test]
fn all_or_nothing_counts_store_and_market_together() {
    // How many units the facility needs in the first week: what a full store loses.
    let mut a = build_sample(&[]);
    let (f, input) = one_input_facility(&a);
    set_stock(&mut a, input.cell, 0);
    let before = held(&a, f, input.good);
    a.step().unwrap();
    let need = before - held(&a, f, input.good);
    assert!(need > 1, "need {need}");

    // One unit short in the store, plenty on the market: it produces, the store is emptied.
    let mut b = build_sample(&[]);
    set_held(&mut b, f, input.good, need - 1);
    set_stock(&mut b, input.cell, 1_000_000);
    b.step().unwrap();
    assert_eq!(held(&b, f, input.good), 0);

    // One unit short in the store, nothing on the market: it waits and keeps what it holds.
    let mut c = build_sample(&[]);
    set_held(&mut c, f, input.good, need - 1);
    set_stock(&mut c, input.cell, 0);
    c.step().unwrap();
    assert_eq!(held(&c, f, input.good), need - 1);
}

#[test]
fn world_starts_with_four_weeks() {
    let sim = build_sample(&[]);
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let mut with_store = 0;
    for f in 0..facilities.count() {
        let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize].recipe];
        for line in recipe.inputs.iter().chain(recipe.aids.iter()) {
            assert_eq!(
                held(&sim, f, line.good.0),
                4 * i64::from(line.quantity),
                "facility {f}"
            );
            with_store += 1;
        }
    }
    assert!(with_store > 0);

    let sim = build_sample(&["request.start_store_weeks,2"]);
    let (f, input) = one_input_facility(&sim);
    assert_eq!(held(&sim, f, input.good), 2 * input.quantity);
}

#[test]
fn store_is_capped() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    let store = sim.context_mut().world.get_mut::<InputStore>();
    assert_eq!(store.cap(f, input.good), 8 * input.quantity);
    // Four weeks held, room for four more.
    assert_eq!(
        store.add(f, input.good, 10 * input.quantity),
        6 * input.quantity
    );
    assert_eq!(store.held(f, input.good), 8 * input.quantity);
    assert_eq!(store.add(f, input.good, 5), 5);
    assert_eq!(
        store.take(f, input.good, 3 * input.quantity),
        3 * input.quantity
    );
    assert_eq!(
        store.take(f, input.good, 100 * input.quantity),
        5 * input.quantity
    );
    assert_eq!(store.held(f, input.good), 0);
}

#[test]
fn store_follows_a_seized_facility() {
    let mut sim = build_sample(&[
        "bank.npc_max_reserve_share_permille,0",
        "credit.working_weeks,0",
    ]);
    let bakery = (0..sim.world().get::<FacilityTable>().count())
        .find(|&f| {
            let db = &sim.context().services.database;
            let def = &db.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize];
            def.tier == IndustryTier::Tertiary && !required_inputs(&sim, f).is_empty()
        })
        .expect("a facility that uses inputs");
    let goods: Vec<i32> = required_inputs(&sim, bakery)
        .iter()
        .map(|i| i.good)
        .collect();
    let weeks = sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    // Give the bank a real claim so this exercises seizure. An unfunded replacement
    // operator cannot acquire the facility solely because its old operator failed.
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = ctx.world.get::<FacilityTable>().node[bakery];
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
    assert!(nation >= 0);
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    loans.borrower.push(bakery as i32);
    loans.nation.push(nation);
    loans.balance.push(1000);
    loans.weekly_payment.push(10);
    loans.due.push(0);
    loans.overdue_weeks.push(0);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.cash[bakery] = -1_000_000_000;
    facilities.negative_cash_weeks[bakery] = weeks;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&seen);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            into.lock().unwrap().push(e.facility);
            Ok(())
        });
    sim.step().unwrap();
    assert!(seen.lock().unwrap().contains(&(bakery as i32)));
    let owner = sim.world().get::<FacilityTable>().owner[bakery];
    assert_eq!(owner, OWNER_BANK);
    // The new operator finds the store it was left (nothing is run for a broke facility).
    for good in goods {
        assert!(held(&sim, bakery, good) > 0, "good {good}");
    }
}

#[test]
fn repurposing_sells_the_store_the_new_recipe_does_not_use() {
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    let db = Arc::clone(&sim.context().services.database);
    // A primary type uses no inputs, so the whole store is surplus.
    let target = db
        .facilities
        .iter()
        .find(|d| d.tier == IndustryTier::Primary && db.recipes[d.recipe].inputs.is_empty())
        .expect("a primary type")
        .index;
    let cash = sim.world().get::<FacilityTable>().cash[f];
    let ctx = sim.context_mut();
    ctx.world.get_mut::<FacilityTable>().change_use(f, target);
    sell_unused_store(&mut ctx.world, &db, ctx.services.get::<NodeTable>(), f);
    assert_eq!(ctx.world.get::<InputStore>().held(f, input.good), 0);
    assert!(ctx.world.get::<FacilityTable>().cash[f] > cash);
}

#[test]
fn save_load_keeps_the_store() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 {
        sim.step().unwrap();
    }
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load");
    assert_eq!(
        loaded.world().get::<InputStore>(),
        sim.world().get::<InputStore>()
    );
}

#[test]
fn repurposing_keeps_what_the_traders_cannot_buy() {
    use fes_sim::agents::PurseState;
    let mut sim = build_sample(&[]);
    let (f, input) = one_input_facility(&sim);
    let db = Arc::clone(&sim.context().services.database);
    let target = db
        .facilities
        .iter()
        .find(|d| d.tier == IndustryTier::Primary && db.recipes[d.recipe].inputs.is_empty())
        .expect("a primary type")
        .index;
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[f] as usize;
    let held = ctx.world.get::<InputStore>().held(f, input.good);
    // The traders can pay for part of it only.
    let purse = ctx.world.get::<PurseState>().node_float[node] as usize;
    let price = ctx.world.get::<MarketStore>().price[input.cell];
    let offer = i64::from(price) - db.config.trader_spread.mul_int(i64::from(price));
    ctx.world.get_mut::<PurseState>().float[purse] = offer * (held / 2);
    ctx.world.get_mut::<FacilityTable>().change_use(f, target);
    sell_unused_store(&mut ctx.world, &db, ctx.services.get::<NodeTable>(), f);
    let left = ctx.world.get::<InputStore>().held(f, input.good);
    assert!(left > 0 && left < held, "left {left} of {held}");
}
