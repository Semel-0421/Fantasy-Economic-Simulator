use crate::agents::cargo::{merchant_holder, CargoCapacity, CargoLot};
use crate::agents::intermediation::{
    CarriageAssignment, CarriageTerms, DeadlineValue, Loss, LossCause, Replacement, RiskTerms,
    Settlement, SettlementStatus,
};
use crate::agents::{AgentTable, CargoTable, ContractTable};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, RouteTable};
use crate::{SimClock, Simulation};
use fes_core::Fx;

use super::{
    allocate_raid_loss, carriage_destination, load_values, room_for_carriage, LoadValues, RaidLoss,
};

#[test]
fn mixed_load_shares_capacity_and_stays_on_the_contract_destination() {
    let capacity = CargoCapacity {
        max_weight: 27,
        max_size: 23,
    };
    let mut cargo = CargoTable::default();
    let holder = merchant_holder(0);
    cargo.add_with_basis(holder, 0, 4, None);
    cargo.add_titled_lot(
        holder,
        0,
        Account::Facility(0),
        Some(2),
        CargoLot::loaded(3, None, 1),
    );
    let totals = cargo.load_of(holder, &[3], &[2]);
    assert_eq!(room_for_carriage(Some(4), 4, capacity, totals, (3, 2)), 2);
    assert_eq!(room_for_carriage(Some(4), 5, capacity, totals, (3, 2)), 0);
    assert_eq!(room_for_carriage(None, 4, capacity, totals, (3, 2)), 2);
    assert_eq!(room_for_carriage(Some(4), 4, capacity, totals, (1, 5)), 1);
    cargo.add_titled_lot(
        holder,
        0,
        Account::Facility(0),
        Some(7),
        CargoLot::loaded(2, None, 1),
    );
    let totals = cargo.load_of(holder, &[3], &[2]);
    assert_eq!(room_for_carriage(Some(4), 4, capacity, totals, (3, 2)), 0);
    let removed = cargo.take_carriage(holder, 0, Some(7), 2);
    assert_eq!(removed[0].contract_id(), Some(7));
    assert_eq!(cargo.quantity_of(holder, 0), 7);

    cargo.add_titled_lot(
        holder,
        1,
        Account::Group(3),
        None,
        CargoLot::loaded(2, None, 1),
    );
    assert_eq!(
        load_values(
            0,
            Some(3),
            None,
            cargo.basis_lots().map(|(_, good, lot)| (good, lot)),
            |good| [10, 20][good as usize],
        ),
        LoadValues {
            total: 110,
            own: 80
        },
    );
}

#[test]
fn raid_loss_splits_by_units_then_remainder_and_contract_id() {
    let parts = |loss, lots: &[(Option<i32>, i32)]| {
        allocate_raid_loss(loss, lots.iter().copied())
            .into_iter()
            .map(|RaidLoss { contract, units }| (contract, units))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        parts(5, &[(None, 2), (Some(9), 1), (Some(1), 2), (Some(9), 3)]),
        [(Some(1), 1), (Some(9), 3), (None, 1)],
    );
    let tied = [(None, 4), (Some(i32::MAX), 4), (Some(3), 4)];
    assert_eq!(parts(2, &tied), [(Some(3), 1), (Some(i32::MAX), 1)]);
    assert_eq!(
        parts(14, &tied),
        [(Some(3), 4), (Some(i32::MAX), 4), (None, 4)],
    );
    assert!(parts(0, &tied).is_empty());
    assert!(parts(1, &[]).is_empty());
}

fn contract(owner: Account, currency: i32) -> CarriageTerms {
    CarriageTerms {
        shipper: owner,
        carrier: Account::Group(1),
        owner,
        custodian: Account::Merchant(0),
        lot: 11,
        signed_units: 9,
        delivered_units: 5,
        losses: vec![Loss {
            cause: LossCause::Raid,
            units: 3,
        }],
        allowance_units: 1,
        deadline_turn: 6,
        replacement_deadline_turn: 10,
        unit_price: 9,
        freight: 30,
        currency,
        risk: RiskTerms {
            replacement_weeks: 4,
            weekly_penalty_permille: 125,
            ..RiskTerms::default()
        },
        replacement: Some(Replacement {
            cause: LossCause::Raid,
            buyer: owner,
            funder: owner,
            owner,
            ordered_units: 2,
            delivered_units: 0,
            waived_units: 1,
            shipment: None,
            freight_deposited: 6,
            freight_paid: 0,
            freight_refunded: 0,
            status: SettlementStatus::Replacement,
        }),
        penalty: 3,
        status: SettlementStatus::Replacement,
        settlements: vec![Settlement {
            turn: 6,
            currency,
            units: 5,
            payment: 16,
            refund: 0,
            damages: 0,
            penalty: 3,
        }],
        closed_turn: None,
    }
}

