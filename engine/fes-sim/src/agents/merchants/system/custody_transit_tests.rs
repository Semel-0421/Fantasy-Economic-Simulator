use super::*;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::Shipment;
use crate::agents::ContractTable;
use crate::stats::Account;
use crate::{SimClock, SimulationBuilder};
use fes_core::{testing::written_roads_data_dir, Fx, SimDetail};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

#[test]
fn outstanding_shipments_reserve_capacity_in_consecutive_weeks() {
    let source = FileDataSource::new(written_roads_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 2;
    let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context_mut();
    ctx.services
        .get_mut::<LodState>()
        .detail
        .fill(SimDetail::Aggregate as u8);
    let agents = ctx.world.get::<AgentTable>();
    let row = (0..agents.count())
        .find(|&row| agents.destination[row] < 0 && agents.mode[row] == MODE_AUTOMATED)
        .unwrap();
    let node = agents.node[row] as usize;
    let statics = Statics::new(ctx);
    let traits = MerchantTraitTable::new(&ctx.services.database.config);
    let mut pool = Pool::default();
    let row_capacity = |pool: &Pool| {
        pool.carriers[node]
            .iter()
            .find(|&&(candidate, _)| candidate == row)
            .unwrap()
            .1
    };
    pool.pool_idle_groups(ctx, &traits, &statics);
    let opening = row_capacity(&pool);
    assert!(opening > 15);
    let turn = ctx.turn();
    let shipments = &mut ctx
        .world
        .get_mut::<ContractTable>()
        .intermediation
        .shipments;
    for (id, weight) in [(1, 6), (2, 9)] {
        shipments.insert(
            id,
            Shipment {
                contract: id,
                lot: id,
                owner: Account::Households(node as i32),
                facility_title: None,
                agency: None,
                carrying_row: row as i32,
                weight,
                dispatch_turn: turn,
                arrival_turn: turn + 3,
                reserved_capacity: weight,
                units: 1,
                loss_applied: 0,
            },
        );
    }
    for week in [turn + 1, turn + 2] {
        ctx.world.get_mut::<SimClock>().turn = week;
        pool.pool_idle_groups(ctx, &traits, &statics);
        assert_eq!(row_capacity(&pool), opening - 15, "week {week}");
    }
}

#[test]
fn bankrupt_carrier_returns_client_stock_without_recapitalization() {
    let mut rig = DispatchRig::new();
    rig.sim
        .context_mut()
        .services
        .get_mut::<LodState>()
        .detail
        .fill(SimDetail::Detailed as u8);
    let id = rig.sign(0, 10, 100);
    rig.leave_carrier();
    let owner = Account::Merchant(rig.shipper);
    let good = rig.destinations[0].1;
    let holder = merchant_holder(rig.row);
    let row = rig.row as usize;
    let borrower = crate::agents::bank_npc::merchant_borrower(rig.row);
    let ctx = rig.sim.context_mut();
    ctx.world
        .get_mut::<CargoTable>()
        .add_lot(holder, good, CargoLot::loaded(3, None, rig.origin));
    ctx.world.get_mut::<AgentTable>().cash[row] = -1_000_000;
    ctx.world.get_mut::<GroupTable>().cash[rig.carrier as usize] = 0;

    // A loan no longer keeps the clients waiting.
    let loans = ctx.world.get_mut::<crate::agents::NpcLoanTable>();
    loans.add(borrower, 0, 10, 10);
    go_bankrupt_all(ctx, [(row, BankruptcyCause::OwnDebt)]);
    assert_eq!(ctx.world.get::<CargoTable>().quantity_of(holder, good), 0);
    let loans = ctx.world.get::<crate::agents::NpcLoanTable>();
    assert_eq!(loans.find(borrower), None);

    let markets = ctx.world.get::<MarketStore>();
    let cell = markets.try_find_cell(rig.origin as usize, good).unwrap();
    assert_eq!(markets.owned_by(cell, owner), 10);
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    assert_eq!(terms.delivered_units, 0);
    assert_eq!(terms.status, SettlementStatus::Closed);
    assert_eq!(table.carriage_progress[&id].original_paid, 0);
    assert_eq!(table.carriage_progress[&id].original_refunded, 100);
    assert_eq!(table.intermediation.escrows[&id].balance, 0);
    assert!(ctx.world.get::<AgentTable>().cash[row] <= 0);
}

#[path = "custody_transit_tests/employment_tests.rs"]
mod employment_tests;
#[path = "custody_transit_tests/maker_tests.rs"]
mod maker_tests;
#[path = "custody_transit_tests/order_tests.rs"]
mod order_tests;

#[path = "custody_transit_tests/insolvency_tests.rs"]
mod insolvency;

#[path = "custody_transit_tests/sovereign_replacement_tests.rs"]
mod sovereign_replacement_tests;

use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_PRIVATE_ENTERPRISE};
use crate::agents::intermediation::carriage::dispatch::{
    sign_aggregate, sign_detailed, DetailedOrder,
};
use crate::agents::intermediation::{CarriageIntake, Loss, LossCause, RiskTerms, SettlementStatus};
use crate::agents::CargoTable;
use crate::stats::TransferKind;
use crate::Simulation;

