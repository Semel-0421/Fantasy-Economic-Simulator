//! Which ended agreements the quarter-end sweep clears, and what holds one back.
use super::clear_finished;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::contract_system::tests::supply_between;
use crate::agents::intermediation::custody::{CarriageReturn, ClaimCause};
use crate::agents::intermediation::{
    AggregateCarriage, CarriageAssignment, CarriageIntake, CarriageProgress, CarriageTerms,
    CarriageTollArrear, Debt, DebtKind, Escrow, RiskTerms, SettlementStatus, Shipment,
    SupplyDispatch,
};
use crate::agents::{AgentTable, CargoTable, ContractTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::RoadDistances;
use crate::{SimContext, Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::FileDataSource;

const CLOSE: i32 = WEEKS_PER_QUARTER - 1;
const ROW: i32 = 0;

fn start() -> Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    SimulationBuilder::from_data(&source, 1)
        .and_then(SimulationBuilder::build)
        .unwrap()
}

/// The start world at the last week of its first quarter.
fn world() -> Simulation {
    let mut sim = start();
    sim.context_mut().world.get_mut::<SimClock>().turn = CLOSE;
    sim
}

/// A supply lane whose road takes more than a week: its ID and both nodes.
fn supply(ctx: &mut SimContext) -> (i32, i32, i32) {
    let markets = ctx.world.get::<MarketStore>();
    let roads = ctx.services.get::<RoadDistances>();
    let node = |cell| markets.market_for_cell(cell);
    let lane = (0..markets.cell_count())
        .flat_map(|from| (0..markets.cell_count()).map(move |to| (from, to)))
        .find(|&(from, to)| {
            markets.cell_good[from] == markets.cell_good[to]
                && roads
                    .turns(node(to), node(from))
                    .is_some_and(|weeks| (2..WEEKS_PER_QUARTER).contains(&weeks))
        })
        .unwrap();
    let (from, to) = (node(lane.0), node(lane.1));
    let (_, _, id) = supply_between(ctx, lane, 4, CLOSE + 40, 0);
    (id, from, to)
}

/// An aggregate carriage closed at the quarter's last week, present in every map; its ID.
fn closed_carriage(ctx: &mut SimContext, shipper: Account, carrier: Account) -> i32 {
    let (supply, origin, destination) = supply(ctx);
    let table = ctx.world.get_mut::<ContractTable>();
    let state = &mut table.intermediation;
    let [id, replacement_dispatch] = [(); 2].map(|()| state.allocate_contract_id());
    state.carriage.insert(
        id,
        CarriageTerms {
            shipper,
            owner: shipper,
            carrier,
            custodian: carrier,
            lot: id,
            signed_units: 5,
            delivered_units: 5,
            losses: Vec::new(),
            allowance_units: 0,
            deadline_turn: CLOSE,
            replacement_deadline_turn: CLOSE,
            unit_price: 10,
            freight: 8,
            currency: 0,
            risk: RiskTerms::default(),
            replacement: None,
            penalty: 0,
            status: SettlementStatus::Closed,
            settlements: Vec::new(),
            closed_turn: Some(CLOSE),
        },
    );
    let escrow = Escrow {
        principal: shipper,
        currency: 0,
        node: origin,
        balance: 0,
    };
    state.escrows.insert(id, escrow);
    let shipment = Shipment {
        contract: id,
        lot: id,
        owner: shipper,
        facility_title: None,
        agency: None,
        carrying_row: ROW,
        weight: 5,
        dispatch_turn: CLOSE - 2,
        arrival_turn: CLOSE,
        reserved_capacity: 0,
        units: 0,
        loss_applied: 0,
    };
    state.shipments.insert(id, shipment);
    let dispatch = SupplyDispatch {
        shipment: id,
        dispatch_turn: CLOSE - 2,
        units: 5,
    };
    let terms = state.supply.get_mut(&supply).unwrap();
    terms.dispatch_schedule.push(dispatch);
    let assignment = CarriageAssignment {
        row: ROW,
        destination,
        good: 0,
        deadline_value: None,
        replacement_losses: Vec::new(),
    };
    table.detailed_carriage.insert(id, assignment);
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, id, replacement_dispatch);
    progress.departed = true;
    table.carriage_progress.insert(id, progress);
    let load = AggregateCarriage {
        source_holder: merchant_holder(ROW),
        origin,
        replacement_ready: None,
    };
    table.aggregate_carriage.insert(id, load);
    let returned = CarriageReturn {
        close_turn: CLOSE,
        original_held: 2,
        replacement_held: 0,
        original_returned: 2,
        replacement_returned: 0,
        claim_units: 0,
    };
    table.custody.returns.insert(id, returned);
    table
        .custody
        .add_claim(id, ClaimCause::Delay, debt(DebtKind::Shipper));
    table.custody.claims.last_mut().unwrap().paid = 3;
    id
}

fn debt(kind: DebtKind) -> Debt {
    Debt {
        debtor: Account::Group(1),
        creditor: Account::Group(0),
        currency: 0,
        kind,
        accrual_turn: CLOSE,
        row: Some(ROW),
        outstanding: 3,
    }
}

fn outside_carriage(ctx: &mut SimContext) -> i32 {
    closed_carriage(ctx, Account::Group(0), Account::Group(1))
}

fn table(ctx: &SimContext) -> &ContractTable {
    ctx.world.get()
}