fn two_distinct_hops(routes: &RouteTable) -> (i32, i32, i32) {
    let links = || routes.from.iter().copied().zip(routes.to.iter().copied());
    links()
        .find_map(|(source, hop)| {
            links()
                .find_map(|(from, to)| (from == hop && to != source).then_some((source, hop, to)))
        })
        .expect("two distinct hops in the free map")
}

fn valued_assignment(destination: i32, market_currency: i32) -> CarriageAssignment {
    CarriageAssignment {
        row: 0,
        destination,
        good: 0,
        deadline_value: Some(DeadlineValue {
            unit_price: 14,
            currency: market_currency,
            to_principal_raw: Fx::from_ratio(3, 2).raw(),
        }),
        replacement_losses: vec![Loss {
            cause: LossCause::Raid,
            units: 1,
        }],
    }
}

#[test]
fn mid_trip_restore_preserves_route_valuation_and_both_lot_legs() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let world = &mut ctx.world;
    world.get_mut::<SimClock>().turn = 7;
    let agents = world.get_mut::<AgentTable>();
    let (source, hop, destination) = two_distinct_hops(routes);
    agents.node[0] = source;
    agents.destination[0] = hop;
    agents.arrival_turn[0] = 8;
    let market_currency = node_currency(nodes, destination);
    let currency = node_currency(nodes, source);
    let owner = Account::Group(0);
    let terms = contract(owner, currency);
    let assignment = valued_assignment(destination, market_currency);
    let table = world.get_mut::<ContractTable>();
    let id = table.intermediation.allocate_contract_id();
    table.intermediation.carriage.insert(id, terms.clone());
    table.detailed_carriage.insert(id, assignment.clone());

    let cargo = world.get_mut::<CargoTable>();
    let holder = merchant_holder(0);
    cargo.add_with_basis(holder, 0, 3, None);
    cargo.add_lot(
        holder,
        0,
        CargoLot::loaded(1, None, hop).with_carriage_title(owner, id, false),
    );
    cargo.add_lot(
        holder,
        0,
        CargoLot::loaded(1, None, hop).with_carriage_title(owner, id, true),
    );
    let expected_cargo = cargo.clone();
    let bytes = sim.save();
    let loaded = Simulation::load(
        (*sim.context().services.database).clone(),
        (*sim.context().services.map).clone(),
        &bytes,
    )
    .unwrap();
    let world = loaded.world();
    let restored = world.get::<ContractTable>();
    assert_eq!(restored.intermediation.carriage[&id], terms);
    assert_eq!(restored.detailed_carriage[&id], assignment);
    assert_eq!(
        carriage_destination(
            &restored.detailed_carriage,
            &restored.intermediation.carriage,
            0
        ),
        Some(destination),
    );
    assert_eq!(
        carriage_destination(
            &restored.detailed_carriage,
            &restored.intermediation.carriage,
            1
        ),
        None,
    );
    assert_eq!(world.get::<AgentTable>().destination[0], hop);
    assert_eq!(world.get::<CargoTable>(), &expected_cargo);
    assert_eq!(loaded.save(), bytes);

    let mut cargo = world.get::<CargoTable>().clone();
    let original = cargo.take_carriage(holder, 0, Some(id), 1);
    let replacement = cargo.take_carriage(holder, 0, Some(id), 1);
    assert_eq!(original[0].title(), Some(owner));
    assert!(!original[0].is_replacement());
    assert_eq!(replacement[0].title(), Some(owner));
    assert!(replacement[0].is_replacement());
    assert_eq!(cargo.quantity_of(holder, 0), 3);
}
