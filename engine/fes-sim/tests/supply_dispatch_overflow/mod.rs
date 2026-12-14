use super::*;
use crate::supply_dispatch_fx::{coins, foreign_seller};
use fes_sim::agents::{BankState, CargoTable};
use fes_sim::stats::TransferKind;

#[test]
fn simultaneous_supplier_arrivals_wait_for_shelf_room() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 2, 8, 1_000);
        let ids = [
            s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0),
            s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0),
        ];
        s.turn();
        let table = s.world_contracts();
        assert_eq!(table.count(), 2);
        for id in ids {
            let schedule = &table.intermediation.supply[&id].dispatch_schedule;
            assert_eq!(schedule.len(), 1);
            assert_eq!(schedule[0].units, 4);
            assert_eq!(
                table.intermediation.carriage[&schedule[0].shipment].delivered_units,
                0
            );
        }

        let filler = Account::Player(0);
        let stock = s.sim.context_mut().world.get_mut::<MarketStore>();
        let fill = stock.consign_room(s.to_cell) - 5;
        assert!(stock.consign_owned(s.to_cell, filler, fill));
        for _ in 0..30 {
            s.turn();
            if s.contract_goods().0 > 0 {
                break;
            }
        }
        assert_eq!(s.contract_goods(), (5, 50));
        assert_eq!(s.shelf(Account::Group(BUYER)), 5);

        // Leave the last three units aboard well past their carriage deadline.
        for _ in 0..10 {
            s.turn();
        }
        assert_eq!(s.contract_goods(), (5, 50));
        assert_eq!(s.world_contracts().count(), 1);
        assert!(s.breaches.is_empty());
        let stock = s.sim.context_mut().world.get_mut::<MarketStore>();
        assert_eq!(stock.withdraw_owned(s.to_cell, filler, 3), 3);
        s.run_out(30);
        assert_eq!(s.contract_goods(), (8, 80));
        assert_eq!(s.shelf(Account::Group(BUYER)), 8);
        assert!(s.breaches.is_empty());
        assert!(!s
            .sim
            .world()
            .journal
            .records()
            .iter()
            .any(|record| { record.kind == TransferKind::DelayPenalty }));
    }
}

#[test]
fn a_partial_acceptance_leaves_the_sellers_remaining_basis_on_the_shelf() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 0, 25);
        let seller = Account::Group(SELLER);
        let stock = s.sim.context_mut().world.get_mut::<MarketStore>();
        assert!(stock.consign_owned_with_basis(
            s.cell,
            seller,
            4,
            fes_sim::economy::markets::InventoryBasis {
                book: 5,
                group: None,
                tax: None,
            },
        ));
        s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
        s.run_out(30);

        assert_eq!(s.contract_goods(), (2, 20));
        let world = s.sim.world();
        let stock = world.get::<MarketStore>();
        let retained = stock
            .titled_lots()
            .find(|&(cell, lot)| cell == s.to_cell && lot.owner == seller)
            .unwrap()
            .1;
        assert_eq!((retained.units, retained.basis.unwrap().book), (2, 3));
        let disposed = world.journal.external_inventory_costs().last().unwrap();
        assert_eq!(disposed.basis.unwrap().book, 2);
    }
}

#[test]
fn reserve_limited_arrival_holds_seller_title_until_the_next_funded_week() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 4, 1_000);
        let (_, foreign) = foreign_seller(&mut s, 45);
        let opening = coins(&s);
        let id = s.contract(DeliveryTerm::SupplierCarries, 4, 20, 0);
        s.turn();
        let leg = s.world_contracts().intermediation.supply[&id].dispatch_schedule[0].shipment;
        await_shelf(&mut s, 2);
        assert_eq!(s.contract_goods(), (2, 20));
        assert_held(&s, leg, 2);
        assert_eq!(s.shelf(Account::Group(SELLER)), 0);
        assert!(s.breaches.is_empty());
        assert_eq!(coins(&s), opening);

        let reserve = &mut s
            .sim
            .context_mut()
            .world
            .get_mut::<BankState>()
            .international_reserve;
        reserve[foreign] += 50;
        let funded = coins(&s);
        step_merchants(&mut s);
        assert_eq!(s.contract_goods(), (4, 40));
        assert_held(&s, leg, 0);
        assert_eq!(s.shelf(Account::Group(BUYER)), 4);
        assert!(s.breaches.is_empty());
        assert_eq!(coins(&s), funded);
    }
}

#[test]
fn foreign_supplier_arrival_reports_only_the_cash_shortfall_as_a_breach() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 4, 25);
        foreign_seller(&mut s, 1_000);
        let opening = coins(&s);
        s.contract(DeliveryTerm::SupplierCarries, 4, 1, 0);
        s.run_out(30);
        assert_eq!(s.contract_goods(), (2, 20));
        assert_eq!(s.shelf(Account::Group(SELLER)), 2);
        assert_eq!(s.shelf(Account::Group(BUYER)), 2);
        assert_eq!(s.cash(BUYER), 5);
        assert_eq!(s.breaches, [(BUYER, 2, 20)]);
        assert_eq!(coins(&s), opening);
    }
}

