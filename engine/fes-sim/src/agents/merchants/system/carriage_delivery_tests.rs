use super::*;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::intermediation::interest::MOST_OWED;
use crate::agents::intermediation::{
    CarriageAssignment, CarriageIntake, CarriageProgress, CarriageTerms, DeadlineValue, Escrow,
    RiskTerms, SettlementStatus,
};
use crate::agents::merchants::job::u;
use crate::agents::{ContractTable, FacilityTable, InputStore};
use crate::stats::{Account, TransferKind};
use crate::world::node_currency;
use crate::SimClock;

#[path = "carriage_delivery_tax_tests.rs"]
mod tax_tests;

fn insert_waiting_carriage(
    ctx: &mut SimContext,
    (row, carrier): (usize, i32),
    (owner, destination, currency): (Account, i32, i32),
    (good, node): (i32, i32),
) -> i32 {
    let table = ctx.world.get_mut::<ContractTable>();
    let id = table.intermediation.allocate_contract_id();
    let replacement_dispatch = table.intermediation.allocate_contract_id();
    table.intermediation.carriage.insert(
        id,
        CarriageTerms {
            shipper: owner,
            carrier: Account::Group(carrier),
            owner,
            custodian: Account::Merchant(row as i32),
            lot: id,
            signed_units: 5,
            delivered_units: 0,
            losses: Vec::new(),
            allowance_units: 0,
            deadline_turn: 0,
            replacement_deadline_turn: 2,
            unit_price: 10,
            freight: 10,
            currency,
            risk: RiskTerms {
                weekly_penalty_permille: 500,
                ..RiskTerms::default()
            },
            replacement: None,
            penalty: 0,
            status: SettlementStatus::Open,
            settlements: Vec::new(),
            closed_turn: None,
        },
    );
    table.detailed_carriage.insert(
        id,
        CarriageAssignment {
            row: row as i32,
            destination,
            good,
            deadline_value: None,
            replacement_losses: Vec::new(),
        },
    );
    let mut progress =
        CarriageProgress::new(CarriageIntake::FacilityInput(0), id, replacement_dispatch);
    progress.departed = true;
    table.carriage_progress.insert(id, progress);
    table.intermediation.escrows.insert(
        id,
        Escrow {
            principal: owner,
            currency,
            node: destination,
            balance: 10,
        },
    );
    let holder = merchant_holder(row as i32);
    ctx.world.get_mut::<crate::agents::CargoTable>().add_lot(
        holder,
        good,
        CargoLot::loaded(5, None, node).with_carriage_title(owner, id, false),
    );
    ctx.world.get_mut::<InputStore>().set_cap(0, good, 2);
    id
}

#[test]
fn intake_wait_preserves_title_freight_and_units_across_reload() {
    let mut rig = Rig::new();
    let row = rig.group;
    let ctx = rig.sim.context_mut();
    let destination = ctx.world.get::<FacilityTable>().node[0];
    let owner = Account::Facility(0);
    let good = rig.good;
    let currency = node_currency(ctx.services.get::<NodeTable>(), destination);
    let groups = ctx.world.get_mut::<GroupTable>();
    let carrier = groups.add_wholesaler(destination);
    let row_state = ctx.world.get_mut::<AgentTable>();
    row_state.mode.fill(0);
    row_state.node[row] = destination;
    row_state.destination[row] = -1;
    row_state.mode[row] = MODE_AUTOMATED;
    row_state.group[row] = carrier;
    let id = insert_waiting_carriage(
        ctx,
        (row, carrier),
        (owner, destination, currency),
        (good, rig.node),
    );
    assert_intake(&mut rig, id, (2, 3, 4, 6));

    let ctx = rig.sim.context();
    rig.sim = Simulation::load(
        (*ctx.services.database).clone(),
        (*ctx.services.map).clone(),
        &rig.sim.save(),
    )
    .unwrap();
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 1;
    assert_intake(&mut rig, id, (2, 3, 4, 6));
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 2;
    rig.sim
        .context_mut()
        .world
        .get_mut::<InputStore>()
        .set_cap(0, good, 5);
    assert_intake(&mut rig, id, (5, 0, 10, 0));
    let world = rig.sim.world();
    let settled = &world.get::<ContractTable>().intermediation.carriage[&id];
    assert_eq!(settled.status, SettlementStatus::Closed);
    assert_eq!(
        settled
            .settlements
            .iter()
            .filter(|leg| leg.units > 0)
            .map(|leg| leg.turn)
            .collect::<Vec<_>>(),
        [0, 2]
    );
    assert_eq!(
        world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::CarriageFreight)
            .count(),
        2
    );
}

