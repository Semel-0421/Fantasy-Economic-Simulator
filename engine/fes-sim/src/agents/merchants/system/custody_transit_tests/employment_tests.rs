use super::*;
use crate::economy::markets::InventoryBasis;
use crate::world::NodeTolls;

struct RouteInputs {
    routes: RouteTable,
    roads: RoadDistances,
    toll_map: MapDef,
    detail: SimDetail,
}

impl RouteInputs {
    fn new(ctx: &SimContext, map: &MapDef, tolled: i32, detail: SimDetail) -> Self {
        let mut toll_map = map.clone();
        for node in &mut toll_map.nodes {
            node.tariff_permille = if node.key == ctx.services.get::<NodeTable>().key_of(tolled) {
                100
            } else {
                0
            };
            node.specialty_surcharge_permille = 0;
        }
        Self {
            routes: ctx.services.get::<RouteTable>().clone(),
            roads: ctx.services.get::<RoadDistances>().clone(),
            toll_map,
            detail,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        *ctx.services.get_mut::<RouteTable>() = self.routes.clone();
        *ctx.services.get_mut::<RoadDistances>() = self.roads.clone();
        ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
        ctx.services
            .get_mut::<LodState>()
            .detail
            .fill(self.detail as u8);
        let tolls = NodeTolls::new(
            &self.toll_map,
            ctx.services.get::<NodeTable>(),
            &ctx.services.database.config,
        )
        .unwrap();
        *ctx.services.get_mut::<NodeTolls>() = tolls;
        ctx.world
            .get_mut::<crate::agents::PolicyState>()
            .toll_step
            .fill(0);
    }
}

fn toll_payments(world: &crate::WorldState) -> Vec<(Account, i64)> {
    world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == TransferKind::ShipperToll)
        .map(|record| (record.payer, record.amount))
        .collect()
}

#[test]
fn facility_direct_keeps_title_clock_and_toll_owner_across_reload() {
    use crate::agents::cargo::warehouse_holder;
    use crate::agents::intermediation::carriage::{direct_facility_room, dispatch_facility_direct};
    use crate::agents::intermediation::Employment;
    use crate::agents::FacilityTable;

    for detail in [SimDetail::Detailed, SimDetail::Aggregate] {
        let mut rig = DispatchRig::new();
        let (destination, good) = rig.destinations[0];
        let owner = Account::Facility(0);
        let holder = warehouse_holder(0);
        let ctx = rig.sim.context_mut();
        let inputs = RouteInputs::new(ctx, &rig.map, destination, detail);
        let cell = ctx
            .world
            .get::<MarketStore>()
            .try_find_cell(destination as usize, good)
            .unwrap();
        inputs.apply(ctx);
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.mode.fill(0);
        agents.mode[rig.row as usize] = MODE_AUTOMATED;
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.group[0] = rig.carrier;
        facilities.node[0] = rig.origin;
        facilities.cash[0] = 1_000;
        ctx.world.get_mut::<MarketStore>().price[cell] = 100;
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                rig.row,
                Employment {
                    employer: rig.carrier,
                    pre_hire_group: None,
                },
            );
        ctx.world.get_mut::<CargoTable>().add_lot(
            holder,
            good,
            CargoLot::in_currency(2, None, None).with_delivery_title(owner),
        );
        assert!(direct_facility_room(ctx, rig.row, 0, rig.origin, destination, good) >= 2);
        dispatch_facility_direct(ctx, rig.row, 0, holder, destination, good, 2).unwrap();
        assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, owner), 0);
        assert_eq!(
            ctx.world
                .get::<CargoTable>()
                .available_title(merchant_holder(rig.row), good, owner),
            2
        );

        rig.restore();
        inputs.apply(rig.sim.context_mut());
        rig.run(1);
        let world = rig.sim.world();
        assert_eq!(toll_payments(world), [(owner, 20)]);
        assert_eq!(world.get::<FacilityTable>().cash[0], 980);
        assert_eq!(world.get::<MarketStore>().owned_by(cell, owner), 0);
        assert_eq!(world.get::<AgentTable>().arrival_turn[rig.row as usize], 3);

        rig.restore();
        inputs.apply(rig.sim.context_mut());
        rig.run(2);
        assert_eq!(
            rig.sim.world().get::<MarketStore>().owned_by(cell, owner),
            0
        );
        rig.run(3);
        let world = rig.sim.world();
        assert_eq!(world.get::<MarketStore>().owned_by(cell, owner), 2);
        assert_eq!(world.get::<FacilityTable>().cash[0], 980);
        assert!(world
            .get::<ContractTable>()
            .intermediation
            .shipments
            .is_empty());
    }
}