struct DispatchRig {
    sim: Simulation,
    database: GameDatabase,
    map: MapDef,
    system: MerchantSystem,
    origin: i32,
    destinations: [(i32, i32); 2],
    row: i32,
    carrier: i32,
    shipper: i32,
}

impl DispatchRig {
    fn new() -> Self {
        Self::build_with(SimulationBuilder::build, |_, _| true)
    }

    fn seeded() -> Self {
        Self::build_with(SimulationBuilder::build_seeded_fixture, |_, _| true)
    }

    /// `fits` says which origin with its two destinations will do.
    fn build_with(
        build: impl FnOnce(SimulationBuilder) -> Result<Simulation, SimError>,
        fits: impl Fn(&NodeTable, [usize; 3]) -> bool,
    ) -> Self {
        let data = FileDataSource::new(written_roads_data_dir());
        let mut database = GameDatabase::load(&data).unwrap();
        let config = &mut database.config;
        config.lod_mode = 2;
        config.merchant_traits_enabled = false;
        config.merchant_upkeep.fill(2);
        config.merchant_vehicle_danger.fill(Fx::ONE);
        config.merchant_vehicle_cost.fill(Fx::ONE);
        config.merchant_flow_share = Fx::ZERO;
        config.encounter_cargo_loss = Fx::ONE;
        config.road_danger_reduction = Fx::ZERO;
        config.licensed_merchant_permille = 1_000;
        let map = MapDef::load(&data).unwrap();
        let builder = SimulationBuilder::new(database.clone(), map.clone(), 42)
            .with_default_modules()
            .unwrap();
        let mut sim = build(builder).unwrap();
        let ctx = sim.context_mut();
        let (short, long) = two_roads(ctx, fits);
        let routes = ctx.services.get_mut::<RouteTable>();
        let origin = routes.from[short];
        let target = [routes.to[short], routes.to[long]];
        routes.travel_turns.fill(9);
        routes.travel_turns[short] = 2;
        routes.travel_turns[long] = 4;
        for route in 0..routes.count() {
            if routes.from[route] == target[0] && routes.to[route] == origin {
                routes.travel_turns[route] = 2;
            }
        }
        let roads = RoadDistances::build(ctx.services.get(), ctx.services.get(), 8);
        *ctx.services.get_mut::<RoadDistances>() = roads;
        let markets = ctx.world.get::<MarketStore>();
        let destinations = target.map(|node| (node, traded_good(markets, origin, node).unwrap()));
        let hazards = ctx.services.get_mut::<RouteHazards>();
        hazards.base_danger.fill(0);
        hazards.base_danger[short] = Fx::from_permille(400).raw();
        ctx.world.get_mut::<DevelopmentState>().security.fill(0);
        ctx.services
            .get_mut::<LodState>()
            .detail
            .fill(SimDetail::Aggregate as u8);
        let carrier =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_CARRIER, origin, -1, 1_000_000, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[row] = carrier;
        let shipper = agents.add(origin, OWNER_NPC, 0, 0, 100_000);
        ctx.world.journal.clear();
        Self {
            sim,
            database,
            map,
            system: MerchantSystem::default(),
            origin,
            destinations,
            row: row as i32,
            carrier,
            shipper: shipper as i32,
        }
    }