fn assert_intake(rig: &mut Rig, id: i32, expected: (i32, i32, i64, i64)) {
    rig.with_job(CART, None, false, |job, _| job.execute());
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let cargo = world.get::<crate::agents::CargoTable>();
    let held = cargo.quantity_of(merchant_holder(rig.group as i32), rig.good);
    assert_eq!(
        (
            terms.delivered_units,
            held,
            table.carriage_progress[&id].original_paid,
            table.intermediation.escrows[&id].balance
        ),
        expected
    );
    assert_eq!(terms.delivered_units + held, terms.signed_units);
    assert_eq!(terms.penalty, 0);
    assert!(cargo
        .basis_lots()
        .filter(|(_, _, lot)| lot.contract_id() == Some(id))
        .all(|(_, _, lot)| lot.title() == Some(terms.owner)));
}

fn raid_the_replacement_once(rig: &mut Rig, id: i32, source: i32) -> bool {
    let mut repeat = false;
    for turn in 0..=20 {
        run_carriage(rig, turn);
        let world = &mut rig.sim.context_mut().world;
        let table = world.get::<ContractTable>();
        let terms = &table.intermediation.carriage[&id];
        if terms.replacement.is_some() && !repeat {
            assert_eq!(world.get::<AgentTable>().node[rig.group], source);
            let lost = world.get_mut::<crate::agents::CargoTable>().take_carriage(
                merchant_holder(rig.group as i32),
                rig.good,
                Some(id),
                3,
            );
            assert_eq!(lost.iter().map(|lot| lot.units).sum::<i32>(), 3);
            assert!(lost.iter().all(|lot| lot.is_replacement()));
            world
                .get_mut::<ContractTable>()
                .detailed_carriage
                .get_mut(&id)
                .unwrap()
                .replacement_losses
                .push(crate::agents::intermediation::Loss {
                    cause: crate::agents::intermediation::LossCause::Raid,
                    units: 3,
                });
            repeat = true;
        }
        if rig
            .sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .carriage[&id]
            .status
            == SettlementStatus::Closed
        {
            break;
        }
    }
    repeat
}

fn assert_replacement_settled(rig: &Rig, id: i32, destination: i32) {
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    let extra = terms.replacement.as_ref().unwrap();
    assert_eq!(world.get::<AgentTable>().node[rig.group], destination);
    assert_eq!(terms.status, SettlementStatus::Closed);
    assert_eq!((terms.delivered_units, terms.penalty), (80, 0));
    assert_eq!(
        (
            extra.ordered_units,
            extra.delivered_units,
            extra.waived_units
        ),
        (18, 15, 3)
    );
    assert_eq!(
        (progress.original_paid, progress.original_refunded),
        (40, 10)
    );
    assert_eq!(
        (
            extra.freight_deposited,
            extra.freight_paid,
            extra.freight_refunded
        ),
        (9, 7, 2)
    );
    let services: Vec<_> = world
        .journal
        .freight_services()
        .map(|(_, entry, delivery)| (delivery.contract, delivery.dispatch, entry.amount))
        .collect();
    assert_eq!(
        services,
        [
            (id, progress.dispatch, 40),
            (id, progress.replacement_dispatch, 7)
        ]
    );
    assert_eq!(table.intermediation.escrows[&id].balance, 0);
    assert_eq!(
        terms.signed_units + extra.ordered_units,
        terms.delivered_units + extra.delivered_units + 20 + extra.waived_units
    );
    let own_market_purchase: i64 = world
        .journal
        .records()
        .iter()
        .enumerate()
        .filter(|&(index, record)| {
            record.kind == TransferKind::Purchase
                && world.journal.carriage_links().get(&index)
                    == Some(&vec![(id, progress.replacement_dispatch)])
        })
        .map(|(_, record)| record.amount)
        .sum();
    assert_eq!(own_market_purchase, 162);
}

#[test]
fn replacement_at_the_cheapest_feasible_market_waives_the_second_raid() {
    let (mut rig, id, source, destination) = raid_replacement_rig(12, 18);
    let repeat = raid_the_replacement_once(&mut rig, id, source);
    assert!(repeat);
    assert_replacement_settled(&rig, id, destination);
}

#[test]
fn unprofitable_or_unavailable_replacement_waives_without_a_second_deposit() {
    for (price, stock) in [(9, 18), (12, 17)] {
        let (mut rig, id, _, _) = raid_replacement_rig(price, stock);
        for turn in 0..=20 {
            run_carriage(&mut rig, turn);
        }
        let table = rig.sim.world().get::<ContractTable>();
        let terms = &table.intermediation.carriage[&id];
        let progress = &table.carriage_progress[&id];
        assert_eq!(terms.status, SettlementStatus::Closed);
        assert!(terms.replacement.is_none());
        assert_eq!(terms.penalty, 0);
        assert_eq!(
            (progress.original_paid, progress.original_refunded),
            (40, 10)
        );
        assert_eq!(table.intermediation.escrows[&id].balance, 0);
    }
}

