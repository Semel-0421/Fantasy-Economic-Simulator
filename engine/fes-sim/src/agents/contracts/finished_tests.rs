//! Which ended agreements the quarter-end sweep clears, and what holds one back.
use super::clear_finished;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::contract_system::tests::supply_between;
use crate::agents::intermediation::custody::{CarriageReturn, ClaimCause};
use crate::agents::intermediation::{
    AgencyShelf, AgencyTerms, AggregateCarriage, CarriageAssignment, CarriageIntake,
    CarriageProgress, CarriageTerms, CarriageTollArrear, Debt, DebtKind, Escrow, LoadingState,
    RiskTerms, SettlementStatus, Shipment, SupplyDispatch,
};
use crate::agents::{AgentTable, CargoTable, ContractTable, GroupTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::stats::aggregate::foreign_eliminations;
use crate::stats::{transfer, Account, TransferKind};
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

fn closed_terms(id: i32, shipper: Account, carrier: Account) -> CarriageTerms {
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
    }
}

fn unloaded_shipment(id: i32, shipper: Account) -> Shipment {
    Shipment {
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
    }
}

/// An aggregate carriage closed at the quarter's last week, present in every map; its ID.
fn closed_carriage(ctx: &mut SimContext, shipper: Account, carrier: Account) -> i32 {
    let (supply, origin, destination) = supply(ctx);
    let table = ctx.world.get_mut::<ContractTable>();
    let state = &mut table.intermediation;
    let [id, replacement_dispatch] = [(); 2].map(|()| state.allocate_contract_id());
    state
        .carriage
        .insert(id, closed_terms(id, shipper, carrier));
    let escrow = Escrow {
        principal: shipper,
        currency: 0,
        node: origin,
        balance: 0,
    };
    state.escrows.insert(id, escrow);
    state.shipments.insert(id, unloaded_shipment(id, shipper));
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

/// The quarter that stays readable can name the escrow of a carriage cleared right after its close.
#[test]
fn the_kept_quarter_refuses_to_judge_a_cleared_escrow() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = outside_carriage(ctx);
    let (payer, escrow) = (Account::Group(0), Account::ContractEscrow(id));
    let world = &mut ctx.world;
    transfer(world, Account::Genesis, payer, 1, TransferKind::Seeding);
    transfer(world, payer, escrow, 1, TransferKind::Deposit);
    let start = world.journal.records().len();
    let reserve = Account::InternationalReserve(0);
    let kind = TransferKind::CarriageFreight;
    assert_eq!(transfer(world, escrow, reserve, 1, kind), 1);
    world.journal.link_foreign(0, 1, start);
    crate::pipeline::finish_turn(ctx).unwrap();
    assert_eq!(places(ctx, id), 0);
    let closed = ctx.world.journal_archive.read_period(CLOSE);
    let error = foreign_eliminations(ctx, &closed.unwrap().unwrap()).unwrap_err();
    assert!(error.to_string().contains("cleared escrow"), "{error}");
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

/// A closed agency that ordered `transport`, with an unpaid penalty; its ID.
fn closed_agency(ctx: &mut SimContext, transport: Option<i32>) -> i32 {
    let table = ctx.world.get_mut::<ContractTable>();
    let id = table.intermediation.allocate_contract_id();
    let terms = AgencyTerms {
        lot: id,
        agent_row: ROW,
        transport_contract: transport,
        shipment: None,
        carrying_row: None,
        loading: LoadingState::Unloaded,
        consignor: Account::Group(0),
        custodian: Account::Group(1),
        destination: 0,
        eta: CLOSE,
        signed_turn: 0,
        end_turn: CLOSE,
        original_units: 5,
        unit_floor: 1,
        minimum_units: 0,
        minimum_revenue: 0,
        currency: 0,
        commission_permille: 0,
        risk: RiskTerms::default(),
        penalty: 3,
        waived: false,
        excluded_weeks: Vec::new(),
        recalls: 0,
        losses: Vec::new(),
        cash_compensated_units: 0,
        sales: Vec::new(),
        commission_balance: 0,
        penalty_balance: 3,
        closed_turn: Some(CLOSE),
        commission_since: None,
    };
    table.intermediation.agencies.insert(id, terms);
    let shelf = AgencyShelf {
        good: 0,
        arrived: None,
        returned: 5,
        storage_withheld: 0,
        reimbursement_due: 0,
        reimbursement_paid: 0,
    };
    table.agency_shelf.insert(id, shelf);
    let claim = debt(DebtKind::Consignor);
    table
        .custody
        .add_claim(id, ClaimCause::AgencyPenalty, claim);
    id
}

fn agency_places(ctx: &SimContext, id: i32) -> [bool; 3] {
    let table = table(ctx);
    let mut claims = table.custody.claims.iter();
    [
        table.intermediation.agencies.contains_key(&id),
        table.agency_shelf.contains_key(&id),
        claims.any(|claim| claim.contract == id),
    ]
}

#[test]
fn an_ended_agency_goes_with_its_carriage_once_its_claim_is_settled() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let transport = outside_carriage(ctx);
    let id = closed_agency(ctx, Some(transport));
    clear_finished(ctx);
    assert_eq!(
        (agency_places(ctx, id), places(ctx, transport)),
        ([true; 3], 9)
    );
    let claims = &mut ctx.world.get_mut::<ContractTable>().custody.claims;
    claims.last_mut().unwrap().paid = 3;
    clear_finished(ctx);
    assert_eq!(
        (agency_places(ctx, id), places(ctx, transport)),
        ([false; 3], 0)
    );
}