    /// The row works for itself, with its group as its own company.
    fn leave_carrier(&mut self) {
        let groups = self.sim.context_mut().world.get_mut::<GroupTable>();
        groups.kind[self.carrier as usize] = crate::agents::groups::KIND_COMPANY;
    }

    fn sign(&mut self, target: usize, units: i32, freight: i64) -> i32 {
        self.sign_with(
            target,
            units,
            freight,
            CarriageIntake::MarketShelf,
            RiskTerms {
                allowance_permille: 1_000,
                ..RiskTerms::default()
            },
        )
    }

    fn sign_with(
        &mut self,
        target: usize,
        units: i32,
        freight: i64,
        intake: CarriageIntake,
        risk: RiskTerms,
    ) -> i32 {
        let (destination, good) = self.destinations[target];
        let source_holder = merchant_holder(self.shipper);
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<CargoTable>().add_lot(
            source_holder,
            good,
            CargoLot::loaded(units, None, self.origin),
        );
        let sign = if ctx.services.get::<LodState>().detail[self.origin as usize]
            == SimDetail::Detailed as u8
        {
            sign_detailed
        } else {
            sign_aggregate
        };
        sign(
            ctx,
            DetailedOrder {
                shipper: Account::Merchant(self.shipper),
                carrier: self.carrier,
                row: self.row,
                source_holder,
                destination,
                intake,
                good,
                units,
                unit_price: 10,
                freight,
                risk,
            },
        )
        .unwrap()
    }

    fn run(&mut self, turn: i32) {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = turn;
        self.system.execute(ctx).unwrap();
        utilisation::finish_quarter(ctx);
        ctx.world.get_mut::<SimClock>().turn = turn + 1;
    }

    fn restore(&mut self) {
        self.sim =
            Simulation::load(self.database.clone(), self.map.clone(), &self.sim.save()).unwrap();
        self.system = MerchantSystem::default();
    }
}

fn traded_good(markets: &MarketStore, origin: i32, destination: i32) -> Option<i32> {
    let start = markets.market_cell_start[destination as usize] as usize;
    let end = start + markets.market_cell_count[destination as usize] as usize;
    markets.cell_good[start..end]
        .iter()
        .copied()
        .find(|&good| markets.try_find_cell(origin as usize, good).is_some())
}

fn two_roads(ctx: &SimContext, fits: impl Fn(&NodeTable, [usize; 3]) -> bool) -> (usize, usize) {
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    for short in 0..routes.count() {
        let origin = routes.from[short] as usize;
        let first_dest = routes.to[short] as usize;
        if origin == first_dest
            || nodes.continent[origin] != nodes.continent[first_dest]
            || traded_good(markets, origin as i32, first_dest as i32).is_none()
            || !(0..routes.count())
                .any(|r| routes.from[r] == first_dest as i32 && routes.to[r] == origin as i32)
        {
            continue;
        }
        let first = routes.out_start[origin] as usize;
        let last = first + routes.out_count[origin] as usize;
        for &long in &routes.route_index[first..last] {
            let next = routes.to[long as usize] as usize;
            if next != origin
                && next != first_dest
                && nodes.continent[next] == nodes.continent[origin]
                && traded_good(markets, origin as i32, next as i32).is_some()
                && fits(nodes, [origin, first_dest, next])
            {
                return (short, long as usize);
            }
        }
    }
    panic!("the free map has two domestic roads from at least one origin");
}