#[test]
fn signed_original_leg_finishes_after_licence_revocation_but_cannot_redispatch() {
    use crate::agents::intermediation::{Loss, LossCause};
    let (mut rig, id, source, destination) = raid_replacement_rig(12, 18);
    let row = rig.group;
    let good = rig.good;
    let ctx = rig.sim.context_mut();
    let travel = ctx
        .services
        .get::<crate::world::RoadDistances>()
        .turns(source, destination)
        .unwrap();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 1_000;
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.node[row] = source;
    let table = ctx.world.get_mut::<ContractTable>();
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.losses.clear();
    terms.deadline_turn = travel;
    table.carriage_progress.get_mut(&id).unwrap().departed = false;
    let owner = terms.owner;
    let holder = merchant_holder(row as i32);
    ctx.world.get_mut::<crate::agents::CargoTable>().add_lot(
        holder,
        good,
        CargoLot::loaded(20, None, source).with_carriage_title(owner, id, false),
    );
    ctx.world.get_mut::<PolicyState>().licensed.fill(1);
    run_carriage(&mut rig, 0);
    let ctx = rig.sim.context_mut();
    assert!(ctx.world.get::<AgentTable>().destination[row] >= 0);
    let lost = ctx
        .world
        .get_mut::<crate::agents::CargoTable>()
        .take_carriage(holder, good, Some(id), 20);
    assert_eq!(lost.iter().map(|lot| lot.units).sum::<i32>(), 20);
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .carriage
        .get_mut(&id)
        .unwrap()
        .losses
        .push(Loss {
            cause: LossCause::Raid,
            units: 20,
        });
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 0;
    for turn in 1..=20 {
        run_carriage(&mut rig, turn);
    }
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    assert_eq!(world.get::<AgentTable>().node[row], destination);
    assert_eq!(terms.delivered_units, 80);
    assert!(terms.replacement.is_none());
    assert_eq!(terms.penalty, 0);
    assert_eq!(terms.status, SettlementStatus::Closed);
}

#[test]
fn unavailable_carrier_fault_replacement_pays_deadline_damages_and_floored_penalty() {
    let (mut rig, id, _, _) = carrier_fault_rig(0, 4);
    for turn in 0..=4 {
        run_carriage(&mut rig, turn);
    }
    let table = rig.sim.world().get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    assert_eq!((terms.delivered_units, terms.penalty), (90, 10));
    assert_eq!((progress.damages_paid, progress.penalties_paid), (96, 10));
    assert_eq!(
        (progress.original_paid, progress.original_refunded),
        (50, 0)
    );
    assert_eq!(terms.status, SettlementStatus::Closed);
}

#[test]
fn unpaid_carrier_fault_remains_ineligible_for_full_freight() {
    let (mut rig, id, _, _) = carrier_fault_rig(0, 4);
    for turn in 0..4 {
        run_carriage(&mut rig, turn);
    }
    let world = &mut rig.sim.context_mut().world;
    let Account::Group(carrier) = world.get::<ContractTable>().intermediation.carriage[&id].carrier
    else {
        unreachable!()
    };
    world.get_mut::<GroupTable>().cash[u(carrier)] = 0;
    run_carriage(&mut rig, 4);
    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(table.carriage_progress[&id].damages_paid, 0);
    assert_eq!(table.carriage_progress[&id].original_paid, 46);
    assert_eq!(table.intermediation.escrows[&id].balance, 4);
    assert_ne!(
        table.intermediation.carriage[&id].status,
        SettlementStatus::Closed
    );
    rig.sim.context_mut().world.get_mut::<GroupTable>().cash[u(carrier)] = 106;
    run_carriage(&mut rig, 5);
    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(table.carriage_progress[&id].damages_paid, 96);
    assert_eq!(table.carriage_progress[&id].original_paid, 50);
    assert_eq!(
        table.intermediation.carriage[&id].status,
        SettlementStatus::Closed
    );
}

#[test]
fn in_kind_fault_replacement_counts_transit_delay_and_carrier_toll() {
    let (mut rig, id, source, destination) = carrier_fault_rig(8, 20);
    let ctx = rig.sim.context_mut();
    let roads = ctx.services.get::<crate::world::RoadDistances>();
    let travel =
        roads.turns(destination, source).unwrap() + roads.turns(source, destination).unwrap();
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(Fx::from_ratio(1, 10).raw());
    tolls.specialty_surcharge.fill(0);
    for turn in 0..=travel {
        run_carriage(&mut rig, turn);
    }
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    let replacement = terms.replacement.as_ref().unwrap();
    assert_eq!(replacement.delivered_units, 8);
    assert_eq!(replacement.freight_deposited, 0);
    assert_eq!(terms.closed_turn, Some(travel));
    assert_eq!(progress.fault_weeks, travel);
    assert_eq!(terms.penalty, (50 * 51 * i64::from(travel) / 1_000).min(50));
    assert_eq!(progress.damages_paid, 0);
    assert!(world
        .journal
        .records()
        .iter()
        .enumerate()
        .any(|(index, record)| {
            record.kind == TransferKind::ShipperToll
                && record.payer == terms.carrier
                && world.journal.carriage_links().get(&index)
                    == Some(&vec![(id, progress.replacement_dispatch)])
        }));
}