#[test]
fn aggregate_dispatch_accrues_hired_route_fee_and_travel_upkeep_once() {
    use crate::agents::intermediation::{DebtKind, Employment};

    let mut rig = DispatchRig::new();
    let id = rig.sign(0, 5, 10);
    let ctx = rig.sim.context_mut();
    ctx.services.get_mut::<RouteTable>().base_fee.fill(3);
    ctx.world.get_mut::<GroupTable>().cash[rig.carrier as usize] = 0;
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .employment
        .insert(
            rig.row,
            Employment {
                employer: rig.carrier,
                pre_hire_group: None,
            },
        );

    rig.run(0);
    let ctx = rig.sim.context();
    let table = ctx.world.get::<ContractTable>();
    let recipient = Account::Households(ctx.world.household_account_node(rig.origin));
    let debt: Vec<_> = table
        .intermediation
        .debts
        .iter()
        .filter(|debt| debt.row == Some(rig.row))
        .collect();
    let [fee, upkeep] = debt[..] else {
        panic!("expected one route fee and one upkeep payable")
    };
    assert_eq!(fee.kind, DebtKind::EmployerRouteFee);
    assert!(fee.outstanding >= 3);
    assert_eq!(
        (upkeep.kind, upkeep.outstanding),
        (DebtKind::EmployerUpkeep, 4)
    );
    for debt in [fee, upkeep] {
        assert_eq!(debt.debtor, Account::Group(rig.carrier));
        assert_eq!(debt.creditor, recipient);
        assert_eq!(
            debt.currency,
            ctx.services.get::<NodeTable>().continent[rig.origin as usize]
        );
        assert_eq!(debt.accrual_turn, 0);
    }
    assert_eq!(table.intermediation.shipments[&id].arrival_turn, 2);
    rig.restore();
    rig.run(1);
    assert_eq!(
        rig.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .debts
            .iter()
            .filter(|debt| debt.row == Some(rig.row))
            .count(),
        2
    );
}

fn assert_waits_for_intake(rig: &mut DispatchRig, detail: SimDetail, good: i32, destination: i32) {
    let row = rig.row as usize;
    let holder = merchant_holder(rig.row);
    rig.run(0);
    assert_eq!(rig.sim.world().get::<AgentTable>().node[row], rig.origin);
    assert_eq!(
        rig.sim
            .world()
            .get::<CargoTable>()
            .quantity_of(holder, good),
        6
    );
    rig.run(1);
    assert_eq!(rig.sim.world().get::<AgentTable>().node[row], destination);
    assert_eq!(
        rig.sim.world().get::<AgentTable>().destination[row],
        destination
    );
    assert_eq!(
        rig.sim
            .world()
            .get::<CargoTable>()
            .quantity_of(holder, good),
        6
    );
    if detail == SimDetail::Aggregate {
        assert_eq!(
            rig.sim
                .world()
                .journal
                .records()
                .iter()
                .filter(|entry| entry.payer == Account::Merchant(rig.row)
                    && entry.kind == TransferKind::Upkeep)
                .map(|entry| (entry.turn, entry.amount))
                .collect::<Vec<_>>(),
            [(0, 2)]
        );
    }
}

type OwnedLot = (Account, i32, Option<InventoryBasis>, Option<i32>);

fn owned_lots(world: &crate::WorldState, cell: usize, owners: [Account; 2]) -> Vec<OwnedLot> {
    world
        .get::<MarketStore>()
        .titled_lots()
        .filter_map(|(index, lot)| {
            (cell == index && owners.contains(&lot.owner)).then_some((
                lot.owner,
                lot.units,
                lot.basis,
                lot.basis_currency,
            ))
        })
        .collect()
}

#[test]
fn titled_direct_load_waits_for_intake_and_keeps_owners_and_basis_after_exit() {
    for detail in [SimDetail::Detailed, SimDetail::Aggregate] {
        let mut rig = DispatchRig::new();
        let (destination, good) = rig.destinations[0];
        let row = rig.row as usize;
        let holder = merchant_holder(rig.row);
        let employer = Account::Group(rig.carrier);
        let facility = Account::Facility(0);
        let filler = Account::Merchant(rig.shipper);
        let ctx = rig.sim.context_mut();
        ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
        ctx.world.get_mut::<crate::agents::FacilityTable>().group[0] = rig.carrier;
        let currency = ctx.services.get::<NodeTable>().continent[rig.origin as usize];
        let market = ctx.world.get_mut::<MarketStore>();
        let cell = market.try_find_cell(destination as usize, good).unwrap();
        let fill = market.consign_room(cell);
        assert!(market.consign_owned(cell, filler, fill));
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.mode.fill(0);
        agents.mode[row] = MODE_AUTOMATED;
        agents.destination[row] = destination;
        agents.arrival_turn[row] = 1;
        let cargo = ctx.world.get_mut::<CargoTable>();
        let basis = InventoryBasis::tax_only(rig.carrier, i128::from(Fx::ONE_RAW) * 30);
        for (owner, units) in [(employer, 3), (facility, 2)] {
            cargo.add_lot(
                holder,
                good,
                CargoLot::in_currency(units, Some(basis), Some(currency))
                    .with_delivery_title(owner)
                    .with_loading_node(rig.origin),
            );
        }
        cargo.add_lot(
            holder,
            good,
            CargoLot::loaded(1, None, rig.origin)
                .with_delivery_title(Account::Households(rig.origin)),
        );

        assert_waits_for_intake(&mut rig, detail, good, destination);

        rig.restore();
        let ctx = rig.sim.context_mut();
        ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
        let independent = ctx.world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            rig.origin,
            -1,
            0,
            false,
        );
        ctx.world.get_mut::<AgentTable>().group[row] = independent;
        assert_eq!(
            ctx.world
                .get_mut::<MarketStore>()
                .withdraw_owned(cell, filler, fill),
            fill
        );
        rig.run(2);
        let world = rig.sim.world();
        assert_eq!(world.get::<AgentTable>().destination[row], -1);
        assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 1);
        let lots = owned_lots(world, cell, [employer, facility]);
        assert_eq!(
            lots,
            [
                (employer, 3, Some(basis), Some(currency)),
                (facility, 2, Some(basis), Some(currency))
            ]
        );
    }
}