fn assert_raid_settlement(table: &ContractTable, id: i32) {
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    assert_eq!(terms.status, SettlementStatus::Closed);
    assert_eq!((terms.delivered_units, terms.penalty), (80, 0));
    assert_eq!(
        (progress.original_paid, progress.original_refunded),
        (40, 10)
    );
    assert_eq!(table.intermediation.escrows[&id].balance, 0);
}

fn assert_raid_settles_once(rig: &mut DispatchRig, id: i32) {
    rig.run(1);
    assert_eq!(
        rig.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .shipments[&id]
            .units,
        80
    );
    rig.run(2);
    let table = rig.sim.world().get::<ContractTable>();
    assert_raid_settlement(table, id);
    assert_eq!(table.intermediation.shipments[&id].reserved_capacity, 0);
    let records = rig.sim.world().journal.records().len();
    let settled = table.intermediation.carriage[&id].clone();
    rig.run(2);
    assert_eq!(rig.sim.world().journal.records().len(), records);
    assert_eq!(
        rig.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .carriage[&id],
        settled
    );
}

#[test]
fn aggregate_raid_and_freight_survive_reload_and_settle_once() {
    let mut rig = DispatchRig::new();
    let id = rig.sign(0, 100, 50);
    let good = rig.destinations[0].1;
    let holder = merchant_holder(rig.shipper);
    assert_eq!(
        rig.sim
            .world()
            .get::<CargoTable>()
            .quantity_of(holder, good),
        100
    );
    assert_eq!(
        rig.sim
            .world()
            .get::<CargoTable>()
            .owned_quantity(holder, good),
        0
    );
    rig.run(0);
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 0);
    assert_eq!(
        table.intermediation.carriage[&id].losses,
        [Loss {
            cause: LossCause::Raid,
            units: 20
        }]
    );
    let shipment = &table.intermediation.shipments[&id];
    assert_eq!(
        (shipment.units, shipment.loss_applied, shipment.arrival_turn),
        (80, 20, 2)
    );
    assert_eq!(shipment.owner, Account::Merchant(rig.shipper));
    let before_restore = rig.sim.save();
    rig.restore();
    assert_eq!(rig.sim.save(), before_restore);

    assert_raid_settles_once(&mut rig, id);
}

type UpkeepPosting = (i64, Account, Vec<(i32, i32)>);

fn upkeep_postings(world: &crate::world::WorldState, row: i32, carrier: i32) -> Vec<UpkeepPosting> {
    world
        .journal
        .records()
        .iter()
        .enumerate()
        .filter(|(_, record)| {
            record.kind == TransferKind::Upkeep && record.payer == Account::Merchant(row)
        })
        .map(|(index, record)| {
            let earmark = &world.journal.records()[index - 1];
            assert_eq!(
                (earmark.kind, earmark.payer, earmark.payee, earmark.amount),
                (
                    TransferKind::InternalFunding,
                    Account::Group(carrier),
                    record.payer,
                    record.amount,
                )
            );
            assert_eq!(
                world.journal.carriage_links()[&(index - 1)],
                world.journal.carriage_links()[&index]
            );
            (
                record.amount,
                record.payee,
                world.journal.carriage_links()[&index].clone(),
            )
        })
        .collect()
}

fn weekly_wage_postings(world: &crate::world::WorldState, row: i32) -> Vec<(i64, Vec<(i32, i32)>)> {
    world
        .journal
        .records()
        .iter()
        .enumerate()
        .filter(|(_, record)| {
            record.kind == TransferKind::WeeklyWage && record.payer == Account::Merchant(row)
        })
        .map(|(index, record)| {
            (
                record.amount,
                world.journal.carriage_links()[&index].clone(),
            )
        })
        .collect()
}