pub(super) fn carrier_fault_rig(stock: i32, window: i32) -> (Rig, i32, i32, i32) {
    use crate::agents::intermediation::{Loss, LossCause};
    let (mut rig, id, source, destination) = raid_replacement_rig(12, stock);
    let row = rig.group;
    let good = rig.good;
    let world = &mut rig.sim.context_mut().world;
    let facility = world
        .get::<FacilityTable>()
        .node
        .iter()
        .position(|&node| node == destination)
        .unwrap();
    world.get_mut::<InputStore>().set_cap(facility, good, 100);
    let table = world.get_mut::<ContractTable>();
    table.carriage_progress.get_mut(&id).unwrap().intake =
        CarriageIntake::FacilityInput(facility as i32);
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.losses = vec![Loss {
        cause: LossCause::Spoilage,
        units: 10,
    }];
    terms.replacement_deadline_turn = window;
    terms.risk.replacement_weeks = window;
    terms.risk.weekly_penalty_permille = 51;
    let owner = terms.owner;
    world.get_mut::<crate::agents::CargoTable>().add_lot(
        merchant_holder(row as i32),
        good,
        CargoLot::loaded(10, None, source).with_carriage_title(owner, id, false),
    );
    (rig, id, source, destination)
}

fn add_second_dispatch(
    ctx: &mut SimContext,
    id: i32,
    (row, good): (usize, i32),
    (source, destination): (i32, i32),
) -> (i32, Account) {
    let table = ctx.world.get_mut::<ContractTable>();
    let second = table.intermediation.allocate_contract_id();
    let replacement = table.intermediation.allocate_contract_id();
    let mut terms = table.intermediation.carriage[&id].clone();
    terms.losses.clear();
    terms.signed_units = 80;
    terms.deadline_turn = 20;
    table.intermediation.carriage.insert(id, terms.clone());
    table.carriage_progress.get_mut(&id).unwrap().departed = false;
    terms.lot = second;
    terms.signed_units = 4;
    let owner = terms.owner;
    let currency = terms.currency;
    table.intermediation.carriage.insert(second, terms);
    table.detailed_carriage.insert(
        second,
        CarriageAssignment {
            row: row as i32,
            destination,
            good,
            deadline_value: None,
            replacement_losses: Vec::new(),
        },
    );
    table.carriage_progress.insert(
        second,
        CarriageProgress::new(CarriageIntake::MarketShelf, second, replacement),
    );
    table.intermediation.escrows.insert(
        second,
        Escrow {
            principal: owner,
            currency,
            node: destination,
            balance: 50,
        },
    );
    ctx.world.get_mut::<crate::agents::CargoTable>().add_lot(
        merchant_holder(row as i32),
        good,
        CargoLot::loaded(4, None, source).with_carriage_title(owner, second, false),
    );
    (second, owner)
}

#[test]
fn two_dispatches_share_one_route_fee_and_one_paid_wage() {
    use crate::agents::facilities::OWNER_NPC;
    use crate::agents::groups::KIND_TRADING_COMPANY;
    let (mut rig, id, source, destination) = raid_replacement_rig(12, 18);
    let row = rig.group;
    let good = rig.good;
    let ctx = rig.sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 1_000;
    let agents = ctx.world.get_mut::<AgentTable>();
    let carrier = agents.group[row];
    agents.node[row] = source;
    agents.owner[row] = OWNER_NPC;
    ctx.world.get_mut::<GroupTable>().kind[u(carrier)] = KIND_TRADING_COMPANY;
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(Fx::from_ratio(1, 10).raw());
    tolls.specialty_surcharge.fill(0);
    let (second, owner) = add_second_dispatch(ctx, id, (row, good), (source, destination));
    let Account::Group(shipper) = owner else {
        unreachable!()
    };
    ctx.world.get_mut::<GroupTable>().cash[u(shipper)] = 99;
    run_carriage(&mut rig, 0);
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    assert!(
        crate::agents::intermediation::hiring::pay_weekly_wages_with(world, nodes, 11, None) >= 11
    );
    let postings = world.journal.records();
    let links = world.journal.carriage_links();
    let expected = vec![(id, id), (second, second)];
    for kind in [TransferKind::RouteFee, TransferKind::WeeklyWage] {
        let paid: Vec<_> = postings
            .iter()
            .enumerate()
            .filter(|&(index, entry)| entry.kind == kind && links.get(&index) == Some(&expected))
            .collect();
        assert_eq!(paid.len(), 1);
        let (index, actual) = paid[0];
        assert_eq!(actual.payer, Account::Merchant(row as i32));
        let grant = postings[index - 1];
        assert_eq!(grant.kind, TransferKind::InternalFunding);
        assert_eq!(
            (grant.payer, grant.payee, grant.amount),
            (Account::Group(carrier), actual.payer, actual.amount)
        );
        assert_eq!(links.get(&(index - 1)), Some(&expected));
    }
    for contract in [id, second] {
        assert!(postings.iter().enumerate().any(|(index, entry)| {
            entry.kind == TransferKind::ShipperToll
                && entry.payer == owner
                && links.get(&index) == Some(&vec![(contract, contract)])
        }));
    }
    let table = world.get::<ContractTable>();
    let remaining = &table.carriage_progress[&second].toll_arrears;
    assert_eq!((remaining.len(), remaining[0].debt.outstanding), (1, 2));
    collect_reloaded_shipper_toll(&rig, shipper, second);
}