#[test]
fn an_ended_agency_stays_while_its_carriage_is_open() {
    let mut sim = world();
    let ctx = sim.context_mut();
    let transport = outside_carriage(ctx);
    let id = closed_agency(ctx, Some(transport));
    let table = ctx.world.get_mut::<ContractTable>();
    table.custody.claims.clear();
    let terms = table.intermediation.carriage.get_mut(&transport).unwrap();
    (terms.status, terms.closed_turn) = (SettlementStatus::Open, None);
    clear_finished(ctx);
    assert_eq!(agency_places(ctx, id), [true, true, false]);
}

/// The turns in which the carriages still listed as closed were closed.
fn closed_turns(sim: &Simulation) -> Vec<i32> {
    let carriage = &table(sim.context()).intermediation.carriage;
    let closed = carriage.values().filter_map(|terms| terms.closed_turn);
    closed.collect()
}

#[test]
fn closed_carriages_do_not_pile_up_over_three_years() {
    let mut sim = start();
    let mut seen = 0;
    for turn in 1..=3 * WEEKS_PER_YEAR {
        sim.step().unwrap();
        let closed = closed_turns(&sim);
        seen = seen.max(closed.len());
        if turn % WEEKS_PER_QUARTER == 0 {
            let old = closed.iter().filter(|&&at| at < turn - WEEKS_PER_QUARTER);
            assert_eq!(
                old.count(),
                0,
                "left from an earlier quarter at turn {turn}"
            );
        }
    }
    assert!(seen > 0, "the run closes carriages");
}

#[test]
fn a_reload_before_the_sweep_plays_on_like_the_original() {
    let mut sim = start();
    while closed_turns(&sim).is_empty() {
        sim.step().unwrap();
    }
    let mut loaded = reload(&sim);
    for _ in 0..=WEEKS_PER_QUARTER {
        sim.step().unwrap();
        loaded.step().unwrap();
    }
    assert!(sim.save() == loaded.save(), "the saves differ");
}

/// Interest is no part of the penalty or the storage costs: their records keep to what was agreed.
#[test]
fn interest_paid_on_an_agencys_claims_stays_out_of_its_terms() {
    const OWED: i64 = 10_000;
    let mut sim = world();
    let ctx = sim.context_mut();
    let id = closed_agency(ctx, None);
    let contracts = ctx.world.get_mut::<ContractTable>();
    let terms = contracts.intermediation.agencies.get_mut(&id).unwrap();
    (terms.penalty, terms.penalty_balance) = (OWED, OWED);
    contracts
        .agency_shelf
        .get_mut(&id)
        .unwrap()
        .reimbursement_due = OWED;
    contracts.custody.claims.clear();
    for cause in [ClaimCause::AgencyPenalty, ClaimCause::Storage] {
        let claim = Debt {
            outstanding: OWED,
            accrual_turn: CLOSE - 1,
            ..debt(DebtKind::Consignor)
        };
        contracts.custody.add_claim(id, cause, claim);
    }
    let config = &ctx.services.database.config;
    crate::agents::intermediation::interest::grow_late_debts(&mut ctx.world, config);
    let figures = |ctx: &SimContext| {
        let table = table(ctx);
        let claims = table.custody.claims.iter();
        (
            table.intermediation.agencies[&id].penalty_balance,
            table.agency_shelf[&id].reimbursement_paid,
            claims.map(|claim| claim.remaining()).collect::<Vec<_>>(),
        )
    };
    let fund = |ctx: &mut SimContext, coins| {
        ctx.world.get_mut::<GroupTable>().cash[1] = coins;
        crate::agents::intermediation::custody::settle_memberless_estate(ctx, 1);
    };
    fund(ctx, 10);
    assert_eq!(figures(ctx), (OWED, 0, vec![OWED + 9, OWED + 19]));
    fund(ctx, 3 * OWED);
    assert_eq!(figures(ctx), (0, OWED, vec![0, 0]));
}