#[test]
fn aggregate_dispatches_charge_upkeep_by_route_with_one_payment_for_shared_loads() {
    let mut rig = DispatchRig::new();
    let first = rig.sign(0, 5, 10);
    let same = rig.sign(0, 6, 10);
    let longer = rig.sign(1, 5, 10);
    rig.run(0);
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    assert_eq!(table.intermediation.shipments[&first].arrival_turn, 2);
    assert_eq!(table.intermediation.shipments[&longer].arrival_turn, 4);
    let mut upkeep = upkeep_postings(world, rig.row, rig.carrier);
    upkeep.sort_unstable_by_key(|(amount, _, _)| *amount);
    let nodes = rig.sim.context().services.get::<NodeTable>();
    let origin = Account::Households(if nodes.absorbed() {
        nodes.core[rig.origin as usize]
    } else {
        rig.origin
    });
    assert_eq!(
        upkeep,
        [
            (4, origin, vec![(first, first), (same, same)]),
            (8, origin, vec![(longer, longer)])
        ]
    );
    let ctx = rig.sim.context_mut();
    crate::agents::intermediation::hiring::pay_weekly_wages(
        &mut ctx.world,
        ctx.services.get::<NodeTable>(),
        10,
    );
    let wages = weekly_wage_postings(&ctx.world, rig.row);
    assert_eq!(
        wages,
        [(10, vec![(first, first), (same, same), (longer, longer)])]
    );
    rig.run(1);
    assert_eq!(
        rig.sim
            .world()
            .journal
            .records()
            .iter()
            .filter(|record| {
                record.payer == Account::Merchant(rig.row) && record.kind == TransferKind::Upkeep
            })
            .map(|record| record.amount)
            .sum::<i64>(),
        12
    );
}

#[test]
fn v45_counts_overlapping_dispatches_once_per_entrusted_row_week() {
    let mut rig = DispatchRig::new();
    rig.sign(0, 5, 10);
    rig.sign(1, 5, 10);
    for week in 0..=4 {
        rig.run(week);
    }
    let state = &rig.sim.world().get::<ContractTable>().intermediation;
    assert_eq!(
        state
            .row_trip_weeks
            .get(&rig.row)
            .map_or(0, |weeks| weeks.current),
        4
    );
}

#[test]
fn v45_detailed_entrusted_weeks_roll_over_at_the_boundary() {
    let mut rig = DispatchRig::new();
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 11;
    ctx.services
        .get_mut::<LodState>()
        .detail
        .fill(SimDetail::Detailed as u8);
    ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
    rig.sign(0, 5, 10);
    rig.run(11);
    let state = &rig.sim.world().get::<ContractTable>().intermediation;
    assert_eq!(state.row_trip_weeks[&rig.row].current, 1);
    rig.run(12);
    rig.restore();
    let state = &rig.sim.world().get::<ContractTable>().intermediation;
    let record = &state.row_trip_weeks[&rig.row];
    assert_eq!(
        (record.current, record.previous, record.observed),
        (0, 2, true)
    );
    assert_eq!(
        utilisation::group_utilisation(rig.sim.context(), rig.carrier),
        (2, 13)
    );
}