fn collect_reloaded_shipper_toll(rig: &Rig, shipper: i32, second: i32) {
    use crate::agents::intermediation::{arrears::collect_toll_arrears, hiring::Conversion};
    use crate::economy::settlement::exchange::ExchangeBudget;
    let ctx = rig.sim.context();
    let mut restored = Simulation::load(
        (*ctx.services.database).clone(),
        (*ctx.services.map).clone(),
        &rig.sim.save(),
    )
    .unwrap();
    let ctx = restored.context_mut();
    let world = &mut ctx.world;
    let nodes = ctx.services.get::<NodeTable>();
    world.get_mut::<GroupTable>().cash[u(shipper)] = 2;
    let first = world.journal.records().len();
    let mut budget = ExchangeBudget::take(world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: Fx::ZERO,
    };
    assert_eq!(collect_toll_arrears(world, nodes, &mut conversion), 2);
    assert!(world.get::<ContractTable>().carriage_progress[&second]
        .toll_arrears
        .is_empty());
    assert_eq!(world.journal.carriage_links()[&first], [(second, second)]);
}

pub(super) fn run_carriage(rig: &mut Rig, turn: i32) {
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = turn;
    rig.with_job(WAGON, None, false, |job, _| job.execute());
}

fn find_raid_round_trip(ctx: &SimContext) -> (i32, i32, i32, usize, usize) {
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let roads = ctx.services.get::<crate::world::RoadDistances>();
    let facilities = ctx.world.get::<FacilityTable>();
    let markets = ctx.world.get::<MarketStore>();
    routes
        .from
        .iter()
        .copied()
        .zip(routes.to.iter().copied())
        .find_map(|(source, destination)| {
            if !facilities.node.contains(&destination)
                || nodes.continent[u(source)] != nodes.continent[u(destination)]
                || roads.turns(destination, source)? + roads.turns(source, destination)? > 20
                || routes.to[u(roads.next_hop(routes, source, destination)?)] != destination
            {
                return None;
            }
            let market = u(source);
            let first = u(markets.market_cell_start[market]);
            let end = first + u(markets.market_cell_count[market]);
            (first..end).find_map(|cell| {
                let good = markets.cell_good[cell];
                Some((
                    source,
                    destination,
                    good,
                    cell,
                    markets.try_find_cell(u(destination), good)?,
                ))
            })
        })
        .expect("a domestic round trip with a shared good")
}

fn insert_raided_carriage(
    ctx: &mut SimContext,
    (row, carrier, owner): (usize, i32, Account),
    (source, destination, good): (i32, i32, i32),
    currency: i32,
) -> i32 {
    use crate::agents::intermediation::{Loss, LossCause};
    let table = ctx.world.get_mut::<ContractTable>();
    let id = table.intermediation.allocate_contract_id();
    let replacement_dispatch = table.intermediation.allocate_contract_id();
    table.intermediation.carriage.insert(
        id,
        CarriageTerms {
            shipper: owner,
            carrier: Account::Group(carrier),
            owner,
            custodian: Account::Merchant(row as i32),
            lot: id,
            signed_units: 100,
            delivered_units: 0,
            losses: vec![Loss {
                cause: LossCause::Raid,
                units: 20,
            }],
            allowance_units: 2,
            deadline_turn: 0,
            replacement_deadline_turn: 20,
            unit_price: 12,
            freight: 50,
            currency,
            risk: RiskTerms {
                replacement_weeks: 20,
                weekly_penalty_permille: 50,
                ..RiskTerms::default()
            },
            replacement: None,
            penalty: 0,
            status: SettlementStatus::Open,
            settlements: Vec::new(),
            closed_turn: None,
        },
    );
    table.detailed_carriage.insert(
        id,
        CarriageAssignment {
            row: row as i32,
            destination,
            good,
            deadline_value: None,
            replacement_losses: Vec::new(),
        },
    );
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, id, replacement_dispatch);
    progress.departed = true;
    table.carriage_progress.insert(id, progress);
    table.intermediation.escrows.insert(
        id,
        Escrow {
            principal: owner,
            currency,
            node: destination,
            balance: 50,
        },
    );
    ctx.world.get_mut::<crate::agents::CargoTable>().add_lot(
        merchant_holder(row as i32),
        good,
        CargoLot::loaded(80, None, source).with_carriage_title(owner, id, false),
    );
    id
}

