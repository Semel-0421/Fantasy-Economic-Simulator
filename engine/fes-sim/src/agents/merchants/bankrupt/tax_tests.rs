//! R7: a bankrupt row's listed vehicle leaves its company-tax book once, at listing.
use super::*;
use crate::agents::groups::KIND_TRADING_COMPANY;
use crate::agents::intermediation::tax::{
    TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey, TaxVehicleBook,
};
use crate::agents::merchant_vehicles::CART;
use crate::agents::{ContractTable, GroupTable};
use crate::world::node_currency;
use crate::SimulationBuilder;
use fes_core::testing::flat_free_data_dir;
use fes_data::{FileDataSource, MapDef};

#[test]
fn a_listed_vehicle_deducts_its_remaining_book_once() {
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
    agents.cash[a] = -1;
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
    go_bankrupt_all(ctx, [a]);
    assert_eq!(ctx.world.get::<AgentTable>().vehicle[a], VEHICLE_PACK);
    go_bankrupt_all(ctx, [a]);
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
