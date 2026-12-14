use super::{
    add_row, scene, Account, ContractSystem, DeliveryTerm, Scene, SimClock, System, BUYER, SELLER,
};
use crate::common::continent_count;
use fes_core::Fx;
use fes_sim::agents::groups::KIND_TRADING_COMPANY;
use fes_sim::agents::orders::DemandForecast;
use fes_sim::agents::{BankState, FacilityTable, GroupTable, MerchantSystem};
use fes_sim::economy::CurrencyState;
use fes_sim::economy::MarketStore;
use fes_sim::stats::TransferKind;
use fes_sim::world::NodeTable;

pub(super) fn foreign_seller(scene: &mut Scene, reserve: i64) -> (usize, usize) {
    let ctx = scene.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let domestic = nodes.continent[scene.to as usize];
    let foreign_node = nodes
        .continent
        .iter()
        .position(|&currency| currency != domestic)
        .unwrap();
    let foreign = nodes.continent[foreign_node];
    ctx.world.get_mut::<GroupTable>().node[SELLER as usize] = foreign_node as i32;
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[domestic as usize] = Fx::ONE;
    rates[foreign as usize] = Fx::from_ratio(1, 2);
    ctx.world.get_mut::<BankState>().international_reserve[foreign as usize] = reserve;
    (domestic as usize, foreign as usize)
}

pub(super) fn coins(scene: &Scene) -> Vec<i64> {
    let world = scene.sim.world();
    let nodes = scene.sim.context().services.get::<NodeTable>();
    let mut totals = vec![0; continent_count(&scene.sim)];
    for (account, amount) in Account::balances(world) {
        let currency = nodes.continent[account.node(world) as usize];
        totals[currency as usize] += amount;
    }
    totals
}

#[test]
fn signing_an_advance_posts_the_receipt_in_the_sellers_currency() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 0, 10_000);
        let (domestic, foreign) = foreign_seller(&mut s, 10_000);
        add_row(&mut s.sim, s.from, SELLER);
        add_row(&mut s.sim, s.to, BUYER);
        let ctx = s.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 52;
        ctx.world.get_mut::<FacilityTable>().group.fill(-1);
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.kind[SELLER as usize] = KIND_TRADING_COMPANY;
        groups.kind[BUYER as usize] = KIND_TRADING_COMPANY;
        groups.cash[SELLER as usize] = 10_000;
        let stock = ctx.world.get_mut::<MarketStore>();
        stock.stock.fill(0);
        for cell in 0..stock.stock.len() {
            crate::common::clear_market_cell(stock, cell);
        }
        stock.price.fill(1);
        stock.price[s.to_cell] = 12;
        assert!(stock.consign_owned(s.cell, Account::Group(SELLER), 500));
        ctx.world.get_mut::<DemandForecast>().forecast[s.to_cell] = 4 * 13;
        let opening = coins(&s);
        ContractSystem::default()
            .execute(s.sim.context_mut())
            .unwrap();
        let table = s.world_contracts();
        let r = (0..table.count())
            .find(|&r| table.seller[r] == SELLER && table.buyer[r] == BUYER)
            .unwrap_or_else(|| {
                panic!(
                    "foreign supply lane {} → {} did not sign: {:?} → {:?}",
                    s.from, s.to, table.from_node, table.to_node
                )
            });
        let advance = table.prepaid[r];
        assert!(advance > 0);
        let journal = &s.sim.world().journal;
        assert!(journal.records().iter().any(|leg| {
            leg.kind == TransferKind::Deposit
                && leg.payer == Account::Group(BUYER)
                && leg.payee == Account::InternationalReserve(domestic as i32)
                && leg.amount == advance
        }));
        assert!(journal.records().iter().any(|leg| {
            leg.kind == TransferKind::Deposit
                && leg.payer == Account::InternationalReserve(foreign as i32)
                && leg.payee == Account::Group(SELLER)
                && leg.amount == advance * 2
        }));
        assert_eq!(coins(&s), opening);
    }
}

#[test]
fn foreign_supplier_buys_source_spot_stock_with_the_same_turn_reserve() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 0, 1_000);
        let (domestic, foreign) = foreign_seller(&mut s, 1_000);
        let ctx = s.sim.context_mut();
        let stock = ctx.world.get_mut::<MarketStore>();
        assert!(stock.consign_owned(s.cell, Account::Player(domestic as i32), 4));
        ctx.world.get_mut::<BankState>().international_reserve[domestic] = 12;
        let before = coins(&s);
        s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
        s.run_out(30);
        assert_eq!(coins(&s), before);
        assert_eq!(s.contract_goods(), (4, 40));
        assert!(s.breaches.is_empty());
        let journal = &s.sim.world().journal;
        let flow = journal.foreign_flows().first().unwrap();
        assert_eq!(
            (flow.origin, flow.destination),
            (foreign as i32, domestic as i32)
        );
        assert_eq!(journal.records()[flow.paid[0]].amount, 24);
        assert_eq!(journal.records()[flow.received[0]].amount, 12);
    }
}