fn raid_replacement_rig(destination_price: i32, stock: i32) -> (Rig, i32, i32, i32) {
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let (source, destination, good, source_cell, destination_cell) = find_raid_round_trip(ctx);
    rig.good = good;
    let currency = node_currency(ctx.services.get::<NodeTable>(), destination);
    let groups = ctx.world.get_mut::<GroupTable>();
    let seller = groups.add_wholesaler(source);
    let carrier = groups.add_wholesaler(destination);
    let shipper = groups.add_wholesaler(destination);
    groups.cash[u(shipper)] = 100_000;
    groups.cash[u(carrier)] = 100_000;
    let owner = Account::Group(shipper);
    let row = rig.group;
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.mode.fill(0);
    agents.mode[row] = MODE_AUTOMATED;
    agents.node[row] = destination;
    agents.home[row] = destination;
    agents.destination[row] = -1;
    agents.group[row] = carrier;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.lots = Default::default();
    markets.price[source_cell] = 9;
    markets.price[destination_cell] = destination_price;
    if stock > 0 {
        assert!(markets.consign_owned(source_cell, Account::Group(seller), stock));
    }
    let id = insert_raided_carriage(
        ctx,
        (row, carrier, owner),
        (source, destination, good),
        currency,
    );
    rig.system.caches.refresh_insurers(ctx);
    rig.system.caches.route_danger.fill(0);
    (rig, id, source, destination)
}

/// A carriage of `carrier_fault_rig` whose carrier has no coins when 96 of damages and 10 of
/// delay penalty come due in week 4. At this share a week of 105 coins bears 10.
fn late_liability_rig() -> (Rig, i32) {
    let (mut rig, id, _, _) = carrier_fault_rig(0, 4);
    let ctx = rig.sim.context_mut();
    let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
    config.statutory_shares[fes_data::LateDebt::ShipperDamages] = Fx::from_int(52);
    for turn in 0..4 {
        run_carriage(&mut rig, turn);
    }
    carrier_coins(&mut rig, id, 0);
    run_carriage(&mut rig, 4);
    (rig, id)
}

fn carrier_coins(rig: &mut Rig, id: i32, coins: i64) {
    let world = &mut rig.sim.context_mut().world;
    let terms = &world.get::<ContractTable>().intermediation.carriage[&id];
    let Account::Group(carrier) = terms.carrier else {
        unreachable!()
    };
    world.get_mut::<GroupTable>().cash[u(carrier)] = coins;
}

fn open_week(rig: &mut Rig, turn: i32) {
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = turn;
    let config = &ctx.services.database.config;
    crate::agents::intermediation::interest::grow_late_debts(&mut ctx.world, config);
}

/// (first week unpaid, interest on the damages, interest on the penalty)
fn late_liability(rig: &Rig, id: i32) -> Option<(i32, i64, i64)> {
    let progress = &rig.sim.world().get::<ContractTable>().carriage_progress[&id];
    let late = progress.late_liability?;
    Some((late.since, late.damages_interest, late.penalty_interest))
}

fn paid_liability(rig: &Rig, id: i32) -> (i64, i64) {
    let progress = &rig.sim.world().get::<ContractTable>().carriage_progress[&id];
    (progress.damages_paid, progress.penalties_paid)
}

fn reload(rig: &mut Rig) {
    rig.sim = load(rig, &rig.sim.save()).unwrap();
}

fn load(rig: &Rig, save: &[u8]) -> Result<Simulation, crate::SimError> {
    let services = &rig.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, save)
}

#[test]
fn an_open_carriage_owes_interest_from_the_week_it_could_not_pay() {
    let (mut rig, id) = late_liability_rig();
    assert_eq!(late_liability(&rig, id), Some((4, 0, 0)));
    open_week(&mut rig, 4);
    assert_eq!(late_liability(&rig, id), Some((4, 0, 0)));
    open_week(&mut rig, 5);
    assert_eq!(late_liability(&rig, id), Some((4, 9, 1)));
    run_carriage(&mut rig, 5);
    assert_eq!(late_liability(&rig, id), Some((4, 9, 1)));
    let hash = rig.sim.world_hash();
    reload(&mut rig);
    assert_eq!(rig.sim.world_hash(), hash);
    open_week(&mut rig, 6);
    assert_eq!(late_liability(&rig, id), Some((4, 19, 2)));

    carrier_coins(&mut rig, id, 200);
    run_carriage(&mut rig, 6);
    assert_eq!(late_liability(&rig, id), None);
    assert_eq!(paid_liability(&rig, id), (96, 10));
    let table = rig.sim.world().get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let paid = terms.settlements.iter();
    let paid = paid.fold((0, 0), |(damages, penalty), leg| {
        (damages + leg.damages, penalty + leg.penalty)
    });
    assert_eq!(paid, (96 + 19, 10 + 2));
    assert_eq!(terms.status, SettlementStatus::Closed);
}

#[test]
fn a_part_payment_covers_the_damages_before_their_interest() {
    let (mut rig, id) = late_liability_rig();
    open_week(&mut rig, 5);
    carrier_coins(&mut rig, id, 100);
    run_carriage(&mut rig, 5);
    assert_eq!(paid_liability(&rig, id), (96, 0));
    assert_eq!(late_liability(&rig, id), Some((4, 5, 1)));
    let table = rig.sim.world().get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    assert_ne!(terms.status, SettlementStatus::Closed);
}

