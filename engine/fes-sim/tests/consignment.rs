//! Consigned household surplus retains title until a purchase, withdrawal or physical loss.
use crate::common;

use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::WorldLevel;
use fes_sim::agents::{GroupTable, HomeSurplusSystem};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};

/// A village market cell that grows food at home (a cell with a home-grown row), and its node.
fn village_cell(sim: &Simulation) -> (usize, usize) {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    for node in 0..m.market_count() {
        if nodes.level_of(node as i32) != WorldLevel::Village {
            continue;
        }
        let start = m.market_cell_start[node] as usize;
        if m.market_cell_count[node] > 0 {
            return (node, start);
        }
    }
    panic!("a village with a market cell");
}

fn seller_balances(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<GroupTable>().cash.clone()
}

#[test]
fn surplus_arrival_is_not_a_purchase() {
    let mut sim = build_sample(&[]);
    let (node, cell) = village_cell(&sim);
    let cash_at = {
        let w = &mut sim.context_mut().world;
        w.get_mut::<HouseholdCash>().home_grown[cell] = 500;
        // Buyers want 125 a week: four weeks of it (500) may be consigned.
        w.get_mut::<MarketStore>().weekly_demand[cell] = 125;
        let m = w.get::<MarketStore>();
        (
            m.supply[cell],
            m.owned_by(cell, Account::Households(node as i32)),
        )
    };
    let before = seller_balances(&sim);
    let cash = sim.world().get::<HouseholdCash>().cash.clone();
    HomeSurplusSystem
        .execute(sim.context_mut())
        .expect("surplus");
    assert_eq!(
        before,
        seller_balances(&sim),
        "listing the goods costs no buyer cash"
    );
    assert_eq!(
        cash,
        sim.world().get::<HouseholdCash>().cash,
        "no coins to households"
    );
    let m = sim.world().get::<MarketStore>();
    assert_eq!(
        cash_at.1 + 500,
        m.owned_by(cell, Account::Households(node as i32))
    );
    assert_eq!(cash_at.0, m.supply[cell]);
    assert_eq!(0, sim.world().get::<HouseholdCash>().home_grown[cell]);
    assert_eq!(0, m.consigned_owed[cell]);
}

#[test]
fn consigned_surplus_is_capped_by_sales() {
    let mut sim = build_sample(&[]);
    let (node, cell) = village_cell(&sim);
    let owner = Account::Households(node as i32);
    let weeks = i64::from(sim.context().services.database.config.request_store_weeks);
    {
        let w = &mut sim.context_mut().world;
        w.get_mut::<MarketStore>().weekly_demand[cell] = 10;
        w.get_mut::<HouseholdCash>().home_grown[cell] = 500;
    }
    let (cash, balances_before) = (
        sim.world().get::<HouseholdCash>().cash.clone(),
        seller_balances(&sim),
    );
    let supply = sim.world().get::<MarketStore>().supply[cell];
    HomeSurplusSystem.execute(sim.context_mut()).expect("cap");
    let m = sim.world().get::<MarketStore>();
    assert_eq!(
        weeks * 10,
        i64::from(m.owned_by(cell, owner)),
        "four weeks of sales, no more"
    );
    assert_eq!(supply, m.supply[cell]);
    assert_eq!(0, sim.world().get::<HouseholdCash>().home_grown[cell]);
    assert_eq!(
        cash,
        sim.world().get::<HouseholdCash>().cash,
        "no coins move"
    );
    assert_eq!(balances_before, seller_balances(&sim));

    // Already at the cap: more surplus is eaten or spoiled, nothing joins the market.
    sim.context_mut()
        .world
        .get_mut::<HouseholdCash>()
        .home_grown[cell] = 300;
    HomeSurplusSystem.execute(sim.context_mut()).expect("cap");
    let m = sim.world().get::<MarketStore>();
    assert_eq!(weeks * 10, i64::from(m.owned_by(cell, owner)));
    assert_eq!(supply, m.supply[cell]);

    // No sales at all: nothing is consigned.
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    m.weekly_demand[cell] = 0;
    m.withdraw_owned(cell, owner, i32::MAX);
    sim.context_mut()
        .world
        .get_mut::<HouseholdCash>()
        .home_grown[cell] = 300;
    let before = sim.world().get::<MarketStore>().supply[cell];
    HomeSurplusSystem.execute(sim.context_mut()).expect("cap");
    assert_eq!(0, sim.world().get::<MarketStore>().owned_by(cell, owner));
    assert_eq!(before, sim.world().get::<MarketStore>().supply[cell]);
}

#[test]
fn consigned_household_units_have_sale_priority() {
    let mut sim = build_sample(&[]);
    let (node, cell) = village_cell(&sim);
    let trader = common::market_seller(&mut sim, node);
    let household = Account::Households(node as i32);
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    common::set_owner_offer(m, cell, trader, 60);
    assert!(m.consign_owned(cell, household, 40));
    let fills = m.quote_owned(cell, Account::Facility(0), 55);
    assert_eq!(
        fills
            .iter()
            .map(|lot| (lot.owner, lot.units))
            .collect::<Vec<_>>(),
        [(household, 40), (trader, 15)]
    );
    assert!(m.consume_owned(cell, &fills));
    assert_eq!(m.owned_units(cell), 45);
}

#[test]
#[ignore = "long gate: 120 turns with conservation each turn"]
fn money_is_conserved_with_consignment() {
    let mut sim = build_sample(&[]);
    let (node, cell) = village_cell(&sim);
    let ctx = sim.context_mut();
    ctx.world.get_mut::<HouseholdCash>().home_grown[cell] = 100;
    ctx.world.get_mut::<MarketStore>().weekly_demand[cell] = 100;
    HomeSurplusSystem.execute(ctx).unwrap();
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .owned_by(cell, Account::Households(node as i32)),
        100
    );
    for t in 0..120 {
        sim.step().expect("step");
        assert_conserved(&sim, &format!("turn {t}"));
        let m = sim.world().get::<MarketStore>();
        for c in 0..m.cell_count() {
            assert_eq!((m.consigned[c], m.consigned_owed[c]), (0, 0), "cell {c}");
        }
    }
}

#[test]
fn save_load_keeps_consigned() {
    let mut sim = build_sample(&[]);
    for _ in 0..8 {
        sim.step().expect("step");
    }
    let (node, cell) = village_cell(&sim);
    let owner = Account::Households(node as i32);
    assert!(sim
        .context_mut()
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, owner, 123));
    let held = sim.world().get::<MarketStore>().owned_by(cell, owner);
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert_eq!(
        loaded.world().get::<MarketStore>().owned_by(cell, owner),
        held
    );
    assert_saved_and_loaded(&sim);
}