#[test]
fn v54_counts_distinct_rows_for_new_carriers_after_reload() {
    let mut rig = DispatchRig::seeded();
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<GroupTable>().kind[rig.carrier as usize] = KIND_PRIVATE_ENTERPRISE;
    utilisation::record_compared_load(ctx, rig.origin, 13);
    rig.run(12);

    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<GroupTable>().kind[rig.carrier as usize] = KIND_CARRIER;
    let rows = ctx.world.get_mut::<AgentTable>();
    let second = rows.add(rig.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
    rows.group[second] = rig.carrier;
    assert_eq!(utilisation::group_utilisation(ctx, rig.carrier), (13, 26));

    let incumbent = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_CARRIER, rig.origin, -1, 0, false);
    let rows = ctx.world.get_mut::<AgentTable>();
    for _ in 0..2 {
        let row = rows.add(rig.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        rows.group[row] = incumbent;
    }
    rig.restore();
    let ctx = rig.sim.context();
    assert_eq!(utilisation::group_utilisation(ctx, rig.carrier), (13, 52));
    assert_eq!(
        utilisation::entrant_utilisation(ctx, rig.origin, &[rig.row, rig.row, second as i32]),
        (13, 52)
    );
}

#[test]
fn v54_observed_weeks_take_priority_over_compared_loads() {
    let mut rig = DispatchRig::seeded();
    let ctx = rig.sim.context_mut();
    let entrant = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_CARRIER, rig.origin, -1, 0, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    let mut carrier_rows = vec![rig.row];
    for _ in 0..2 {
        let row = agents.add(rig.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[row] = rig.carrier;
        carrier_rows.push(row as i32);
    }
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    for (row, weeks) in carrier_rows.into_iter().zip([6, 4, 8]) {
        state.row_trip_weeks.entry(row).or_default().current = weeks;
    }
    utilisation::record_compared_load(ctx, rig.origin, 38);
    rig.run(12);
    assert_eq!(
        utilisation::group_utilisation(rig.sim.context(), entrant),
        (18, 39)
    );
}

#[test]
fn v54_opening_evidence_stays_fixed_as_rows_are_assigned() {
    let mut rig = DispatchRig::seeded();
    let ctx = rig.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<crate::world::NodeBanks>();
    let nation = banks.nation_of(nodes, rig.origin);
    let home_rows = ctx
        .world
        .get::<AgentTable>()
        .home
        .iter()
        .filter(|&&home| banks.nation_of(nodes, home) == nation)
        .count() as i64;
    utilisation::record_opening_utilisation(ctx, [(nation, 2 * home_rows)]);
    let opening = (2 * home_rows, 13 * home_rows);
    assert_eq!(utilisation::group_utilisation(ctx, rig.carrier), opening);

    let rows = ctx.world.get_mut::<AgentTable>();
    let extra = rows.add(rig.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
    rows.group[extra] = rig.carrier;
    utilisation::record_opening_utilisation(ctx, [(nation, 10 * home_rows)]);
    rig.restore();
    assert_eq!(
        utilisation::group_utilisation(rig.sim.context(), rig.carrier),
        opening
    );
}

#[test]
fn v45_scales_the_aggregate_wage_but_not_its_travel_upkeep() {
    use crate::agents::intermediation::carriage::settlement::aggregate_fixed_cost;
    let profitable = |utilized| {
        let (numerator, denominator) = aggregate_fixed_cost(10, 2, 2, (utilized, 13));
        numerator / i128::from(denominator) + 6 + 1
    };
    assert_eq!((profitable(2), profitable(8)), (141, 43));
}

#[test]
fn aggregate_capacity_counts_signed_stock_until_the_licensed_dispatch() {
    use crate::agents::intermediation::carriage::aggregate_commitments;
    let mut rig = DispatchRig::new();
    let ctx = rig.sim.context_mut();
    let routes = ctx.services.get_mut::<RouteTable>();
    let short = (0..routes.count())
        .find(|&r| {
            routes.from[r] == rig.origin
                && routes.to[r] == rig.destinations[0].0
                && routes.travel_turns[r] == 2
        })
        .unwrap();
    routes.travel_turns[short] = 3;
    let roads = RoadDistances::build(ctx.services.get(), ctx.services.get(), 8);
    *ctx.services.get_mut::<RoadDistances>() = roads;
    let dispatched = rig.sign(0, 100, 50);
    rig.run(0);
    let waiting = rig.sign(1, 25, 10);
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<PolicyState>().licensed.fill(1);
    let weights = world.get::<MarketStore>().good_weight.clone();
    let first_weight = i64::from(weights[rig.destinations[0].1 as usize]);
    let extra_weight = i64::from(weights[rig.destinations[1].1 as usize]);
    let ctx = rig.sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 0;
    for week in [1, 2] {
        rig.run(week);
        let table = rig.sim.world().get::<ContractTable>();
        assert_eq!(
            aggregate_commitments(table, &weights)[&rig.row],
            80 * first_weight + 25 * extra_weight
        );
        assert!(!table.intermediation.shipments.contains_key(&waiting));
        assert_eq!(table.intermediation.shipments[&dispatched].loss_applied, 20);
    }
    let ctx = rig.sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 1_000;
    rig.run(3);
    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(
        table.intermediation.shipments[&dispatched].reserved_capacity,
        0
    );
    assert_eq!(
        aggregate_commitments(table, &weights)[&rig.row],
        25 * extra_weight
    );
    assert_eq!(table.intermediation.shipments[&waiting].arrival_turn, 7);
}

#[test]
fn aggregate_blocked_intake_retries_after_reload_without_penalty() {
    use crate::agents::{FacilityTable, InputStore};
    let mut rig = DispatchRig::new();
    let (destination, good) = rig.destinations[1];
    let ctx = rig.sim.context_mut();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let receiver = (0..facilities.count())
        .find(|&id| facilities.level[id] > 0)
        .unwrap();
    facilities.node[receiver] = destination;
    ctx.world.get_mut::<InputStore>().set_cap(receiver, good, 2);
    let id = rig.sign_with(
        1,
        5,
        10,
        CarriageIntake::FacilityInput(receiver as i32),
        RiskTerms {
            weekly_penalty_permille: 500,
            ..RiskTerms::default()
        },
    );
    rig.run(0);
    rig.run(4);
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    assert_eq!(table.intermediation.carriage[&id].delivered_units, 2);
    assert_eq!(table.intermediation.shipments[&id].units, 3);
    assert_eq!(table.carriage_progress[&id].original_paid, 4);
    rig.restore();
    rig.run(5);
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    assert_eq!(table.intermediation.carriage[&id].penalty, 0);
    assert_eq!(table.carriage_progress[&id].fault_weeks, 0);
    assert_eq!(table.intermediation.shipments[&id].units, 3);
    let held = world
        .get::<CargoTable>()
        .basis_lots()
        .find(|(_, _, lot)| lot.contract_id() == Some(id))
        .unwrap();
    assert_eq!(
        (held.0, held.2.title()),
        (
            merchant_holder(rig.row),
            Some(Account::Merchant(rig.shipper))
        )
    );
    rig.sim
        .context_mut()
        .world
        .get_mut::<InputStore>()
        .set_cap(receiver, good, 5);
    rig.run(6);
    let table = rig.sim.world().get::<ContractTable>();
    assert_eq!(table.intermediation.carriage[&id].delivered_units, 5);
    assert_eq!(table.intermediation.shipments[&id].units, 0);
    assert_eq!(table.carriage_progress[&id].original_paid, 10);
    assert_eq!(table.intermediation.escrows[&id].balance, 0);
    let services: Vec<_> = rig
        .sim
        .world()
        .journal
        .freight_services()
        .map(|(_, entry, delivery)| {
            (
                entry.week,
                delivery.contract,
                delivery.dispatch,
                entry.amount,
            )
        })
        .collect();
    assert_eq!(services, [(4, id, id, 4), (6, id, id, 6)]);
}

#[test]
fn aggregate_raid_replacement_reuses_deadline_selection_and_waives_repeat_loss() {
    for (window, expected) in [(3, None), (4, Some((20, 16, 4)))] {
        let mut rig = DispatchRig::new();
        let (destination, good) = rig.destinations[0];
        let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
        let source_cell = markets.try_find_cell(rig.origin as usize, good).unwrap();
        let destination_cell = markets.try_find_cell(destination as usize, good).unwrap();
        markets.lots = Default::default();
        markets.price[source_cell] = 9;
        markets.price[destination_cell] = 12;
        assert!(markets.consign_owned(source_cell, Account::Households(rig.origin), 20));
        let id = rig.sign_with(
            0,
            100,
            50,
            CarriageIntake::MarketShelf,
            RiskTerms {
                replacement_weeks: window,
                weekly_penalty_permille: 500,
                ..RiskTerms::default()
            },
        );
        for week in 0..=7 {
            rig.run(week);
        }
        let table = rig.sim.world().get::<ContractTable>();
        let terms = &table.intermediation.carriage[&id];
        let progress = &table.carriage_progress[&id];
        assert_raid_settlement(table, id);
        assert_eq!(
            terms.replacement.as_ref().map(|extra| (
                extra.ordered_units,
                extra.delivered_units,
                extra.waived_units,
            )),
            expected
        );
        if let Some(extra) = &terms.replacement {
            assert_eq!(
                (
                    extra.freight_deposited,
                    extra.freight_paid,
                    extra.freight_refunded
                ),
                (10, 8, 2)
            );
            assert_eq!(
                table.intermediation.shipments[&progress.replacement_dispatch].arrival_turn,
                6
            );
            assert_eq!(
                terms.signed_units + extra.ordered_units,
                terms.delivered_units + extra.delivered_units + 20 + extra.waived_units
            );
        }
    }
}

#[test]
fn aggregate_dispatch_uses_the_two_road_path_for_loss_and_arrival() {
    let mut rig = DispatchRig::new();
    let middle = rig.destinations[0].0;
    let ctx = rig.sim.context_mut();
    let routes = ctx.services.get::<RouteTable>();
    let first = (0..routes.count())
        .find(|&r| {
            routes.from[r] == rig.origin && routes.to[r] == middle && routes.travel_turns[r] == 2
        })
        .unwrap();
    let second = (0..routes.count())
        .find(|&r| routes.from[r] == middle && routes.to[r] == rig.origin)
        .unwrap();
    let (end, good) = rig.destinations[1];
    let routes = ctx.services.get_mut::<RouteTable>();
    routes.to[second] = end;
    routes.travel_turns.fill(9);
    routes.travel_turns[first] = 2;
    routes.travel_turns[second] = 3;
    ctx.services.get_mut::<RouteHazards>().base_danger[second] = Fx::from_permille(600).raw();
    let roads = RoadDistances::build(ctx.services.get(), ctx.services.get(), 8);
    *ctx.services.get_mut::<RoadDistances>() = roads;
    rig.destinations[0] = (end, good);
    let id = rig.sign(0, 100, 50);
    rig.run(0);
    let table = rig.sim.world().get::<ContractTable>();
    let shipment = &table.intermediation.shipments[&id];
    assert_eq!(
        (shipment.loss_applied, shipment.units, shipment.arrival_turn),
        (44, 56, 5)
    );
    rig.run(4);
    assert_eq!(
        rig.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .carriage[&id]
            .delivered_units,
        0
    );
    rig.run(5);
    assert_eq!(
        rig.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .carriage[&id]
            .delivered_units,
        56
    );
}

#[test]
fn an_unlicensed_aggregate_order_waits_with_title_and_pays_for_actual_delay() {
    let mut rig = DispatchRig::new();
    let id = rig.sign_with(
        1,
        5,
        10,
        CarriageIntake::MarketShelf,
        RiskTerms {
            weekly_penalty_permille: 100,
            ..RiskTerms::default()
        },
    );
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<PolicyState>().licensed.fill(1);
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 0;
    for turn in 0..=5 {
        rig.run(turn);
    }
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    assert!(!table.intermediation.shipments.contains_key(&id));
    assert_eq!(table.intermediation.escrows[&id].balance, 10);
    let source = merchant_holder(rig.shipper);
    assert!(world
        .get::<CargoTable>()
        .basis_lots()
        .any(|(holder, _, lot)| {
            holder == source && lot.contract_id() == Some(id) && lot.units == 5
        }));

    let ctx = rig.sim.context_mut();
    std::sync::Arc::make_mut(&mut ctx.services.database)
        .config
        .licensed_merchant_permille = 1_000;
    for turn in 6..=10 {
        rig.run(turn);
    }
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let progress = &table.carriage_progress[&id];
    assert_eq!(
        table.intermediation.carriage[&id].status,
        SettlementStatus::Closed
    );
    assert_eq!(
        (
            progress.fault_weeks,
            progress.penalties_paid,
            progress.original_paid
        ),
        (6, 6, 10)
    );
}

#[path = "custody_transit_tests/trail_tests.rs"]
mod trail_tests;