#[test]
fn a_late_liability_becomes_a_claim_with_all_that_ran_up() {
    use crate::agents::intermediation::custody::{self, ClaimCause};
    let (mut rig, id) = late_liability_rig();
    open_week(&mut rig, 5);
    let row = rig.group as i32;
    custody::begin_transport_return(rig.sim.context_mut(), id);
    assert_eq!(late_liability(&rig, id), None);
    let claims = |rig: &Rig| -> Vec<_> {
        let claims = &rig.sim.world().get::<ContractTable>().custody.claims;
        let claims = claims.iter().filter(|claim| claim.debt.row == Some(row));
        claims
            .map(|claim| (claim.cause, claim.debt.accrual_turn, claim.remaining()))
            .collect()
    };
    let due = |damages, delay| {
        [
            (ClaimCause::Damages, 5, damages),
            (ClaimCause::Delay, 5, delay),
        ]
    };
    assert_eq!(claims(&rig), due(96 + 9, 10 + 1));
    open_week(&mut rig, 6);
    assert_eq!(claims(&rig), due(96 + 19, 10 + 2));
}

#[test]
fn a_liability_of_an_older_save_is_late_from_the_week_of_loading() {
    let (mut rig, id) = late_liability_rig();
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 7;
    let save = crate::agents::contracts::tests::before_late_weeks(&rig.sim);
    rig.sim = load(&rig, &save).unwrap();
    open_week(&mut rig, 7);
    run_carriage(&mut rig, 7);
    assert_eq!(late_liability(&rig, id), Some((7, 0, 0)));
    open_week(&mut rig, 8);
    assert_eq!(late_liability(&rig, id), Some((7, 9, 1)));
}

fn progress_mut(rig: &mut Rig, id: i32) -> &mut CarriageProgress {
    let table = rig.sim.context_mut().world.get_mut::<ContractTable>();
    table.carriage_progress.get_mut(&id).unwrap()
}

#[test]
fn a_late_liability_of_a_week_to_come_is_refused() {
    let (mut rig, id) = late_liability_rig();
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 4;
    assert!(load(&rig, &rig.sim.save()).is_ok());
    let late = &mut progress_mut(&mut rig, id).late_liability;
    late.as_mut().unwrap().since = 5;
    assert!(load(&rig, &rig.sim.save()).is_err());
}

#[test]
fn a_late_liability_of_a_carriage_with_cargo_aboard_is_refused() {
    let (mut rig, id, _, _) = carrier_fault_rig(0, 4);
    assert!(load(&rig, &rig.sim.save()).is_ok());
    let late = crate::agents::intermediation::LateLiability::since(0);
    progress_mut(&mut rig, id).late_liability = Some(late);
    assert!(load(&rig, &rig.sim.save()).is_err());
}

#[test]
fn a_late_liability_grows_to_the_largest_amount_a_save_may_hold() {
    let (mut rig, id) = late_liability_rig();
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 4;
    let late = |interest: (i64, i64)| {
        let mut late = crate::agents::intermediation::LateLiability::since(4);
        (late.damages_interest, late.penalty_interest) = interest;
        Some(late)
    };
    let (damages, penalty) = (MOST_OWED - 96, MOST_OWED - 10);
    for past in [(damages + 1, 0), (0, penalty + 1), (i64::MAX, i64::MAX)] {
        progress_mut(&mut rig, id).late_liability = late(past);
        assert!(load(&rig, &rig.sim.save()).is_err());
    }
    progress_mut(&mut rig, id).late_liability = late((damages - 1, penalty - 1));
    reload(&mut rig);
    open_week(&mut rig, 5);
    assert_eq!(late_liability(&rig, id), Some((4, damages, penalty)));
    run_carriage(&mut rig, 5);
    let paid = paid_liability(&rig, id).0;
    reload(&mut rig);
    crate::agents::intermediation::custody::begin_transport_return(rig.sim.context_mut(), id);
    let claims = &rig.sim.world().get::<ContractTable>().custody.claims;
    let owed: Vec<_> = claims.iter().map(|claim| claim.remaining()).collect();
    assert_eq!(owed, [MOST_OWED - paid, MOST_OWED]);
    reload(&mut rig);
}

/// A carriage of `carrier_fault_rig` that comes in the last week for a replacement and finds the
/// missing units, 10 less the allowance, for sale there at 4 each. The store has no room for them.
fn last_week_rig(coins: i64, allowance: i32) -> (Rig, i32) {
    let (mut rig, id, _, destination) = carrier_fault_rig(0, 4);
    let good = rig.good;
    let world = &mut rig.sim.context_mut().world;
    let seller = world.get_mut::<GroupTable>().add_wholesaler(destination);
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(u(destination), good).unwrap();
    markets.price[cell] = 4;
    assert!(markets.consign_owned(cell, Account::Group(seller), 10));
    let table = world.get_mut::<ContractTable>();
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.allowance_units = allowance;
    let CarriageIntake::FacilityInput(facility) = table.carriage_progress[&id].intake else {
        unreachable!()
    };
    let store = world.get_mut::<InputStore>();
    store.set_cap(facility as usize, good, 90);
    carrier_coins(&mut rig, id, coins);
    (rig, id)
}

