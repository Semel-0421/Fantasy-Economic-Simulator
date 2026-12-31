//! Economy-flow 13.4: fixed wages follow market handovers, including unpaid handovers.
use crate::common;

use common::build_sample;
use fes_core::Fx;
use fes_sim::agents::facilities::{OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::production::ProductionSystem;
use fes_sim::agents::{DemandForecast, FacilityTable, LodState, PurseState};
use fes_sim::economy::{HouseholdCash, MarketFlows, MarketStore};
use fes_sim::pipeline::System;
use fes_sim::Simulation;
use std::sync::Arc;

// One level-2 facility, 200 units of capacity, base fixed wage 202. No traders' cash:
// handovers still count, and household receipts isolate the wage debit from sales receipts.
fn facility(plan: i64, efficiency: i64, owner: i32, output_wage: i64) -> Simulation {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.level.fill(0);
    facilities.level[0] = 2;
    facilities.owner[0] = owner;
    facilities.efficiency[0] = efficiency;
    let def = facilities.def_index[0] as usize;
    let db = Arc::make_mut(&mut ctx.services.database);
    db.config.facility_upkeep.fill(101);
    db.config.facility_expansion_bonus = Fx::ZERO;
    db.config.production_variance_permille = 0;
    db.config.specialty_output_multiplier = Fx::ONE;
    db.config.specialty_grade_up_chance = Fx::ZERO;
    db.config.facility_output_wage = Fx::from_raw(output_wage);
    db.config.dividend_share = Fx::ZERO;
    let method = db.facilities[def].method(db.era());
    let recipe = &mut db.recipes[method.recipe];
    recipe.inputs.clear();
    recipe.aids.clear();
    recipe.outputs.truncate(1);
    recipe.outputs[0].quantity = 100;
    ctx.world.get_mut::<DemandForecast>().plan.fill(plan);
    ctx.world.get_mut::<PurseState>().float.fill(0);
    ctx.services.get_mut::<LodState>().detail.fill(0);
    ctx.services
        .get_mut::<MarketFlows>()
        .multipliers
        .fill(Fx::ONE_RAW);
    sim
}

fn wages(sim: &mut Simulation) -> i64 {
    let before: i64 = sim.world().get::<HouseholdCash>().cash.iter().sum();
    ProductionSystem.execute(sim.context_mut()).unwrap();
    sim.world().get::<HouseholdCash>().cash.iter().sum::<i64>() - before
}

#[test]
fn idle_facility_pays_no_fixed_wage() {
    assert_eq!(wages(&mut facility(0, Fx::ONE_RAW, OWNER_NPC, 0)), 0);
}

#[test]
fn half_utilised_facility_pays_half() {
    for modifier in [Fx::ONE_RAW, Fx::ONE_RAW / 2] {
        let mut sim = facility(Fx::ONE_RAW / 2, Fx::ONE_RAW, OWNER_NPC, 0);
        sim.context_mut()
            .services
            .get_mut::<MarketFlows>()
            .multipliers
            .fill(modifier);
        assert_eq!(wages(&mut sim), 101);
    }
}

#[test]
fn full_utilisation_pays_base() {
    for plan in [Fx::ONE_RAW, Fx::ONE_RAW * 2] {
        assert_eq!(wages(&mut facility(plan, Fx::ONE_RAW, OWNER_NPC, 0)), 202);
    }
}

#[test]
fn zero_capacity_pays_zero() {
    assert_eq!(wages(&mut facility(Fx::ONE_RAW, 0, OWNER_NPC, 0)), 0);
}

#[test]
fn wages_conserve_money() {
    let mut sim = facility(Fx::ONE_RAW / 4, Fx::ONE_RAW, OWNER_NPC, Fx::ONE_RAW / 4);
    let db = &sim.context().services.database;
    let fs = sim.world().get::<FacilityTable>();
    let recipe = db.facilities[fs.def_index[0] as usize]
        .method(db.era())
        .recipe;
    let good = db.recipes[recipe].outputs[0].good.0 as usize;
    let price = sim.world().get::<MarketStore>().good_base_price[good];
    let cash = fs.cash[0];
    // 202 * 50 / 200 truncates to 50; output-linked wages keep their old rounding.
    let expected = 50 + i64::from(50 * price) / 4;
    let received = wages(&mut sim);
    assert_eq!(received, expected);
    assert_eq!(cash - sim.world().get::<FacilityTable>().cash[0], received);
}

#[test]
fn player_warehouse_output_is_not_a_market_handover() {
    assert_eq!(
        wages(&mut facility(Fx::ONE_RAW, Fx::ONE_RAW, OWNER_PLAYER, 0)),
        0
    );
}

#[test]
fn player_market_overflow_pays_fixed_wages() {
    let mut sim = facility(Fx::ONE_RAW, Fx::ONE_RAW, OWNER_PLAYER, 0);
    let ctx = sim.context_mut();
    let db = Arc::make_mut(&mut ctx.services.database);
    db.config.warehouse_max_weight = 0;
    db.config.warehouse_max_size = 0;
    // A zero offer lets all overflow reach the market even with an empty float.
    ctx.world.get_mut::<MarketStore>().price.fill(0);
    assert_eq!(wages(&mut sim), 202);
}
