//! R7: a vehicle leaves its company-tax book once. A bankrupt works for no company, so its vehicle
//! only leaves for the estate.
use super::*;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::groups::{KIND_TRADING_COMPANY, KIND_WHOLESALER};
use crate::agents::intermediation::tax::{
    TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey, TaxVehicleBook,
};
use crate::agents::intermediation::tax_books;
use crate::agents::merchant_vehicles::{vehicle_good, CART, PACK};
use crate::agents::{ContractTable, GroupTable};
use crate::economy::MarketStore;
use crate::world::node_currency;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{FileDataSource, MapDef};

#[test]
fn a_sold_vehicle_deducts_its_remaining_book_once() {
    let (mut sim, a) = member_with_a_cart();
    let ctx = sim.context_mut();
    for _ in 0..2 {
        let nodes = ctx.services.get::<NodeTable>();
        tax_books::dispose_vehicle(&mut ctx.world, nodes, a as i32);
    }
    let ledger = &ctx.world.get::<ContractTable>().company_tax;
    assert!(!ledger.vehicle_books.contains_key(&(a as i32)));
    let disposals: Vec<_> = ledger
        .accruals()
        .iter()
        .filter(|entry| entry.kind == TaxEntryKind::Disposal)
        .map(|entry| (entry.actor, entry.amount))
        .collect();
    assert_eq!(
        disposals,
        [(Account::Merchant(a as i32), TaxAmount::from_coins(50))]
    );
}

/// A member of a trading company whose cart has 50 of its price left in the company's tax book.
fn member_with_a_cart() -> (Simulation, usize) {
    let source = FileDataSource::new(flat_free_data_dir());
    let db = fes_data::database::GameDatabase::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    let a = 0usize;
    let home = ctx.world.get::<AgentTable>().home[a];
    let currency = node_currency(ctx.services.get::<NodeTable>(), home);
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_TRADING_COMPANY, home, -1, 0, false);
    ctx.world.get_mut::<GroupTable>().cash[group as usize] = 1_000_000;
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.group[a] = group;
    agents.node[a] = home;
    agents.destination[a] = -1;
    agents.vehicle[a] = CART;
    agents.cash[a] = 0;
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    assert!(ledger.open_period(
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
    ));
    ledger.vehicle_books.insert(
        a as i32,
        TaxVehicleBook {
            taxpayer: Account::Group(group),
            currency,
            purchase_turn: 0,
            life_weeks: Some(520),
            basis: TaxAmount::from_coins(52),
            depreciated: TaxAmount::from_coins(2),
        },
    );
    (sim, a)
}

#[test]
fn a_bankrupts_vehicle_passes_to_its_estate() {
    let (mut sim, a) = member_with_a_cart();
    let ctx = sim.context_mut();
    // A row the player owns works for no company, though it is in one: it can go bankrupt.
    ctx.world.get_mut::<AgentTable>().owner[a] = OWNER_PLAYER;
    let groups = ctx.world.get_mut::<GroupTable>();
    for dealer in 0..groups.count() {
        if groups.kind[dealer] == KIND_WHOLESALER {
            groups.cash[dealer] = 0;
        }
    }
    go_bankrupt_all(ctx, [(a, BankruptcyCause::OwnDebt)]);
    assert_eq!(ctx.world.get::<AgentTable>().vehicle[a], PACK);
    let row = Account::Merchant(a as i32);
    assert!(!ctx.world.get::<MarketStore>().has_title(row));
    let cart = vehicle_good(&ctx.services.database, CART).unwrap();
    let table = ctx.world.get::<ContractTable>();
    let estate = &table.exits.estates[&(a as i32)];
    let shelved = ctx.world.get::<MarketStore>().titled_lots();
    let owned = shelved.filter(|(_, lot)| lot.owner == Account::Group(estate.group));
    let stored = estate.stored.iter().filter(|goods| goods.good == cart);
    let carts: i32 = owned.map(|(_, lot)| lot.units).sum::<i32>()
        + stored.map(|goods| goods.lot.units).sum::<i32>();
    assert_eq!(carts, 1);
    let ledger = &table.company_tax;
    assert!(!ledger.vehicle_books.contains_key(&(a as i32)));
    let sold = |kind| kind == TaxEntryKind::Disposal;
    assert!(!ledger.accruals().iter().any(|entry| sold(entry.kind)));
}
