//! Plan 3 step 6 tax books at their event sites: a merchant row of a company taxpayer that
//! collects a vehicle order capitalizes its price (R7). The regime is injected directly.
use crate::common;

use common::build_sample;
use fes_core::QualityGrade;
use fes_sim::agents::groups::KIND_TRADING_COMPANY;
use fes_sim::agents::intermediation::tax::{TaxJurisdictionPeriod, TaxPeriodKey};
use fes_sim::agents::merchant_vehicles::{CART, PACK};
use fes_sim::agents::{AgentTable, ContractTable, GroupTable, OrderTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::{node_currency, NodeTable};
use fes_sim::Simulation;

/// Put row 0 in a company group under company tax from turn 0, at its home node.
fn company_taxpayer(sim: &mut Simulation) -> i32 {
    let ctx = sim.context_mut();
    let home = ctx.world.get::<AgentTable>().home[0];
    let currency = node_currency(ctx.services.get::<NodeTable>(), home);
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_TRADING_COMPANY, home, -1, 0, false);
    ctx.world.get_mut::<AgentTable>().group[0] = group;
    let opened = ctx
        .world
        .get_mut::<ContractTable>()
        .company_tax
        .open_period(
            TaxPeriodKey {
                taxpayer: Account::Group(group),
                start_turn: 0,
            },
            TaxJurisdictionPeriod {
                nation: 0,
                currency,
                rate_permille: 200,
                end_turn: None,
            },
        );
    assert!(opened);
    group
}

#[test]
fn a_collected_vehicle_order_capitalizes_its_price() {
    let mut sim = build_sample(&[]);
    let group = company_taxpayer(&mut sim);
    let db = sim.context().services.database.clone();
    let cart = db.try_get_good("cart", QualityGrade::Mid).expect("cart").0;
    let lead = db.config.order_lead_weeks;
    let (home, cell) = {
        let world = &sim.context().world;
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = world.get::<MarketStore>();
        let home = world.get::<AgentTable>().home[0];
        let mut m = home;
        while markets.try_find_cell(m as usize, cart).is_none() {
            m = nodes.parent[m as usize];
        }
        (home, markets.try_find_cell(m as usize, cart).unwrap())
    };
    common::set_market_offer(&mut sim, cell, 5);
    let world = &mut sim.context_mut().world;
    let agents = world.get_mut::<AgentTable>();
    agents.cash[0] = 1_000_000;
    agents.vehicle[0] = PACK;
    world
        .get_mut::<OrderTable>()
        .add(0, home, cell as i32, 1, 0, CART);
    let mut collected = None;
    for _ in 0..=lead + 1 {
        let turn = sim.context().turn();
        sim.step().unwrap();
        if collected.is_none() && sim.context().world.get::<AgentTable>().vehicle[0] == CART {
            collected = Some(turn);
        }
    }
    let turn = collected.expect("the cart was collected");
    let books = &sim
        .context()
        .world
        .get::<ContractTable>()
        .company_tax
        .vehicle_books;
    let cart_book = books.get(&0).expect("the cart is capitalized");
    assert_eq!(cart_book.taxpayer, Account::Group(group));
    assert_eq!(cart_book.purchase_turn, turn);
    assert!(cart_book.basis.raw() > 0);
    assert_eq!(
        cart_book.life_weeks.is_some(),
        db.config.merchant_vehicle_wear.raw() > 0
    );
}