fn replacement_of(rig: &Rig, id: i32) -> Option<i32> {
    let terms = &rig
        .sim
        .world()
        .get::<ContractTable>()
        .intermediation
        .carriage[&id];
    terms.replacement.as_ref().map(|extra| extra.ordered_units)
}

#[test]
fn freight_paid_after_unpaid_damages_buys_no_replacement() {
    for allowance in [0, 2] {
        let (mut rig, id) = last_week_rig(0, allowance);
        run_carriage(&mut rig, 4);
        assert_eq!(paid_liability(&rig, id), (0, 0));
        assert_eq!(replacement_of(&rig, id), None);
        assert_eq!(late_liability(&rig, id), Some((4, 0, 0)));
        reload(&mut rig);
    }
}

/// The carrier lives abroad: it pays the 30 of damages, and the reserve of its currency has only 44
/// of the 50 of freight.
#[test]
fn freight_paid_after_paid_damages_buys_no_replacement() {
    let (mut rig, id) = last_week_rig(35, 0);
    let ctx = rig.sim.context_mut();
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let (Account::Group(carrier), home) = (terms.carrier, terms.currency) else {
        unreachable!()
    };
    let nodes = ctx.services.get::<NodeTable>();
    let mut areas = nodes.continent.iter();
    let abroad = areas.position(|&area| area != home).unwrap();
    let foreign = node_currency(nodes, abroad as i32);
    ctx.world.get_mut::<GroupTable>().node[u(carrier)] = abroad as i32;
    ctx.world
        .get_mut::<CurrencyState>()
        .exchange_rate
        .fill(Fx::ONE);
    let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
    reserves.fill(1_000);
    reserves[u(foreign)] = 44;
    let table = ctx.world.get_mut::<ContractTable>();
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.risk.weekly_penalty_permille = 0;
    let load = table.detailed_carriage.get_mut(&id).unwrap();
    load.deadline_value = Some(DeadlineValue {
        unit_price: 3,
        currency: home,
        to_principal_raw: Fx::ONE_RAW,
    });
    run_carriage(&mut rig, 4);
    let table = rig.sim.world().get::<ContractTable>();
    let progress = &table.carriage_progress[&id];
    let terms = &table.intermediation.carriage[&id];
    assert_eq!((progress.damages_paid, progress.original_paid), (30, 44));
    assert_ne!(terms.status, SettlementStatus::Closed);
    assert_eq!(replacement_of(&rig, id), None);
    reload(&mut rig);
}

#[test]
fn a_liability_that_grows_past_the_largest_amount_can_be_saved() {
    let (mut rig, id) = late_liability_rig();
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = 4;
    let progress = progress_mut(&mut rig, id);
    let late = progress.late_liability.as_mut().unwrap();
    (late.damages_interest, late.penalty_interest) = (MOST_OWED - 96, MOST_OWED - 10);
    reload(&mut rig);
    progress_mut(&mut rig, id).fault_weeks += 5;
    run_carriage(&mut rig, 5);
    let table = rig.sim.world().get::<ContractTable>();
    assert!(table.intermediation.carriage[&id].penalty > 10);
    reload(&mut rig);
}

/// The interest of a save without a deadline value, and damages that only the closing finds.
#[test]
fn a_claim_of_a_closed_carriage_is_never_past_the_largest_amount() {
    let (mut rig, id) = late_liability_rig();
    let table = rig.sim.context_mut().world.get_mut::<ContractTable>();
    table.detailed_carriage.get_mut(&id).unwrap().deadline_value = None;
    let late = progress_mut(&mut rig, id).late_liability.as_mut().unwrap();
    late.damages_interest = MOST_OWED;
    reload(&mut rig);
    crate::agents::intermediation::custody::begin_transport_return(rig.sim.context_mut(), id);
    let claims = &rig.sim.world().get::<ContractTable>().custody.claims;
    assert_eq!(claims[0].remaining(), MOST_OWED);
    reload(&mut rig);
}

#[test]
fn a_save_with_a_penalty_no_carriage_can_owe_is_refused() {
    let (mut rig, id) = late_liability_rig();
    for (penalty, holds) in [
        (MOST_OWED, true),
        (MOST_OWED + 1, false),
        (-1, false),
        (i64::MIN, false),
    ] {
        progress_mut(&mut rig, id).late_liability = None;
        let table = rig.sim.context_mut().world.get_mut::<ContractTable>();
        table.intermediation.carriage.get_mut(&id).unwrap().penalty = penalty;
        assert_eq!(load(&rig, &rig.sim.save()).is_ok(), holds, "{penalty}");
    }
}
