use super::remote_sale::FacilityRemoteSale;
use super::{FacilityTable, MODE_AUTOMATED, OWNER_NPC};
use crate::agents::cargo::merchant_holder;
use crate::agents::groups::{
    KIND_CARRIER, KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use crate::agents::intermediation::carriage::{facility_market_holder, CarriageLoad};
use crate::agents::intermediation::hiring::{
    lifecycle::queue_facility_opening_hire, payroll_employer, run_payroll,
};
use crate::agents::intermediation::tax::TaxAmount;
use crate::agents::intermediation::{
    queue_quarter_hire, CarriageIntake, DatedHireLoad, Employment, HireRequest, Shipment,
};
use crate::agents::production::lines::build_lines;
use crate::agents::{
    AgentTable, BankState, CargoTable, ContractTable, GroupTable, IncomeTaxState, LodState,
    MerchantSystem,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::InventoryBasis;
use crate::economy::{clear_market_order, HouseholdCash, MarketOrder, MarketStore};
use crate::pipeline::{begin_turn, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, RoadDistances, RouteTable, StartMark};
use crate::{SimClock, SimContext};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::{fixture_json, free_data_dir, fullscale_data_dir};
use fes_core::{Fx, SimDetail};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn facility_sim(mode: i32) -> Simulation {
    sale_sim(mode, FileDataSource::new(free_data_dir()))
}

#[test]
fn opening_hire_waits_for_titled_output_and_unfilled_work_expires_after_reload() {
    use super::remote_sale::{plan_opening, planned_load_id};
    use crate::agents::intermediation::carriage::utilisation::record_opening_utilisation;
    use crate::agents::intermediation::hiring::lifecycle::{install_opening_hires, open_quarter};
    use crate::agents::ProductionSystem;

    for mode in [1, 2] {
        let mut rig = SaleRig::new(mode, 5_000_000);
        let row = rig.add_row(false);
        let (destination, cell) = opening_destination(&rig);
        fund_opening_sale(&mut rig, row, cell);
        let ctx = rig.sim.context_mut();
        let plan = plan_opening(ctx);
        assert!(plan.trip_weeks.values().sum::<i64>() > 0);
        record_opening_utilisation(
            ctx,
            plan.trip_weeks
                .iter()
                .map(|(&nation, &weeks)| (nation, weeks)),
        );
        let hire = plan
            .hires(ctx)
            .into_iter()
            .find(|hire| hire.request.row == row)
            .expect("the same-owner vehicle can serve the funded remote demand");
        assert_eq!(
            hire.id,
            planned_load_id(ctx, rig.facility, rig.good).unwrap()
        );
        assert_eq!(hire.request.loads[0].load.destination, destination);
        install_opening_hires(ctx, [(hire.id, hire.request)]);
        assert_eq!(payroll_employer(&ctx.world, row), Some(rig.employer));
        assert_eq!(rig.shelf(rig.cell), 0);
        rig.finance();
        let save = rig.sim.save();

        rig.reload(&save);
        let world = rig.sim.world();
        let state = &world.get::<ContractTable>().intermediation;
        assert!(state.shipments.is_empty());
        assert_eq!(state.loads[&row].load, hire.id);
        assert_eq!(
            world.get::<MarketStore>().good_base_price[rig.good as usize],
            REMOTE_PRICE
        );
        let ctx = rig.sim.context_mut();
        ctx.clock_mut().turn = 1;
        ProductionSystem.execute(ctx).unwrap();
        assert!(rig.shelf(rig.cell) > 0);
        rig.finance();
        let state = &rig.sim.world().get::<ContractTable>().intermediation;
        assert!(state.shipments.values().any(|shipment| {
            shipment.direct_facility() == Some(rig.facility) && shipment.carrying_row == row
        }));
        assert!(!state.loads.contains_key(&row));

        rig.reload(&save);
        let ctx = rig.sim.context_mut();
        ctx.clock_mut().turn = WEEKS_PER_QUARTER;
        open_quarter(ctx).unwrap();
        let state = &ctx.world.get::<ContractTable>().intermediation;
        assert!(!state.loads.contains_key(&row));
        assert!(state.shipments.is_empty());
    }
}

fn opening_destination(rig: &SaleRig) -> (i32, usize) {
    let ctx = rig.sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let roads = ctx.services.get::<RoadDistances>();
    roads
        .within(rig.origin, 6)
        .iter()
        .find_map(|&(node, _)| {
            let mut parent = nodes.parent[node as usize];
            while parent >= 0 {
                if parent == rig.origin {
                    return None;
                }
                parent = nodes.parent[parent as usize];
            }
            let market = markets.try_find_cell(node as usize, rig.good)?;
            let source_currency = node_currency(nodes, rig.origin);
            (node_currency(nodes, node) == source_currency
                && ctx.schedule.cadence(nodes.level_of(node)).period < WEEKS_PER_QUARTER)
                .then_some((node, market))
        })
        .expect("a market beyond the local household catchment")
}

fn fund_opening_sale(rig: &mut SaleRig, row: i32, destination: usize) {
    use crate::agents::InputStore;
    use crate::economy::HouseholdState;
    use fes_core::{GoodId, QualityGrade};

    let ctx = rig.sim.context_mut();
    ctx.clock_mut().turn = 0;
    // The loader rebuilds per-good anchor prices from definitions.
    std::sync::Arc::make_mut(&mut ctx.services.database).goods[rig.good as usize].base_price =
        REMOTE_PRICE;
    let f = rig.facility as usize;
    ctx.world.get_mut::<AgentTable>().group[row as usize] = rig.employer;
    ctx.world.get_mut::<FacilityTable>().mode.fill(0);
    ctx.world.get_mut::<FacilityTable>().mode[f] = MODE_AUTOMATED;
    ctx.world.get_mut::<HouseholdState>().population.fill(0);
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.pending_units.fill(0);
    cash.pending_units[destination] = 1_000;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.lots = Default::default();
    markets.weekly_demand.fill(0);
    markets.good_base_price[rig.good as usize] = REMOTE_PRICE;
    markets.price.fill(100);
    markets.price[destination] = REMOTE_PRICE;

    let lines = crate::agents::production::lines_of(ctx);
    let store = ctx.world.get_mut::<InputStore>();
    for line in lines.start[f]..lines.start[f + 1] {
        if lines.is_input[line] != 0 {
            let good = GoodId::from(GoodId(lines.good[line]).base_index(), QualityGrade::Best).0;
            store.set_cap(f, good, 10_000);
            store.add(f, good, 10_000);
        }
    }
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .opening_utilisation
        .clear();
}

fn sale_sim(mode: i32, source: FileDataSource) -> Simulation {
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.trail_max_per_place = 0; // the rig picks its lanes from the roads
    db.config.lod_mode = mode;
    db.config.licensed_merchant_permille = 1_000;
    db.config.merchant_flow_share = Fx::ZERO;
    db.config.merchant_vehicle_danger.fill(Fx::ZERO);
    db.config.market_commission_permille = 50;
    db.config.exchange_fee = Fx::ZERO;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn quarterly_facility_sales_registered() {
    let systems = facility_sim(1).system_infos();
    assert!(systems
        .iter()
        .any(|&(id, phase, _)| id == "agents.facility_remote_sale" && phase == SimPhase::Finance));
    let recorded = fixture_json("build/systems.json");
    let expected = recorded["systems"].as_array().unwrap();
    assert_eq!(systems.len(), expected.len());
    for ((id, phase, order), expected) in systems.into_iter().zip(expected) {
        assert_eq!(Some(id), expected["id"].as_str());
        assert_eq!(format!("{phase:?}"), expected["phase"]);
        assert_eq!(i64::from(order), expected["order"]);
    }
}

const UNITS: i32 = 6;
const OPENING: i32 = WEEKS_PER_QUARTER;
const REMOTE_PRICE: i32 = 200_000;

struct SaleRig {
    sim: Simulation,
    mode: i32,
    facility: i32,
    employer: i32,
    origin: i32,
    cell: usize,
    good: i32,
    destinations: [Lane; 2],
}

fn detail(mode: i32) -> u8 {
    (if mode == 1 {
        SimDetail::Detailed
    } else {
        SimDetail::Aggregate
    }) as u8
}

type Lane = (i32, usize, i32);
type SaleLane = (i32, i32, usize, i32, [Lane; 2]);

fn sale_lane(ctx: &SimContext) -> SaleLane {
    let facilities = ctx.world.get::<FacilityTable>();
    let lines = build_lines(
        &ctx.services.database,
        ctx.services.get(),
        ctx.world.get(),
        ctx.services.get(),
        ctx.services.get(),
        ctx.services.get(),
        facilities,
        ctx.world.get(),
    );
    for facility in 0..facilities.count() {
        for line in lines.start[facility]..lines.start[facility + 1] {
            if let Some(found) = lanes_for_output_line(ctx, &lines, facility, line) {
                return found;
            }
        }
    }
    panic!("fixture needs two reachable sales markets for one facility output");
}

fn lanes_for_output_line(
    ctx: &SimContext,
    lines: &crate::agents::production::lines::Lines,
    facility: usize,
    line: usize,
) -> Option<SaleLane> {
    let facilities = ctx.world.get::<FacilityTable>();
    let markets = ctx.world.get::<MarketStore>();
    if lines.is_input[line] != 0 || lines.cell[line] < 0 {
        return None;
    }
    let cell = lines.cell[line] as usize;
    let good = markets.cell_good[cell];
    let origin = markets.market_for_cell(cell);
    if markets.good_base_demand[good as usize] <= 0
        || markets.good_weight[good as usize] > 2
        || markets.good_size[good as usize] > 2
        || node_currency(ctx.services.get(), origin)
            != node_currency(ctx.services.get(), facilities.node[facility])
    {
        return None;
    }
    let lanes = two_lanes(ctx, origin, good)?;
    Some((facility as i32, origin, cell, good, lanes))
}

fn two_lanes(ctx: &SimContext, origin: i32, good: i32) -> Option<[Lane; 2]> {
    let markets = ctx.world.get::<MarketStore>();
    let mut lanes: Vec<Lane> = Vec::new();
    for destination in 0..markets.market_count() as i32 {
        let Some(lane) = lane_to(ctx, origin, destination, good) else {
            continue;
        };
        if lanes.iter().all(|&(_, _, other)| other != lane.2) {
            lanes.push(lane);
        }
        if lanes.len() == 2 {
            return Some([lanes[0], lanes[1]]);
        }
    }
    None
}

fn lane_to(ctx: &SimContext, origin: i32, destination: i32, good: i32) -> Option<Lane> {
    let markets = ctx.world.get::<MarketStore>();
    let distances = ctx.services.get::<RoadDistances>();
    if destination == origin
        || node_currency(ctx.services.get(), destination)
            != node_currency(ctx.services.get(), origin)
        || !distances
            .turns(origin, destination)
            .is_some_and(|weeks| (1..6).contains(&weeks))
    {
        return None;
    }
    let to_cell = markets.try_find_cell(destination as usize, good)?;
    let hop = distances.next_hop(ctx.services.get::<RouteTable>(), origin, destination)?;
    Some((destination, to_cell, hop))
}

impl SaleRig {
    fn new(mode: i32, funds: i64) -> Self {
        Self::from_sim(facility_sim(mode), mode, funds)
    }

    fn from_sim(mut sim: Simulation, mode: i32, funds: i64) -> Self {
        let (facility, origin, cell, good, destinations) = sale_lane(sim.context());
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = OPENING;
        ctx.world.journal.clear();
        ctx.services.get_mut::<LodState>().detail.fill(detail(mode));
        let employer = ctx.world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            origin,
            -1,
            funds,
            false,
        );
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.group[facility as usize] = employer;
        facilities.cash[facility as usize] = funds;
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.lots = Default::default();
        markets.weekly_demand.fill(100);
        markets.price.fill(100);
        markets.price[destinations[0].1] = REMOTE_PRICE;
        markets.consign_owned(cell, Account::Facility(facility), UNITS);
        let households = ctx.world.get_mut::<HouseholdCash>();
        households.cash.fill(100_000_000);
        households.pending_units.fill(100);
        ctx.world.get_mut::<AgentTable>().mode.fill(0);
        assert!(
            crate::agents::demand_forecast::RetailProjection::at(
                ctx,
                destinations[0].0,
                destinations[0].1,
            )
            .funded_sales
                >= i64::from(UNITS),
            "the higher-priced remote shelf has funded demand"
        );
        Self {
            sim,
            mode,
            facility,
            employer,
            origin,
            cell,
            good,
            destinations,
        }
    }

    fn add_row(&mut self, employed: bool) -> i32 {
        let ctx = self.sim.context_mut();
        let group = if employed {
            self.employer
        } else {
            ctx.world.get_mut::<GroupTable>().add(
                KIND_PRIVATE_ENTERPRISE,
                self.origin,
                -1,
                0,
                false,
            )
        };
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(self.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[row] = group;
        agents.cash[row] = 10_000;
        agents.vehicle[row] = 2;
        let count = agents.count();
        let income = ctx.world.get_mut::<IncomeTaxState>();
        income.merchant_start.resize(count, 0);
        income.merchant_start[row] = 10_000;
        income.opened = true;
        if employed {
            ctx.world
                .get_mut::<ContractTable>()
                .intermediation
                .employment
                .insert(
                    row as i32,
                    Employment {
                        employer: group,
                        pre_hire_group: None,
                    },
                );
        }
        row as i32
    }

    fn provider(&mut self, kind: u8, home: i32, cash: i64) -> (i32, i32) {
        let group = self
            .sim
            .context_mut()
            .world
            .get_mut::<GroupTable>()
            .add(kind, home, -1, cash, false);
        let row = self.add_row(false);
        self.sim.context_mut().world.get_mut::<AgentTable>().group[row as usize] = group;
        (group, row)
    }

    fn reload(&mut self, bytes: &[u8]) {
        let services = &self.sim.context().services;
        self.sim =
            Simulation::load((*services.database).clone(), (*services.map).clone(), bytes).unwrap();
        self.sim
            .context_mut()
            .services
            .get_mut::<LodState>()
            .detail
            .fill(detail(self.mode));
    }

    fn owner(&self) -> Account {
        Account::Facility(self.facility)
    }

    fn shelf(&self, cell: usize) -> i32 {
        self.sim
            .world()
            .get::<MarketStore>()
            .owned_by(cell, self.owner())
    }

    fn finance(&mut self) {
        FacilityRemoteSale.execute(self.sim.context_mut()).unwrap();
    }

    fn arrive(&mut self, at: usize) {
        let mut merchants = MerchantSystem::default();
        let cell = self.destinations[at].1;
        for week in OPENING + 1..OPENING + WEEKS_PER_QUARTER {
            let ctx = self.sim.context_mut();
            ctx.world.get_mut::<SimClock>().turn = week;
            merchants.execute(ctx).unwrap();
            if self
                .sim
                .world()
                .get::<MarketStore>()
                .title_units(cell, self.owner())
                > 0
            {
                return;
            }
        }
        panic!("shipment never arrived at its named market");
    }

    fn direct_units(&self) -> i32 {
        self.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .shipments
            .values()
            .filter(|leg| leg.owner == self.owner() && leg.contract == Shipment::DIRECT_FACILITY)
            .map(|leg| leg.units)
            .sum()
    }

    fn sell_locally(&mut self) -> i32 {
        let sale = clear_market_order(
            self.sim.context_mut(),
            MarketOrder {
                buyer: Account::Households(self.origin),
                cell: self.cell,
                units: UNITS,
                limit: 100,
            },
        )
        .expect("funded households buy the local shelf");
        UNITS - sale.unfilled
    }
}

#[test]
fn quarterly_facility_sale_freight_changes_the_winning_destination() {
    for mode in [1, 2] {
        for (expensive, destination) in [(false, 0), (true, 1)] {
            let mut rig = SaleRig::new(mode, 10_000_000);
            rig.provider(KIND_CARRIER, rig.origin, 10_000_000);
            let ctx = rig.sim.context_mut();
            ctx.world.get_mut::<MarketStore>().price[rig.destinations[1].1] = 180_000;
            let routes = ctx.services.get_mut::<RouteTable>();
            routes.base_fee.fill(0);
            routes.base_fee[rig.destinations[0].2 as usize] = if expensive { 800_000 } else { 0 };
            rig.finance();
            let world = rig.sim.world();
            let contracts = world.get::<ContractTable>();
            let (id, terms) = contracts.intermediation.carriage.iter().next().unwrap();
            assert_eq!(terms.shipper, rig.owner());
            assert_eq!(
                contracts.detailed_carriage[id].destination,
                rig.destinations[destination].0
            );
            assert_eq!(rig.shelf(rig.cell), UNITS - terms.signed_units);
        }
    }
}

struct ContractedFreight {
    id: i32,
    freight: i64,
    currency: i32,
    units: i32,
}

fn stock_remote_lot(rig: &mut SaleRig, owner: Account, destination: i32) {
    let basis = InventoryBasis {
        book: i64::from(UNITS) * 1_700,
        group: None,
        tax: None,
    };
    let stock = rig.sim.context_mut().world.get_mut::<MarketStore>();
    assert_eq!(stock.withdraw_owned(rig.cell, owner, UNITS), UNITS);
    assert!(stock.consign_owned_with_basis(rig.cell, owner, UNITS, basis));
    rig.sim.context_mut().world.get_mut::<GroupTable>().add(
        KIND_WHOLESALER,
        destination,
        -1,
        0,
        false,
    );
}

fn assert_freight_contracted(
    rig: &SaleRig,
    owner: Account,
    opening: i64,
    cell: usize,
) -> ContractedFreight {
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let (&id, terms) = table.intermediation.carriage.iter().next().unwrap();
    let freight = table.intermediation.escrows[&id].balance;
    let units = terms.signed_units;
    assert!(freight > 0);
    assert_eq!(terms.shipper, owner);
    assert_eq!(opening - owner.spendable(world).unwrap(), freight);
    assert_eq!(rig.shelf(rig.cell) + units, UNITS);
    assert_eq!(rig.shelf(cell), 0);
    ContractedFreight {
        id,
        freight,
        currency: terms.currency,
        units,
    }
}

fn assert_shelf_lot_survives_reload(
    rig: &SaleRig,
    owner: Account,
    row: i32,
    (mode, signed): (i32, &ContractedFreight),
) {
    let id = signed.id;
    let units = signed.units;
    let world = rig.sim.world();
    let holder = merchant_holder(row);
    let cargo = world.get::<CargoTable>();
    let (actual_holder, _, lot) = cargo
        .basis_lots()
        .find(|(_, good, lot)| *good == rig.good && lot.title == Some((owner, Some(id))))
        .expect("the signed shelf lot keeps its title after reload");
    assert_eq!(actual_holder, holder);
    assert_eq!(lot.units, units);
    assert_eq!(
        lot.basis.and_then(InventoryBasis::book_cost),
        Some(i64::from(units) * 1_700)
    );
    assert_eq!(
        cargo.quantity_of(facility_market_holder(rig.origin), rig.good),
        0
    );
    if mode == 2 {
        assert_eq!(
            world.get::<ContractTable>().aggregate_carriage[&id].source_holder,
            holder
        );
    }
}

fn assert_sale_settled_in_owner_currency(
    rig: &SaleRig,
    (owner, carrier): (Account, i32),
    opening: i64,
    (signed, sale): (&ContractedFreight, &crate::economy::MarketOrderQuote),
) {
    let (id, freight, currency, units) = (signed.id, signed.freight, signed.currency, signed.units);
    let world = rig.sim.world();
    assert!(world.journal.goods().iter().any(|sale| {
        sale.seller == owner && sale.good == rig.good && sale.qty == i64::from(units)
    }));
    let paid = world
        .journal
        .records()
        .iter()
        .filter(|post| {
            post.payer == Account::ContractEscrow(id) && post.payee == Account::Group(carrier)
        })
        .map(|post| post.amount)
        .sum::<i64>();
    assert_eq!(paid, freight);
    let tolls: i64 = world
        .journal
        .records()
        .iter()
        .filter(|post| post.payer == owner && post.kind == TransferKind::ShipperToll)
        .map(|post| post.amount)
        .sum();
    assert!(tolls > 0);
    let nodes = rig.sim.context().services.get::<NodeTable>();
    let balance_change = world
        .journal
        .records()
        .iter()
        .filter(|post| post.payer == owner || post.payee == owner)
        .map(|post| {
            assert_eq!(node_currency(nodes, post.payee.node(world)), currency);
            if post.payee == owner {
                post.amount
            } else {
                -post.amount
            }
        })
        .sum::<i64>();
    assert_eq!(opening + balance_change, owner.spendable(world).unwrap());
    assert_eq!(
        balance_change,
        sale.gross - sale.commission - sale.storage - freight - tolls
    );
}

fn check_contract_pays_and_receives_in_its_own_account(mode: i32) {
    let opening = 10_000_000;
    let mut rig = SaleRig::new(mode, opening);
    let (carrier, row) = rig.provider(KIND_CARRIER, rig.origin, opening);
    let destination = rig.destinations[0].0;
    let cell = rig.destinations[0].1;
    let owner = rig.owner();
    stock_remote_lot(&mut rig, owner, destination);
    rig.finance();
    let signed = assert_freight_contracted(&rig, owner, opening, cell);
    let saved = rig.sim.save();
    rig.reload(&saved);
    assert_shelf_lot_survives_reload(&rig, owner, row, (mode, &signed));
    rig.finance();
    assert_eq!(
        rig.sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .carriage
            .len(),
        1
    );
    rig.arrive(0);
    let sale = clear_market_order(
        rig.sim.context_mut(),
        MarketOrder {
            buyer: Account::Households(destination),
            cell,
            units: signed.units,
            limit: REMOTE_PRICE,
        },
    )
    .expect("the arrived facility title can now sell");
    assert_eq!(sale.fills[0].owner, owner);
    assert_eq!(sale.fills[0].units, signed.units);
    assert_eq!(sale.market_currency, signed.currency);
    assert!(sale.commission > 0);
    assert_sale_settled_in_owner_currency(&rig, (owner, carrier), opening, (&signed, &sale));
}

#[test]
fn quarterly_facility_sale_contracts_pays_and_receives_in_its_own_account() {
    for mode in [1, 2] {
        check_contract_pays_and_receives_in_its_own_account(mode);
    }
}

#[test]
fn quarterly_facility_sale_can_sell_the_exact_lot_to_a_trading_company() {
    for mode in [1, 2] {
        let opening = 10_000_000;
        let mut rig = SaleRig::new(mode, opening);
        let owner = rig.owner();
        let ctx = rig.sim.context_mut();
        let buyer = ctx.world.get_mut::<GroupTable>().add(
            KIND_TRADING_COMPANY,
            rig.origin,
            -1,
            opening,
            false,
        );
        let stock = ctx.world.get_mut::<MarketStore>();
        stock.price[rig.cell] = 15_000;
        stock.weekly_demand[rig.cell] = 1;
        assert_eq!(stock.withdraw_owned(rig.cell, owner, UNITS), UNITS);
        assert!(stock.consign_owned(rig.cell, Account::Households(rig.origin), 100));
        assert!(stock.consign_owned(rig.cell, owner, UNITS));
        let units = 2;
        assert!(stock.consign_owned(rig.cell, owner, units));
        rig.finance();
        let world = rig.sim.world();
        let stock = world.get::<MarketStore>();
        let trader_units = stock.owned_by(rig.cell, Account::Group(buyer));
        assert!(trader_units > 0);
        assert_eq!(
            UNITS + units,
            trader_units + stock.owned_by(rig.cell, owner)
        );
        let debit = opening - Account::Group(buyer).spendable(world).unwrap();
        assert!(debit > 0);
        let charges = world
            .journal
            .records()
            .iter()
            .filter(|post| {
                post.payer == owner
                    && matches!(
                        post.kind,
                        TransferKind::MarketCommission | TransferKind::StorageFee
                    )
            })
            .map(|post| post.amount)
            .sum::<i64>();
        assert_eq!(opening + debit - charges, owner.spendable(world).unwrap());
        assert!(world
            .get::<ContractTable>()
            .intermediation
            .shipments
            .is_empty());
    }
}

fn foreign_agency_and_carrier_homes(rig: &SaleRig, owner: Account) -> (i32, i32, i32) {
    let ctx = rig.sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let owner_currency = node_currency(nodes, owner.node(&ctx.world));
    let agent_home = (0..nodes.count() as i32)
        .find(|&node| node_currency(nodes, node) != owner_currency)
        .unwrap();
    let agent_currency = node_currency(nodes, agent_home);
    let carrier_home = (0..nodes.count() as i32)
        .find(|&node| ![owner_currency, agent_currency].contains(&node_currency(nodes, node)))
        .unwrap();
    (agent_home, carrier_home, owner_currency)
}

fn assert_agency_freight_contracted(
    rig: &SaleRig,
    owner: Account,
    (agent, carrier): (i32, i32),
    agent_currency: i32,
) {
    let world = rig.sim.world();
    let table = world.get::<ContractTable>();
    let (&carriage, terms) = table.intermediation.carriage.iter().next().unwrap();
    let agency = table.intermediation.agencies.values().next().unwrap();
    let escrow = &table.intermediation.escrows[&carriage];
    assert_eq!(terms.shipper, Account::Group(agent));
    assert_eq!(terms.carrier, Account::Group(carrier));
    assert_eq!(terms.currency, agent_currency);
    assert_eq!(escrow.currency, agent_currency);
    assert!(escrow.balance > 0);
    assert_eq!(agency.consignor, owner);
    assert_eq!(agency.custodian, Account::Group(agent));
    assert_eq!(agency.transport_contract, Some(carriage));
    assert_eq!(
        table.carriage_progress[&carriage].intake,
        CarriageIntake::MarketShelf
    );
    assert_eq!(
        agency.eta,
        terms.deadline_turn - terms.risk.deadline_margin + 1
    );
    assert_eq!(owner.spendable(world), Some(0));
    assert_eq!(rig.shelf(rig.cell) + terms.signed_units, UNITS);
}

fn check_agency_keeps_external_freight(mode: i32) {
    let source = FileDataSource::new(fullscale_data_dir());
    let mut rig = SaleRig::from_sim(sale_sim(mode, source), mode, 0);
    let owner = rig.owner();
    let (agency_home, carrier_home, owner_currency) = foreign_agency_and_carrier_homes(&rig, owner);
    let (agent, agent_row) = rig.provider(KIND_TRADING_COMPANY, agency_home, 100_000_000);
    let (carrier, _) = rig.provider(KIND_CARRIER, carrier_home, 100_000_000);
    let destination = rig.destinations[0].0;
    let destination_cell = rig.destinations[0].1;
    let ctx = rig.sim.context_mut();
    ctx.world
        .get_mut::<BankState>()
        .international_reserve
        .fill(100_000_000);
    ctx.world.get_mut::<MarketStore>().price[destination_cell] = REMOTE_PRICE;
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.destination[agent_row as usize] = rig.origin;
    agents.arrival_turn[agent_row as usize] = 100;
    let agent_currency = node_currency(ctx.services.get(), agency_home);
    let carrier_currency = node_currency(ctx.services.get(), carrier_home);
    rig.finance();
    assert_agency_freight_contracted(&rig, owner, (agent, carrier), agent_currency);
    let signed = rig.sim.save();
    rig.reload(&signed);
    assert!(
        rig.sim.save() == signed,
        "facility shelf signatures survive reload"
    );
    rig.arrive(0);
    let sale = clear_market_order(
        rig.sim.context_mut(),
        MarketOrder {
            buyer: Account::Households(destination),
            cell: destination_cell,
            units: UNITS,
            limit: REMOTE_PRICE,
        },
    )
    .expect("facility-titled agency stock sells only after arrival");
    assert_eq!(sale.market_currency, owner_currency);
    assert_eq!(sale.fills[0].owner, owner);
    let world = rig.sim.world();
    let nodes = rig.sim.context().services.get::<NodeTable>();
    let carrier_payment = world
        .journal
        .records()
        .iter()
        .find(|post| {
            post.payee == Account::Group(carrier) && post.kind == TransferKind::CarriageFreight
        })
        .expect("outside carrier receives its own currency");
    assert_eq!(
        node_currency(nodes, carrier_payment.payee.node(world)),
        carrier_currency
    );
    assert!(carrier_payment.amount > 0);
    assert!(owner.spendable(world).unwrap() > 0);
}

#[test]
#[ignore = "long gate: fullscale world with a third currency"]
fn quarterly_facility_sale_agency_keeps_the_external_freight_with_the_agent() {
    for mode in [1, 2] {
        check_agency_keeps_external_freight(mode);
    }
}

#[test]
fn quarterly_facility_sale_uses_an_employee_or_hires_before_finance() {
    for mode in [1, 2] {
        for employed in [true, false] {
            let mut rig = SaleRig::new(mode, 5_000_000);
            let row = rig.add_row(employed);
            begin_turn(rig.sim.context_mut()).unwrap();
            assert_eq!(payroll_employer(rig.sim.world(), row), Some(rig.employer));
            assert_eq!(rig.shelf(rig.cell), UNITS);
            assert_eq!(rig.direct_units(), 0);
            if employed {
                rig.finance();
            } else {
                let opening = rig.sim.save();
                rig.finance();
                let shipped = rig.sim.save();
                rig.reload(&opening);
                rig.finance();
                assert_eq!(rig.sim.save(), shipped);
            }
            assert_eq!(rig.shelf(rig.cell), 0);
            assert_eq!(
                rig.shelf(rig.destinations[0].1),
                0,
                "can only sell after arrival"
            );
            assert_eq!(rig.direct_units(), UNITS);
            rig.finance();
            assert_eq!(rig.direct_units(), UNITS, "a lot only dispatches once");
        }
    }
}

#[test]
fn quarterly_facility_sale_keeps_hire_when_households_buy_the_load() {
    for mode in [1, 2] {
        let mut rig = SaleRig::new(mode, 5_000_000);
        let row = rig.add_row(false);
        begin_turn(rig.sim.context_mut()).unwrap();
        assert_eq!(payroll_employer(rig.sim.world(), row), Some(rig.employer));
        assert_eq!(rig.sell_locally(), UNITS);
        rig.finance();
        let ctx = rig.sim.context_mut();
        run_payroll(&mut ctx.world, ctx.services.get(), 2, None, Some(13));
        assert!(ctx.world.journal.records().iter().any(|post| {
            post.payer == Account::Group(rig.employer) && post.kind == TransferKind::WeeklyWage
        }));
        assert_eq!(payroll_employer(&ctx.world, row), Some(rig.employer));
        assert_eq!(rig.direct_units(), 0);
        assert_eq!(rig.shelf(rig.cell), 0);
    }
}

#[test]
fn quarterly_facility_sale_leaves_stock_when_hire_cash_gate_fails() {
    for mode in [1, 2] {
        let mut rig = SaleRig::new(mode, 0);
        let row = rig.add_row(false);
        begin_turn(rig.sim.context_mut()).unwrap();
        rig.finance();
        assert_eq!(payroll_employer(rig.sim.world(), row), None);
        assert_eq!(rig.shelf(rig.cell), UNITS);
        assert_eq!(rig.direct_units(), 0);
    }
}

fn first_playable_quarter(mode: i32) -> (SaleRig, i32) {
    let mut rig = SaleRig::new(mode, 5_000_000);
    let row = rig.add_row(false);
    let ctx = rig.sim.context_mut();
    let turn = OPENING * 2;
    ctx.world.get_mut::<SimClock>().turn = turn;
    ctx.world.get_mut::<StartMark>().turn = turn;
    crate::scenario::place_player(ctx, rig.origin, 10_000).unwrap();
    assert!(ctx.world.journal.records().iter().any(|entry| {
        entry.turn == turn
            && entry.kind == TransferKind::Transfer
            && matches!(
                (entry.payer, entry.payee),
                (Account::Households(_), Account::Player(_))
            )
    }));
    (rig, row)
}

#[test]
fn facility_opening_hires_after_real_placement_on_the_first_playable_quarter() {
    for mode in [1, 2] {
        let (mut rig, row) = first_playable_quarter(mode);
        let placement_records = rig.sim.world().journal.records().to_vec();
        begin_turn(rig.sim.context_mut()).unwrap();
        assert_eq!(payroll_employer(rig.sim.world(), row), Some(rig.employer));
        assert_eq!(
            &rig.sim.world().journal.records()[..placement_records.len()],
            placement_records.as_slice()
        );
        assert_eq!(rig.shelf(rig.cell), UNITS);
        assert_eq!(rig.direct_units(), 0);
        rig.finance();
        assert_eq!(rig.shelf(rig.cell), 0);
        assert_eq!(rig.direct_units(), UNITS);
    }
}

#[cfg(feature = "testing")]
#[test]
fn facility_hire_is_replayed_before_commands_in_both_modes() {
    use crate::replay::{replay_turn, StepFile, StepResult};

    for mode in [1, 2] {
        let mut rig = SaleRig::new(mode, 5_000_000);
        let row = rig.add_row(false);
        let services = &rig.sim.context().services;
        let db = (*services.database).clone();
        let map = (*services.map).clone();

        let mut step = StepFile::record(&mut rig.sim).unwrap();
        let before = Simulation::load(db.clone(), map.clone(), &step.save).unwrap();
        assert_eq!(payroll_employer(before.world(), row), None);
        assert_eq!(payroll_employer(rig.sim.world(), row), Some(rig.employer));
        assert_eq!(step.records[0].label, "opening");
        assert!(step.records[0]
            .sections
            .iter()
            .any(|section| section.key == "agents.contracts"));
        assert_eq!(step.records[1].label, "system:agents.debt_service");
        assert_eq!(step.records[2].label, "system:core.commands");

        step.records.truncate(3);
        let systems = ["agents.debt_service", "core.commands"];
        let report = replay_turn(&step, &db, &map, &systems).unwrap();
        assert_eq!(
            report.steps,
            [
                "opening",
                "system:agents.debt_service",
                "system:core.commands"
            ]
            .map(|label| StepResult::Equal {
                label: label.into(),
            })
        );
    }
}

#[test]
fn facility_opening_rejects_a_non_placement_payment_on_the_start_turn() {
    for mode in [1, 2] {
        let (mut rig, row) = first_playable_quarter(mode);
        let request = opening_hire_request(&rig, row);
        let owner = rig.owner();
        let ctx = rig.sim.context_mut();
        assert_eq!(
            transfer(
                &mut ctx.world,
                Account::Group(rig.employer),
                owner,
                1,
                TransferKind::Transfer,
            ),
            1
        );
        let error = queue_facility_opening_hire(ctx, request).unwrap_err();
        assert!(error
            .to_string()
            .contains("employment requests must precede the quarter opening"));
        begin_turn(ctx).unwrap();
        assert_eq!(payroll_employer(rig.sim.world(), row), None);
        assert_eq!(rig.shelf(rig.cell), UNITS);
        assert_eq!(rig.direct_units(), 0);
    }
}

fn opening_hire_request(rig: &SaleRig, row: i32) -> HireRequest {
    let ctx = rig.sim.context();
    let turn = ctx.turn();
    let destination = rig.destinations[0].0;
    let travel = ctx
        .services
        .get::<RoadDistances>()
        .turns(rig.origin, destination)
        .unwrap();
    HireRequest {
        employer: rig.employer,
        row,
        loads: vec![DatedHireLoad {
            load: CarriageLoad {
                shipper: rig.owner(),
                source_holder: facility_market_holder(rig.origin),
                origin: rig.origin,
                destination,
                intake: CarriageIntake::MarketShelf,
                good: rig.good,
                units: UNITS,
                unit_value: i64::from(REMOTE_PRICE),
                latest_deadline: turn + travel + 1,
            },
            departure: turn,
            available_again: turn + travel + 1,
            trip_cost: TaxAmount::default(),
            outside: None,
        }],
    }
}

#[test]
fn facility_placement_does_not_relax_the_ordinary_hire_request_guard() {
    for mode in [1, 2] {
        let (mut rig, row) = first_playable_quarter(mode);
        let request = opening_hire_request(&rig, row);
        let ctx = rig.sim.context_mut();
        let error = queue_quarter_hire(ctx, request).unwrap_err();
        assert!(error
            .to_string()
            .contains("employment requests must precede the quarter opening"));
        assert_eq!(payroll_employer(rig.sim.world(), row), None);
    }
}
