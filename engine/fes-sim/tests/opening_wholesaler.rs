use crate::common;

use fes_sim::agents::{groups::KIND_WHOLESALER, GroupTable, HouseholdSpendingSystem, PurseState};
use fes_sim::economy::{HouseholdCash, MarketStore, PricingSystem};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::TurnPipeline;
use std::collections::BTreeMap;

#[test]
fn flat_start_has_no_opening_merchandise() {
    let sim = common::build_sample(&["world.sized_start,0"]);
    let markets = sim.world().get::<MarketStore>();
    assert!(markets.stock.iter().all(|&units| units == 0));
    assert!((0..markets.cell_count()).all(|cell| markets.owned_units(cell) == 0));
    assert!(sim.world().journal.goods().is_empty());
    common::assert_saved_and_loaded(&sim);
}

fn assert_opening_allocations(sim: &fes_sim::Simulation) {
    let world = sim.world();
    let opening = world.get::<MarketStore>();
    let groups = world.get::<GroupTable>();
    assert!(opening.stock.iter().all(|&units| units == 0));
    assert!(world.journal.goods().is_empty());
    common::opening_ledger::assert_opening_ledger(sim);
    for g in 0..groups.count() {
        if groups.kind[g] == KIND_WHOLESALER {
            assert_eq!(groups.cash[g], 0);
        }
    }
}

#[test]
fn first_household_purchases_pay_the_owners_of_seeded_merchandise() {
    let mut sim = common::build_sample(&[
        "world.sized_start,1",
        "households.luxury_tax_permille,0",
        "market.decay_permille,0",
    ]);
    let world = sim.world();
    let opening = world.get::<MarketStore>().clone();
    let groups = world.get::<GroupTable>();
    let mut expected_receipts = groups.cash.clone();
    let mut expected_cash = world.get::<HouseholdCash>().cash.clone();
    assert_opening_allocations(&sim);
    sim.context_mut().world.journal.clear();
    // Isolate retail while closing its delivery observations at the normal week boundary.
    TurnPipeline::new(vec![
        Box::new(PricingSystem::default()),
        Box::new(HouseholdSpendingSystem),
    ])
    .advance(sim.context_mut())
    .unwrap();

    let world = sim.world();
    let groups = world.get::<GroupTable>();
    let markets = world.get::<MarketStore>();
    let mut sold = BTreeMap::new();
    let sales = world.journal.goods();
    assert!(!sales.is_empty(), "funded households bought opening goods");
    // The opening of the quarter comes first: members return spare capital to their company.
    let returned = world.journal.records().len() - sales.len();
    let (returned, payments) = world.journal.records().split_at(returned);
    receive_returned_capital(returned, &mut expected_receipts);
    for (sale, payment) in sales.iter().zip(payments) {
        let (Account::Group(g), Account::Households(buyer)) = (sale.seller, sale.buyer) else {
            panic!("unexpected opening retail counterparties: {sale:?}");
        };
        let g = g as usize;
        assert_eq!(groups.kind[g], KIND_WHOLESALER);
        let cell = markets
            .try_find_cell(groups.node[g] as usize, sale.good)
            .unwrap();
        assert!(sale.qty > 0);
        let price = i64::from(opening.price[cell]);
        assert!(price > 0);
        let value = sale.qty * price;
        assert_eq!(sale.value, value);
        assert_eq!(payment.kind, TransferKind::Purchase);
        assert_eq!(
            (payment.payer, payment.payee, payment.amount),
            (sale.buyer, sale.seller, value)
        );
        expected_receipts[g] += value;
        expected_cash[buyer as usize] -= value;
        *sold.entry((cell, sale.seller)).or_insert(0) += sale.qty;
    }
    for ((cell, seller), units) in sold {
        let removed = opening.owned_by(cell, seller) - markets.owned_by(cell, seller);
        assert_eq!(i64::from(removed), units);
    }
    assert_eq!(groups.cash, expected_receipts);
    assert_eq!(world.get::<HouseholdCash>().cash, expected_cash);
    assert!(world
        .get::<PurseState>()
        .float
        .iter()
        .all(|&coins| coins == 0));
    common::assert_conserved(&sim, "opening retail settlement");
    common::assert_saved_and_loaded(&sim);
}

fn receive_returned_capital(returned: &[Record], receipts: &mut [i64]) {
    for record in returned {
        let (Account::Merchant(_), Account::Group(company)) = (record.payer, record.payee) else {
            panic!("unexpected posting before the opening retail: {record:?}");
        };
        assert_eq!(record.kind, TransferKind::InternalFunding);
        receipts[company as usize] += record.amount;
    }
}
