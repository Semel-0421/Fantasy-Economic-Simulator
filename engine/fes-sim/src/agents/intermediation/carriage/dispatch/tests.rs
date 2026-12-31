use super::*;
use crate::agents::cargo::CargoLot;
use crate::agents::facilities::{NewFacility, OWNER_NPC};
use crate::agents::groups::KIND_CARRIER;
use crate::economy::markets::InventoryBasis;
use crate::world::RouteTable;
use fes_core::Fx;

fn order(ctx: &mut SimContext) -> DetailedOrder {
    ctx.services
        .get_mut::<LodState>()
        .detail
        .fill(SimDetail::Detailed as u8);
    let markets = ctx.world.get::<MarketStore>();
    let routes = ctx.services.get::<RouteTable>();
    let roads = ctx.services.get::<RoadDistances>();
    let route = (0..routes.count())
        .find(|&r| {
            routes.from[r] != routes.to[r]
                && markets.market_cell_count[routes.to[r] as usize] > 0
                && roads.turns(routes.from[r], routes.to[r]).is_some()
        })
        .unwrap();
    let (source, destination) = (routes.from[route], routes.to[route]);
    let good = markets.cell_good[markets.market_cell_start[destination as usize] as usize];
    let carrier = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_CARRIER, source, -1, 100, false);
    let rows = ctx.world.get_mut::<AgentTable>();
    let shipper = rows.add(source, OWNER_NPC, 0, MODE_AUTOMATED, 50) as i32;
    let row = rows.add(source, OWNER_NPC, 0, MODE_AUTOMATED, 20);
    rows.group[row] = carrier;
    let source_holder = merchant_holder(shipper);
    ctx.world.get_mut::<CargoTable>().add_lot(
        source_holder,
        good,
        CargoLot::loaded(
            2,
            Some(InventoryBasis {
                book: 17,
                group: None,
                tax: None,
            }),
            source,
        ),
    );
    ctx.world.journal.clear();
    DetailedOrder {
        shipper: Account::Merchant(shipper),
        carrier,
        row: row as i32,
        source_holder,
        destination,
        intake: CarriageIntake::MarketShelf,
        good,
        units: 2,
        unit_price: 9,
        freight: 15,
        risk: RiskTerms {
            allowance_permille: 500,
            deadline_margin: 1,
            replacement_weeks: 2,
            ..RiskTerms::default()
        },
    }
}

fn assert_signed_contract(
    ctx: &SimContext,
    id: i32,
    (row, carrier, shipper): (i32, i32, Account),
    (due, source): (i32, i32),
) {
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    assert_eq!(terms.custodian, Account::Merchant(row));
    assert_eq!(terms.carrier, Account::Group(carrier));
    assert_eq!(terms.owner, shipper);
    assert_eq!(terms.allowance_units, 1);
    assert_eq!(terms.deadline_turn, due + 1);
    assert_eq!(terms.replacement_deadline_turn, due + 3);
    assert_eq!(
        terms.currency,
        node_currency(ctx.services.get::<NodeTable>(), source)
    );
    assert_eq!(shipper.spendable(&ctx.world), Some(35));
    assert_eq!(Account::ContractEscrow(id).spendable(&ctx.world), Some(15));
    assert_eq!(progress.dispatch, id);
    assert_ne!(progress.replacement_dispatch, id);
    assert_eq!(progress.intake, CarriageIntake::MarketShelf);
    assert!(!progress.departed);
    assert_eq!(ctx.world.journal.carriage_links()[&0], [(id, id)]);
}

fn assert_moved_lot(cargo: &CargoTable, id: i32, (row, good): (i32, i32), shipper: Account) {
    let lot = cargo
        .basis_lots()
        .find_map(|(holder, item, lot)| {
            (holder == merchant_holder(row) && item == good && lot.contract_id() == Some(id))
                .then_some(lot)
        })
        .unwrap();
    assert_eq!(
        (lot.units, lot.title(), lot.contract_id()),
        (2, Some(shipper), Some(id))
    );
    assert_eq!(lot.basis.unwrap().book, 17);
    assert_eq!(lot.freight_source(), None);
}

fn assert_held_lots(
    ctx: &SimContext,
    order: &DetailedOrder,
    (holder, carrier): (i32, Account),
    (first, second): (i32, i32),
) {
    let held: Vec<_> = ctx
        .world
        .get::<CargoTable>()
        .basis_lots()
        .filter(|&(at, good, _)| at == holder && good == order.good)
        .map(|(_, _, lot)| {
            (
                lot.units,
                lot.contract_id(),
                lot.title(),
                lot.basis.map(|basis| basis.book),
            )
        })
        .collect();
    assert_eq!(
        held,
        [
            (1, None, None, None),
            (2, Some(first), Some(order.shipper), Some(17)),
            (2, Some(second), Some(order.shipper), None),
            (1, None, Some(carrier), Some(11)),
        ]
    );
}