#[test]
fn simultaneous_supplier_arrivals_share_the_gross_reserve_budget() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 2, 2, 1_000);
        let (_, foreign) = foreign_seller(&mut s, 1_000);
        let ids = [
            s.contract(DeliveryTerm::SupplierCarries, 1, 20, 0),
            s.contract(DeliveryTerm::SupplierCarries, 1, 20, 0),
        ];
        s.turn();
        let legs = ids
            .map(|id| s.world_contracts().intermediation.supply[&id].dispatch_schedule[0].shipment);
        let due = legs.map(|leg| arrival_turn(&s, leg));
        assert_eq!(
            due[0], due[1],
            "both vehicles arrive in the same merchant pass"
        );
        while s.sim.context().turn() + 1 < due[0] {
            step_merchants(&mut s);
        }
        assert!(due[0] > s.sim.context().turn());
        let fee = s
            .sim
            .context()
            .services
            .database
            .config
            .exchange_fee
            .mul_int(20);
        assert!(fee > 0);
        s.sim
            .context_mut()
            .world
            .get_mut::<BankState>()
            .international_reserve[foreign] = 40 - fee;
        let opening = coins(&s);
        step_merchants(&mut s);
        assert_eq!(s.contract_goods(), (1, 10));
        let table = s.world_contracts();
        let settled = ids
            .iter()
            .map(|id| table.intermediation.supply[id].settled_units)
            .sum::<i32>();
        assert_eq!(settled, 1);
        // The first seller's fee refills the live reserve but does not refill this turn's cap.
        assert!(s.sim.world().get::<BankState>().international_reserve[foreign] >= 20);
        step_merchants(&mut s);
        assert_eq!(s.contract_goods(), (2, 20));
        assert_eq!(s.shelf(Account::Group(BUYER)), 2);
        assert!(s.breaches.is_empty());
        assert_eq!(coins(&s), opening);
    }
}

#[test]
fn expired_reserve_limited_arrival_consigns_after_reload_and_refunds_once() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 4, 1_000);
        let id = s.contract(DeliveryTerm::SupplierCarries, 4, 20, 8);
        let (domestic, foreign) = foreign_seller(&mut s, 38);
        s.sim
            .context_mut()
            .world
            .get_mut::<BankState>()
            .international_reserve[domestic] = 1_000;
        let opening = coins(&s);
        s.turn();
        let leg = s.world_contracts().intermediation.supply[&id].dispatch_schedule[0].shipment;
        await_shelf(&mut s, 2);
        assert_held(&s, leg, 2);
        assert_eq!(s.world_contracts().prepaid[0], 4);
        let turn = s.sim.context().turn();
        s.sim
            .context_mut()
            .world
            .get_mut::<ContractTable>()
            .end_turn[0] = turn;
        reload(&mut s);
        assert_held(&s, leg, 2);
        let reserve = &mut s
            .sim
            .context_mut()
            .world
            .get_mut::<BankState>()
            .international_reserve[foreign];
        let mut opening = opening;
        opening[foreign] -= std::mem::take(reserve);
        s.run_out(30);
        let seller = Account::Group(SELLER);
        assert_eq!(s.shelf(seller), 2);
        assert_eq!(s.shelf(Account::Group(BUYER)), 2);
        assert_held(&s, leg, 0);
        let terms = &s.world_contracts().intermediation.supply[&id];
        assert_eq!(terms.advance_applied, 4);
        assert_eq!(terms.settled_units, 2);
        assert_eq!(
            terms
                .settlements
                .iter()
                .filter(|entry| entry.refund > 0)
                .count(),
            1
        );
        assert_eq!(
            terms
                .settlements
                .iter()
                .map(|entry| entry.refund)
                .sum::<i64>(),
            4
        );
        assert!(s.breaches.is_empty());
        assert_eq!(coins(&s), opening);
        assert!(!s
            .sim
            .world()
            .journal
            .records()
            .iter()
            .any(|entry| entry.kind == TransferKind::DelayPenalty));

        let ctx = s.sim.context_mut();
        let stock = ctx.world.get_mut::<MarketStore>();
        assert_eq!(stock.withdraw_owned(s.to_cell, Account::Group(BUYER), 2), 2);
        stock.stock[s.to_cell] = 0;
        stock.price[s.to_cell] = 1;
        let households = Account::Households(s.to).node(&ctx.world) as usize;
        let cash = ctx.world.get_mut::<fes_sim::economy::HouseholdCash>();
        cash.cash[households] = 10_000;
        cash.pending_units[s.to_cell] = 2;
        let level = ctx.services.get::<NodeTable>().level_of(s.to);
        ctx.world.get_mut::<SimClock>().turn += 1;
        while !ctx.is_due(level) {
            ctx.world.get_mut::<SimClock>().turn += 1;
        }
        ctx.world.get_mut::<BankState>().international_reserve[foreign] = 1_000;
        let opening_sale = coins(&s);
        fes_sim::economy::PricingSystem::default()
            .execute(s.sim.context_mut())
            .unwrap();
        assert!(
            s.shelf(seller) < 2,
            "households bought the released foreign-titled stock"
        );
        assert_eq!(coins(&s), opening_sale);
        assert!(s
            .sim
            .world()
            .journal
            .goods()
            .iter()
            .any(|sale| { sale.seller == seller && matches!(sale.buyer, Account::Households(_)) }));
    }
}