#[test]
fn refund_uses_the_signed_denomination_and_charges_the_receiving_buyer() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 0, 0, 1_000);
        let id = s.contract(DeliveryTerm::SupplierCarries, 4, 1, 65);
        let (domestic, foreign) = foreign_seller(&mut s, 1_000);
        s.sim
            .context_mut()
            .world
            .get_mut::<BankState>()
            .international_reserve[domestic] = 1_000;
        let opening = coins(&s);
        let balances = (s.cash(SELLER), s.cash(BUYER));
        let fee = s
            .sim
            .context()
            .services
            .database
            .config
            .exchange_fee
            .mul_int(65);
        s.run_out(30);
        assert_eq!(coins(&s), opening);
        assert_eq!(
            (s.cash(SELLER), s.cash(BUYER)),
            (balances.0 - 130, balances.1 + 65 - fee)
        );
        let terms = &s.world_contracts().intermediation.supply[&id];
        assert_eq!(terms.settlements.len(), 1);
        assert_eq!(terms.settlements[0].currency, domestic as i32);
        assert_eq!(terms.settlements[0].refund, 65);
        let journal = &s.sim.world().journal;
        let flow = journal.foreign_flows().last().unwrap();
        assert_eq!(
            (flow.origin, flow.destination),
            (foreign as i32, domestic as i32)
        );
        assert!(journal.records().iter().any(|leg| {
            leg.kind == TransferKind::FxFee
                && leg.payer == Account::Group(BUYER)
                && leg.payee == Account::InternationalReserve(domestic as i32)
                && leg.amount == fee
        }));
    }
}

#[test]
fn buyer_dispatch_retries_a_reserve_shortfall_without_a_cash_breach() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 8, 1_000);
        let (_, foreign) = foreign_seller(&mut s, 0);
        let before = coins(&s);
        let id = s.contract(DeliveryTerm::BuyerCarries, 4, 2, 0);
        ContractSystem::default()
            .execute(s.sim.context_mut())
            .unwrap();
        assert_eq!(coins(&s), before);
        assert_eq!(s.contract_goods(), (0, 0));
        assert!(s.breaches.is_empty());
        let terms = &s.world_contracts().intermediation.supply[&id];
        assert_eq!(terms.offered_unsent_units, 4);
        assert!(terms.dispatch_schedule.is_empty());
        s.sim
            .context_mut()
            .world
            .get_mut::<BankState>()
            .international_reserve[foreign] = 1_000;
        let after_funding = coins(&s);
        let ctx = s.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn += 1;
        MerchantSystem::default().run_detailed(ctx);
        s.run_out(30);
        assert_eq!(s.contract_goods(), (8, 80));
        assert_eq!(s.shelf(Account::Group(BUYER)), 8);
        assert_eq!(coins(&s), after_funding);
        assert!(s.breaches.is_empty());
    }
}

#[test]
fn foreign_supply_exchanges_at_the_title_event_and_conserves_each_currency() {
    for detailed in [true, false] {
        for term in [DeliveryTerm::SupplierCarries, DeliveryTerm::BuyerCarries] {
            let mut s = scene(detailed, 1, 4, 1_000);
            let (_, foreign) = foreign_seller(&mut s, 1_000);
            let opening = coins(&s);
            let id = s.contract(term, 4, 1, 0);
            s.turn();
            if term == DeliveryTerm::SupplierCarries {
                assert_eq!(s.contract_goods(), (0, 0));
            } else {
                assert_eq!(s.contract_goods(), (4, 40));
            }
            s.run_out(30);
            assert_eq!(coins(&s), opening);
            assert_eq!(s.contract_goods(), (4, 40));
            assert_eq!(s.shelf(Account::Group(BUYER)), 4);
            let fee_rate = s.sim.context().services.database.config.exchange_fee;
            let fee = fee_rate.mul_int(80);
            let receipts = s
                .sim
                .world()
                .journal
                .records()
                .iter()
                .filter(|leg| {
                    leg.kind == TransferKind::FxFee && leg.payer == Account::Group(SELLER)
                })
                .collect::<Vec<_>>();
            if fee > 0 {
                assert_eq!(receipts.len(), 1);
                assert_eq!(
                    receipts[0].payee,
                    Account::InternationalReserve(foreign as i32)
                );
                assert_eq!(receipts[0].amount, fee);
            }
            assert!(s.sim.world().journal.records().iter().any(|leg| {
                leg.kind == TransferKind::Purchase
                    && leg.payer == Account::InternationalReserve(foreign as i32)
                    && leg.payee == Account::Group(SELLER)
                    && leg.amount == 80
            }));
            let terms = &s.world_contracts().intermediation.supply[&id];
            assert_eq!(terms.settled_units, 4);
            assert_eq!(
                terms.settlements.iter().map(|leg| leg.payment).sum::<i64>(),
                40
            );
        }
    }
}