#[test]
fn signing_funds_freight_and_moves_only_uncommitted_titled_cargo() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let order = order(ctx);
    let destination = order.destination;
    let source = order.shipper.node(&ctx.world);
    let turn = ctx.turn();
    let travel = ctx
        .services
        .get::<RoadDistances>()
        .turns(source, destination)
        .unwrap();
    let row = order.row;
    let carrier = order.carrier;
    let shipper = order.shipper;
    let holder = order.source_holder;
    let good = order.good;
    let id = sign_detailed(ctx, order).unwrap();
    assert_signed_contract(ctx, id, (row, carrier, shipper), (turn + travel, source));
    let cargo = ctx.world.get::<CargoTable>();
    assert_eq!(cargo.quantity_of(holder, good), 0);
    assert_moved_lot(cargo, id, (row, good), shipper);
}

#[test]
fn own_stock_and_each_contract_share_one_destination_and_capacity() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let order = order(ctx);
    let holder = merchant_holder(order.row);
    ctx.world
        .get_mut::<CargoTable>()
        .add_with_basis(holder, order.good, 1, None);
    let room = detailed_load_room(ctx, order.row, order.destination, order.good);
    assert!(room >= 5);
    let mut oversized = order.clone();
    oversized.units = room + 1;
    ctx.world.get_mut::<CargoTable>().add_with_basis(
        order.source_holder,
        order.good,
        oversized.units,
        None,
    );
    assert!(sign_detailed(ctx, oversized).is_err());
    let first = sign_detailed(ctx, order.clone()).unwrap();
    let second = sign_detailed(ctx, order.clone()).unwrap();
    let carrier = Account::Group(order.carrier);
    ctx.world.get_mut::<CargoTable>().add_titled_lot(
        order.source_holder,
        order.good,
        carrier,
        None,
        CargoLot::in_currency(
            1,
            Some(InventoryBasis {
                book: 11,
                group: None,
                tax: None,
            }),
            Some(0),
        ),
    );
    let other_destination = (0..ctx.services.get::<NodeTable>().count() as i32)
        .find(|&node| node != order.destination && node != order.shipper.node(&ctx.world))
        .unwrap();
    assert!(load_own_detailed(
        ctx,
        order.row,
        order.source_holder,
        other_destination,
        order.good,
        1,
        carrier
    )
    .is_err());
    assert_eq!(
        ctx.world
            .get::<CargoTable>()
            .available_title(order.source_holder, order.good, carrier),
        1
    );
    load_own_detailed(
        ctx,
        order.row,
        order.source_holder,
        order.destination,
        order.good,
        1,
        carrier,
    )
    .unwrap();
    assert_eq!(
        detailed_load_room(ctx, order.row, order.destination, order.good),
        room - 5
    );
    assert_eq!(
        detailed_load_room(ctx, order.row, order.shipper.node(&ctx.world), order.good),
        0
    );
    assert_held_lots(ctx, &order, (holder, carrier), (first, second));
}

#[test]
fn invalid_intake_cash_cargo_and_group_leave_no_partial_signing() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let order = order(ctx);
    let receiver = ctx.world.get_mut::<FacilityTable>().add(NewFacility {
        node: order.destination,
        def_index: 0,
        owner: OWNER_NPC,
        mode: MODE_AUTOMATED,
        level: 1,
        efficiency: Fx::ONE,
        cash: 0,
        method: 1,
        method_turn: -1,
    }) as i32;
    let mut wrong_intake = order.clone();
    wrong_intake.intake = CarriageIntake::FacilityInput(receiver);
    let mut wrong_cash = order.clone();
    wrong_cash.freight = 51;
    let mut wrong_cargo = order.clone();
    wrong_cargo.units = 3;
    let mut wrong_carrier = order.clone();
    wrong_carrier.carrier = -1;
    for candidate in [wrong_intake, wrong_cash, wrong_cargo, wrong_carrier] {
        assert!(sign_detailed(ctx, candidate).is_err());
    }
    assert_eq!(order.shipper.spendable(&ctx.world), Some(50));
    assert!(ctx.world.journal.records().is_empty());
    let table = ctx.world.get::<ContractTable>();
    assert!(table.detailed_carriage.is_empty());
    assert!(table.intermediation.escrows.is_empty());
    assert_eq!(
        ctx.world
            .get::<CargoTable>()
            .quantity_of(order.source_holder, order.good),
        2
    );
}