/// How many places of the table still name the carriage.
fn places(ctx: &SimContext, id: i32) -> usize {
    let table = table(ctx);
    let state = &table.intermediation;
    let legs = state
        .supply
        .values()
        .flat_map(|terms| &terms.dispatch_schedule);
    [
        state.carriage.contains_key(&id),
        state.escrows.contains_key(&id),
        state.shipments.values().any(|load| load.contract == id),
        table.detailed_carriage.contains_key(&id),
        table.carriage_progress.contains_key(&id),
        table.aggregate_carriage.contains_key(&id),
        table.custody.returns.contains_key(&id),
        table
            .custody
            .claims
            .iter()
            .any(|claim| claim.contract == id),
        legs.into_iter().any(|leg| leg.shipment == id),
    ]
    .into_iter()
    .filter(|&named| named)
    .count()
}

fn at_close_of(ctx: &mut SimContext, quarter: i32) {
    ctx.world.get_mut::<SimClock>().turn = CLOSE + quarter * WEEKS_PER_QUARTER;
}

fn reload(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap()
}

#[test]
fn a_finished_carriage_leaves_every_map_and_its_id_is_not_given_again() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = outside_carriage(ctx);
    assert_eq!(places(ctx, id), 9);
    let next = table(ctx).intermediation.next_contract_id;
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 0);
    assert_eq!(table(ctx).intermediation.next_contract_id, next);
}

#[test]
fn the_sweep_waits_for_the_end_of_the_quarter() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = outside_carriage(ctx);
    ctx.world.get_mut::<SimClock>().turn = CLOSE + 1;
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 9);
}

#[test]
fn a_carriage_with_an_unpaid_toll_stays_until_it_is_paid() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = outside_carriage(ctx);
    let tolls = |ctx: &mut SimContext, arrears| {
        let table = ctx.world.get_mut::<ContractTable>();
        table.carriage_progress.get_mut(&id).unwrap().toll_arrears = arrears;
    };
    let arrear = CarriageTollArrear {
        dispatch: id,
        debt: debt(DebtKind::Toll),
    };
    tolls(ctx, vec![arrear]);
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 9);
    tolls(ctx, Vec::new());
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 0);
}

#[test]
fn a_carriage_with_unpaid_freight_or_an_open_claim_stays_until_both_are_settled() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = outside_carriage(ctx);
    let books = ctx.world.get_mut::<ContractTable>();
    books.earned_freight_unpaid.insert(id, 1);
    books.custody.claims[0].paid = 2;
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 9);
    let books = ctx.world.get_mut::<ContractTable>();
    books.earned_freight_unpaid.clear();
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 9);
    let books = ctx.world.get_mut::<ContractTable>();
    books.custody.claims[0].paid = 3;
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 0);
}

#[test]
fn an_own_carriage_stays_while_its_row_is_on_the_way_back() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = closed_carriage(ctx, Account::Group(0), Account::Group(0));
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 9);
    at_close_of(ctx, 1);
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 0);
}

#[test]
fn a_detailed_own_carriage_stays_until_its_empty_return_is_recorded() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = closed_carriage(ctx, Account::Group(0), Account::Group(0));
    ctx.world
        .get_mut::<ContractTable>()
        .aggregate_carriage
        .clear();
    at_close_of(ctx, 1);
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 8);
    let table = ctx.world.get_mut::<ContractTable>();
    table.carriage_progress.get_mut(&id).unwrap().last_step = Some(CLOSE + 2);
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 0);
}

#[test]
fn a_carriage_stays_while_cargo_names_it() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = outside_carriage(ctx);
    let node = ctx.world.get::<AgentTable>().node[ROW as usize];
    let lot = CargoLot::loaded(2, None, node).with_carriage_title(Account::Group(0), id, false);
    let holder = merchant_holder(ROW);
    ctx.world.get_mut::<CargoTable>().add_lot(holder, 0, lot);
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 9);
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.take_carriage_leg(holder, 0, id, false, 2);
    clear_finished(ctx);
    assert_eq!(places(ctx, id), 0);
}

#[test]
fn a_save_with_piled_up_finished_carriages_loads_and_is_cleared() {
    let mut sim = world();
    let ids: Vec<i32> = (0..3)
        .map(|_| outside_carriage(sim.context_mut()))
        .collect();
    let mut sim = reload(&sim);
    let ctx = sim.context_mut();
    assert!(ids.iter().all(|&id| places(ctx, id) == 9));
    clear_finished(ctx);
    assert!(ids.iter().all(|&id| places(ctx, id) == 0));
    reload(&sim);
}

/// Takes the only supply lane off the standing contracts; its ID.
fn end_supply(ctx: &mut SimContext) -> i32 {
    let table = ctx.world.get_mut::<ContractTable>();
    let id = *table.intermediation.supply_ids.last().unwrap();
    table.remove_row_swap_back(table.count() - 1);
    id
}

#[test]
fn an_ended_supply_goes_with_its_last_leg() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let leg = closed_carriage(ctx, Account::Group(0), Account::Group(0));
    let supply = end_supply(ctx);
    let listed = |ctx: &SimContext| table(ctx).intermediation.supply.contains_key(&supply);
    clear_finished(ctx);
    assert_eq!((places(ctx, leg), listed(ctx)), (9, true));
    at_close_of(ctx, 1);
    clear_finished(ctx);
    assert_eq!((places(ctx, leg), listed(ctx)), (0, false));
}

#[test]
fn a_standing_supply_stays_without_a_leg() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let (supply, _, _) = supply(ctx);
    clear_finished(ctx);
    assert!(table(ctx).intermediation.supply.contains_key(&supply));
}