#[test]
fn a_partial_dispatch_rounds_the_advance_once_per_turn_even_with_fragmented_lots() {
    for detailed in [true, false] {
        for fragmented in [true, false] {
            let mut s = scene(detailed, 1, 0, 1_000);
            let stock = s.sim.context_mut().world.get_mut::<MarketStore>();
            let units_per_lot = if fragmented { 1 } else { 4 };
            for _ in 0..4 / units_per_lot {
                assert!(stock.consign_owned(s.cell, Account::Group(SELLER), units_per_lot));
            }
            let id = s.contract(DeliveryTerm::SupplierCarries, 4, 1, 2);
            s.sim
                .context_mut()
                .world
                .get_mut::<ContractTable>()
                .unit_price[0] = 2;
            s.turn();
            let leg = s.world_contracts().intermediation.supply[&id].dispatch_schedule[0].shipment;
            let lots = s
                .sim
                .world()
                .get::<CargoTable>()
                .basis_lots()
                .filter(|(_, _, lot)| lot.contract_id() == Some(leg))
                .count();
            assert_eq!(lots, if fragmented { 4 } else { 1 });
            let filler = Account::Player(0);
            let stock = s.sim.context_mut().world.get_mut::<MarketStore>();
            let fill = stock.consign_room(s.to_cell) - 2;
            assert!(stock.consign_owned(s.to_cell, filler, fill));
            await_shelf(&mut s, 2);
            assert_eq!(s.contract_goods(), (2, 4));
            assert_eq!(s.world_contracts().prepaid[0], 1);
            assert_held(&s, leg, 2);
            reload(&mut s);

            let stock = s.sim.context_mut().world.get_mut::<MarketStore>();
            assert_eq!(stock.withdraw_owned(s.to_cell, filler, 2), 2);
            s.run_out(30);
            let terms = &s.world_contracts().intermediation.supply[&id];
            assert_eq!(terms.advance_applied, 2);
            assert_eq!(terms.settled_units, 4);
            assert_eq!(
                terms
                    .settlements
                    .iter()
                    .map(|entry| entry.payment)
                    .sum::<i64>(),
                6
            );
            assert_eq!(s.shelf(Account::Group(BUYER)), 4);
            assert!(s.breaches.is_empty());
        }
    }
}

fn step_merchants(scene: &mut Scene) {
    let ctx = scene.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn += 1;
    MerchantSystem::default().run_detailed(ctx);
}

fn arrival_turn(scene: &Scene, leg: i32) -> i32 {
    let table = scene.world_contracts();
    if table.aggregate_carriage.contains_key(&leg) {
        let dispatch = table.carriage_progress[&leg].dispatch;
        return table.intermediation.shipments[&dispatch].arrival_turn;
    }
    let row = table.detailed_carriage[&leg].row as usize;
    let agents = scene.sim.world().get::<AgentTable>();
    assert_eq!(agents.destination[row], scene.to);
    agents.arrival_turn[row]
}

fn await_shelf(scene: &mut Scene, units: i32) {
    for _ in 0..30 {
        if scene.shelf(Account::Group(BUYER)) > 0 {
            break;
        }
        step_merchants(scene);
    }
    assert_eq!(scene.shelf(Account::Group(BUYER)), units);
}

fn assert_held(scene: &Scene, leg: i32, units: i32) {
    let mut held = 0;
    for (_, _, lot) in scene.sim.world().get::<CargoTable>().basis_lots() {
        if lot.contract_id() == Some(leg) {
            assert_eq!(lot.title(), Some(Account::Group(SELLER)));
            held += lot.units;
        }
    }
    assert_eq!(held, units);
}

fn reload(scene: &mut Scene) {
    let ctx = scene.sim.context_mut();
    // Finish Finance in the observed arrival week before saving the completed turn.
    ContractSystem::default().execute(ctx).unwrap();
    ctx.dispatch_events().unwrap();
    assert!(ctx.events.turn_log().iter().all(|event| {
        event
            .as_ref()
            .as_any()
            .downcast_ref::<SupplyContractBroken>()
            .is_none()
    }));
    ctx.world.get_mut::<SimClock>().turn += 1;
    let services = &ctx.services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &scene.sim.save(),
    )
    .expect("load with supplier freight still aboard");
    loaded
        .context_mut()
        .services
        .get_mut::<LodState>()
        .detail
        .clone_from(&scene.sim.context().services.get::<LodState>().detail);
    scene.sim = loaded;
}
