use super::*;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::{KIND_CARRIER, KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::dispatch::{sign_agency_leg, DetailedOrder};
use crate::agents::intermediation::carriage::settlement::delay_penalty;
use crate::agents::intermediation::{CarriageIntake, SettlementStatus};
use crate::agents::{
    AgentTable, BankState, CargoTable, DevelopmentState, GroupTable, LodState, MerchantSystem,
};
use crate::economy::{clear_market_order, HouseholdCash, MarketOrder};
use crate::world::{RoadDistances, RouteHazards, RouteTable};
use crate::{SimClock, Simulation, SimulationBuilder, System};
use fes_core::det::det_hash;
use fes_core::testing::{flat_free_data_dir, fullscale_data_dir};
use fes_core::{DetRandom, Fx, SimDetail};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

#[path = "transport_tests/bankruptcy_tests.rs"]
mod bankruptcy;
#[path = "transport_tests/carrier_ask_tests.rs"]
mod carrier_ask;

const SEED: u64 = 42;
const FREIGHT: i64 = 1_000;
const PRICE: i32 = 13;
const MINIMUM_REVENUE: i64 = 700;

struct Lane {
    origin: i32,
    middle: Option<i32>,
    destination: i32,
    first: usize,
    second: Option<usize>,
    reverse: Option<usize>,
    good: i32,
}

impl Lane {
    fn find(ctx: &SimContext, multihop: bool) -> Self {
        let routes = ctx.services.get::<RouteTable>();
        let nodes = ctx.services.get::<NodeTable>();
        let markets = ctx.world.get::<MarketStore>();
        for first in 0..routes.count() {
            let origin = routes.from[first];
            let next = routes.to[first];
            if origin == next || nodes.continent[origin as usize] != nodes.continent[next as usize]
            {
                continue;
            }
            let reverse = outgoing(routes, next).find(|&r| routes.to[r] == origin);
            let second_hops = outgoing(routes, next).filter(|&r| {
                routes.to[r] != origin
                    && routes.to[r] != next
                    && nodes.continent[routes.to[r] as usize] == nodes.continent[origin as usize]
            });
            if !(multihop || reverse.is_some()) {
                continue;
            }
            let hops = if multihop {
                second_hops.map(Some).collect::<Vec<_>>()
            } else {
                vec![None]
            };
            if let Some(lane) = hops.into_iter().find_map(|second| {
                Self::through(markets, routes, (first, origin, next), (second, reverse))
            }) {
                return lane;
            }
        }
        panic!("the map has a domestic route with a shared light good");
    }

    fn through(
        markets: &MarketStore,
        routes: &RouteTable,
        (first, origin, next): (usize, i32, i32),
        (second, reverse): (Option<usize>, Option<usize>),
    ) -> Option<Self> {
        let destination = second.map_or(next, |r| routes.to[r]);
        let good = shared_light_good(markets, origin, next, destination)?;
        Some(Self {
            origin,
            middle: second.map(|_| next),
            destination,
            first,
            second,
            reverse,
            good,
        })
    }
}

/// The first light good sold at `origin` that the next and the final stop also trade.
fn shared_light_good(
    markets: &MarketStore,
    origin: i32,
    next: i32,
    destination: i32,
) -> Option<i32> {
    let first_cell = markets.market_cell_start[origin as usize] as usize;
    let end_cell = first_cell + markets.market_cell_count[origin as usize] as usize;
    let trades = |node: i32, good| markets.try_find_cell(node as usize, good).is_some();
    markets.cell_good[first_cell..end_cell]
        .iter()
        .copied()
        .find(|&good| {
            markets.good_weight[good as usize] <= 2
                && markets.good_size[good as usize] <= 2
                && trades(next, good)
                && trades(destination, good)
        })
}

fn outgoing(routes: &RouteTable, node: i32) -> impl Iterator<Item = usize> + '_ {
    let start = routes.out_start[node as usize] as usize;
    let end = start + routes.out_count[node as usize] as usize;
    routes.route_index[start..end].iter().map(|&r| r as usize)
}

fn transport_database(data: &FileDataSource, mode: i32) -> GameDatabase {
    let mut db = GameDatabase::load(data).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.lod_mode = mode;
    db.config.merchant_traits_enabled = false;
    db.config.merchant_flow_share = Fx::ZERO;
    db.config.merchant_vehicle_danger.fill(Fx::ONE);
    db.config.encounter_cargo_loss = if mode == 1 {
        Fx::from_ratio(1, 2)
    } else {
        Fx::ONE
    };
    db.config.road_danger_reduction = Fx::ZERO;
    db.config.licensed_merchant_permille = 1_000;
    db.config.exchange_fee = Fx::ZERO;
    db.config.market_commission_permille = 0;
    db.config.market_storage_permille_per_week = 0;
    crate::testing::stop_spoilage(&mut db);
    db
}

fn party_homes(ctx: &SimContext, lane: &Lane, foreign_parties: bool) -> (i32, i32) {
    if !foreign_parties {
        return (lane.origin, lane.origin);
    }
    let nodes = ctx.services.get::<NodeTable>();
    let local = node_currency(nodes, lane.destination);
    let owner_home = (0..nodes.count())
        .find(|&n| node_currency(nodes, n as i32) != local)
        .unwrap() as i32;
    let owner_currency = node_currency(nodes, owner_home);
    let agent_home = (0..nodes.count())
        .find(|&n| ![local, owner_currency].contains(&node_currency(nodes, n as i32)))
        .expect("fullscale includes a third currency") as i32;
    (owner_home, agent_home)
}

struct Rig {
    sim: Simulation,
    merchants: MerchantSystem,
    lane: Lane,
    row: i32,
    agent_row: i32,
    source_holder: i32,
    owner: Account,
    agent: Account,
    carrier: i32,
    destination_cell: usize,
    mode: i32,
    own_vehicle: bool,
    first_weeks: i32,
    reverse_weeks: i32,
    danger: Fx,
}

impl Rig {
    fn new(mode: i32, own_vehicle: bool, multihop: bool, foreign_parties: bool) -> Self {
        let data = FileDataSource::new(if foreign_parties {
            fullscale_data_dir()
        } else {
            flat_free_data_dir()
        });
        let db = transport_database(&data, mode);
        let mut sim = SimulationBuilder::new(db, MapDef::load(&data).unwrap(), SEED)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let lane = Lane::find(ctx, multihop);
        let (owner_home, agent_home) = party_homes(ctx, &lane, foreign_parties);
        let groups = ctx.world.get_mut::<GroupTable>();
        let owner_id = groups.add(KIND_PRIVATE_ENTERPRISE, owner_home, -1, 0, false);
        let agent_id = groups.add(KIND_TRADING_COMPANY, agent_home, -1, 100_000, false);
        let carrier = if own_vehicle {
            agent_id
        } else {
            groups.add(KIND_CARRIER, lane.origin, -1, 100_000, false)
        };
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.mode.fill(0);
        let source_row = agents.add(lane.origin, OWNER_NPC, 0, 0, 0);
        let row = loop {
            let row = agents.add(lane.origin, OWNER_NPC, 0, 0, 0);
            let mut rng =
                DetRandom::for_key(SEED, 0, det_hash::of("agents.encounters"), row as i32, 1);
            rng.next_fx01();
            if rng.next_int(2) != 0 {
                break row;
            }
        };
        agents.mode[row] = MODE_AUTOMATED;
        agents.vehicle[row] = 2;
        agents.group[row] = carrier;
        let agent_row = if own_vehicle {
            row
        } else {
            let agent_row = agents.add(lane.origin, OWNER_NPC, 0, 0, 0);
            agents.group[agent_row] = agent_id;
            agent_row
        };
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.lots = Default::default();
        let destination_cell = markets
            .try_find_cell(lane.destination as usize, lane.good)
            .unwrap();
        markets.price[destination_cell] = PRICE;
        ctx.world.get_mut::<DevelopmentState>().security.fill(0);
        ctx.world
            .get_mut::<BankState>()
            .international_reserve
            .fill(1_000_000);
        ctx.world.journal.clear();
        let mut rig = Self {
            sim,
            merchants: MerchantSystem::default(),
            lane,
            row: row as i32,
            agent_row: agent_row as i32,
            source_holder: merchant_holder(source_row as i32),
            owner: Account::Group(owner_id),
            agent: Account::Group(agent_id),
            carrier,
            destination_cell,
            mode,
            own_vehicle,
            first_weeks: 2,
            reverse_weeks: 1,
            danger: Fx::ZERO,
        };
        rig.apply_route_controls();
        rig
    }

    fn apply_route_controls(&mut self) {
        let ctx = self.sim.context_mut();
        let routes = ctx.services.get_mut::<RouteTable>();
        routes.travel_turns.fill(20);
        routes.travel_turns[self.lane.first] = self.first_weeks;
        if let Some(second) = self.lane.second {
            routes.travel_turns[second] = 2;
        }
        if let Some(reverse) = self.lane.reverse {
            routes.travel_turns[reverse] = self.reverse_weeks;
        }
        let roads = RoadDistances::build(ctx.services.get(), ctx.services.get(), 12);
        *ctx.services.get_mut::<RoadDistances>() = roads;
        ctx.services
            .get_mut::<LodState>()
            .detail
            .fill(if self.mode == 1 {
                SimDetail::Detailed as u8
            } else {
                SimDetail::Aggregate as u8
            });
        let hazards = ctx.services.get_mut::<RouteHazards>();
        hazards.base_danger.fill(0);
        hazards.base_danger[self.lane.first] = self.danger.raw();
    }

    fn sign(&mut self, units: i32, weeks: i32) -> (i32, i32) {
        use super::super::expected_profit::{expected_profit, ProfitForecast};
        use super::super::tax::TaxAmount;

        let ctx = self.sim.context_mut();
        let eta = ctx
            .services
            .get::<RoadDistances>()
            .turns(self.lane.origin, self.lane.destination)
            .unwrap();
        let gain = expected_profit(
            ProfitForecast {
                revenue: TaxAmount::from_coins(1),
                ..ProfitForecast::default()
            },
            0,
            ExpectedProfit::ZERO,
        );
        let agency = sign(
            ctx,
            ShelfAgreement {
                consignor: self.owner,
                custodian: self.agent,
                agent_row: self.agent_row,
                destination: self.lane.destination,
                good: self.lane.good,
                units,
                eta,
                weeks,
                unit_floor: 1,
                minimum_units: units,
                minimum_revenue: MINIMUM_REVENUE,
                commission_permille: 100,
                penalty_permille: 200,
                waive_penalty: false,
            },
            gain,
            gain,
        )
        .unwrap();
        ctx.world.get_mut::<CargoTable>().add_lot(
            self.source_holder,
            self.lane.good,
            CargoLot::loaded(units, None, self.lane.origin).with_delivery_title(self.owner),
        );
        let risk = if self.own_vehicle {
            RiskTerms::default()
        } else {
            RiskTerms {
                allowance_permille: 50,
                replacement_weeks: 4,
                weekly_penalty_permille: 15,
                deadline_margin: 1,
                ..RiskTerms::default()
            }
        };
        let carriage = sign_agency_leg(
            ctx,
            DetailedOrder {
                shipper: self.agent,
                carrier: self.carrier,
                row: self.row,
                source_holder: self.source_holder,
                destination: self.lane.destination,
                intake: CarriageIntake::MarketShelf,
                good: self.lane.good,
                units,
                unit_price: i64::from(PRICE),
                freight: if self.own_vehicle { 0 } else { FREIGHT },
                risk,
            },
            self.mode == 2,
            agency,
            self.owner,
            self.own_vehicle,
            None,
        )
        .unwrap();
        (agency, carriage)
    }

    fn run(&mut self, week: i32) {
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = week;
        observe_week(ctx);
        self.merchants.execute(ctx).unwrap();
        finish_week(ctx);
        ctx.world.get_mut::<SimClock>().turn = week + 1;
    }

    fn restore(&mut self) {
        let ctx = self.sim.context();
        let before = self.sim.save();
        self.sim = Simulation::load(
            (*ctx.services.database).clone(),
            (*ctx.services.map).clone(),
            &before,
        )
        .unwrap();
        self.merchants = MerchantSystem::default();
        assert_eq!(self.sim.save(), before);
        self.apply_route_controls();
    }

    fn contracts(&self) -> &ContractTable {
        self.sim.world().get::<ContractTable>()
    }

    fn markets(&self) -> &MarketStore {
        self.sim.world().get::<MarketStore>()
    }

    fn cell(&self, node: i32) -> usize {
        self.markets()
            .try_find_cell(node as usize, self.lane.good)
            .unwrap()
    }

    fn cargo_units(&self, carriage: i32, replacement: bool) -> i32 {
        let owner = if replacement {
            Account::Group(self.carrier)
        } else {
            self.owner
        };
        self.sim
            .world()
            .get::<CargoTable>()
            .basis_lots()
            .filter(|(holder, good, lot)| {
                *holder == merchant_holder(self.row)
                    && *good == self.lane.good
                    && lot.contract_id() == Some(carriage)
                    && lot.is_replacement() == replacement
                    && lot.title() == Some(owner)
            })
            .map(|(_, _, lot)| lot.units)
            .sum()
    }

    fn lose_to_carrier_fault(&mut self, carriage: i32, units: i32) {
        let world = &mut self.sim.context_mut().world;
        let lost = world.get_mut::<CargoTable>().take_carriage(
            merchant_holder(self.row),
            self.lane.good,
            Some(carriage),
            units,
        );
        assert_eq!(lost.iter().map(|lot| lot.units).sum::<i32>(), units);
        let table = world.get_mut::<ContractTable>();
        table
            .intermediation
            .carriage
            .get_mut(&carriage)
            .unwrap()
            .losses
            .push(Loss {
                cause: LossCause::Spoilage,
                units,
            });
        if let Some(shipment) = table.intermediation.shipments.get_mut(&carriage) {
            shipment.units -= units;
        }
    }

    fn assert_ordinary(&self, cell: usize, expected: i32) {
        let lots = self
            .markets()
            .titled_lots()
            .filter(|(at, lot)| *at == cell && lot.owner == self.owner);
        let mut units = 0;
        for (_, lot) in lots {
            assert!(lot.agency.is_none());
            units += lot.units;
        }
        assert_eq!(units, expected);
    }

    fn agency_shelf_units(&self, agency: i32) -> i32 {
        self.markets()
            .titled_lots()
            .filter(|(cell, lot)| {
                *cell == self.destination_cell
                    && lot.owner == self.owner
                    && lot.agency.is_some_and(|custody| custody.contract == agency)
            })
            .map(|(_, lot)| lot.units)
            .sum()
    }
}

fn paid_to(world: &WorldState, recipient: Account, kind: TransferKind) -> i64 {
    world
        .journal
        .records()
        .iter()
        .filter(|entry| entry.payee == recipient && entry.kind == kind)
        .map(|entry| entry.amount)
        .sum()
}

fn assert_outside_settlement(rig: &Rig, carriage: i32, expected_fault_weeks: i32) {
    let table = rig.contracts();
    let terms = &table.intermediation.carriage[&carriage];
    let progress = &table.carriage_progress[&carriage];
    assert_eq!(terms.status, SettlementStatus::Closed);
    assert_eq!(
        (progress.original_paid, progress.original_refunded),
        (FREIGHT, 0)
    );
    assert_eq!(progress.fault_weeks, expected_fault_weeks);
    let delay = delay_penalty(FREIGHT, 15, expected_fault_weeks, LossCause::Late);
    assert_eq!((terms.penalty, progress.penalties_paid), (delay, delay));
    assert_eq!(
        paid_to(rig.sim.world(), rig.agent, TransferKind::DelayPenalty),
        delay
    );
    assert_eq!(table.intermediation.escrows[&carriage].balance, 0);
}

fn assert_raid_recorded(rig: &mut Rig, agency: i32, carriage: i32, lost: i32) {
    let terms = &rig.contracts().intermediation.agencies[&agency];
    assert_eq!(
        terms.losses,
        [Loss {
            cause: LossCause::Raid,
            units: lost
        }]
    );
    assert_eq!(
        adjusted_minima(terms),
        (100 - lost, 7 * i64::from(100 - lost))
    );
    assert_eq!(terms.unit_floor, 1);
    assert_eq!(rig.cargo_units(carriage, false), 100 - lost);
    rig.restore();
}

/// Blocks the destination shelf, retries the delivery and reopens part of it; returns the
/// destination cell, the blocker and the shelf size.
fn block_and_reopen_shelf(
    rig: &mut Rig,
    agency: i32,
    carriage: i32,
    lost: i32,
) -> (usize, Account, i32) {
    let destination = rig.destination_cell;
    let blocker = Account::Households(rig.lane.destination);
    let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
    let size = markets.consign_room(destination);
    assert!(markets.consign_owned(destination, blocker, size));
    rig.run(1);
    rig.run(2);
    assert_eq!(rig.cargo_units(carriage, false), 100 - lost);
    assert_eq!(rig.contracts().agency_shelf[&agency].arrived, None);
    assert_eq!(rig.agency_shelf_units(agency), 0);
    let opened = 10;
    let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
    assert_eq!(markets.withdraw_owned(destination, blocker, opened), opened);
    rig.run(3);
    assert_eq!(rig.cargo_units(carriage, false), 100 - lost - opened);
    assert_eq!(rig.agency_shelf_units(agency), opened);
    assert_eq!(rig.contracts().agency_shelf[&agency].arrived, Some(3));
    rig.restore();
    (destination, blocker, size)
}

fn assert_shelf_sells_after_reopening(
    rig: &mut Rig,
    (agency, carriage, lost): (i32, i32, i32),
    (destination, blocker, size): (usize, Account, i32),
) {
    let opened = 10;
    assert_eq!(rig.cargo_units(carriage, false), 100 - lost - opened);
    assert_eq!(rig.agency_shelf_units(agency), opened);
    let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
    assert_eq!(
        markets.withdraw_owned(destination, blocker, size - opened),
        size - opened
    );
    rig.run(4);

    assert_eq!(rig.cargo_units(carriage, false), 0);
    assert_eq!(rig.contracts().agency_shelf[&agency].arrived, Some(3));
    let cargo: Vec<_> = rig
        .markets()
        .titled_lots()
        .filter(|(at, lot)| *at == destination && lot.owner == rig.owner)
        .collect();
    assert_eq!(cargo.len(), 2);
    assert_eq!(
        cargo.iter().map(|(_, lot)| lot.units).sum::<i32>(),
        100 - lost
    );
    assert!(cargo.iter().all(|(_, lot)| lot.agency
        == Some(ShelfCustody {
            contract: agency,
            custodian: rig.agent,
        })));
    let groups = rig.sim.context_mut().world.get_mut::<GroupTable>();
    let buyer = Account::Group(groups.add(
        KIND_PRIVATE_ENTERPRISE,
        rig.lane.destination,
        -1,
        100,
        false,
    ));
    let sale = clear_market_order(
        rig.sim.context_mut(),
        MarketOrder {
            buyer,
            cell: destination,
            units: 5,
            limit: PRICE,
        },
    )
    .unwrap();
    assert_eq!(sale.gross, 65);
    assert_eq!(
        paid_to(rig.sim.world(), rig.owner, TransferKind::Purchase),
        65
    );
    assert_eq!(
        paid_to(rig.sim.world(), rig.agent, TransferKind::AgencyCommission),
        6
    );
    let terms = &rig.contracts().intermediation.carriage[&carriage];
    assert!(terms.replacement.is_none());
}

#[test]
fn own_raid_reconciles_after_reload_and_retries_full_shelf_in_both_modes() {
    for (mode, danger, lost) in [(1, Fx::ONE, 50), (2, Fx::from_permille(400), 20)] {
        let mut rig = Rig::new(mode, true, false, false);
        rig.danger = danger;
        rig.apply_route_controls();
        let (agency, carriage) = rig.sign(100, 12);
        rig.run(0);
        assert_raid_recorded(&mut rig, agency, carriage, lost);
        let shelf = block_and_reopen_shelf(&mut rig, agency, carriage, lost);
        assert_shelf_sells_after_reopening(&mut rig, (agency, carriage, lost), shelf);
    }
}

#[test]
fn own_cargo_returns_at_next_detailed_node_after_expiry() {
    let mut rig = Rig::new(1, true, true, false);
    let (agency, carriage) = rig.sign(20, 5);
    rig.first_weeks = 6;
    rig.apply_route_controls();
    for week in 0..=4 {
        rig.run(week);
    }
    assert_eq!(
        rig.contracts().intermediation.agencies[&agency].closed_turn,
        Some(4)
    );
    assert_eq!(rig.cargo_units(carriage, false), 20);
    rig.restore();
    for week in 5..=8 {
        rig.run(week);
    }

    assert_eq!(rig.cargo_units(carriage, false), 0);
    rig.assert_ordinary(rig.cell(rig.lane.middle.unwrap()), 20);
    rig.assert_ordinary(rig.destination_cell, 0);
    let terms = &rig.contracts().intermediation.agencies[&agency];
    assert_eq!(terms.penalty, 140);
    assert!(terms.sales.is_empty());
}

#[test]
fn outside_raid_refunds_the_agent_even_with_affordable_replacements() {
    for (mode, danger, lost) in [(1, Fx::ONE, 50), (2, Fx::from_permille(400), 20)] {
        let mut rig = Rig::new(mode, false, false, false);
        rig.danger = danger;
        rig.apply_route_controls();
        let (agency, carriage) = rig.sign(100, 12);
        rig.run(0);
        let origin_cell = rig.cell(rig.lane.origin);
        let supplier = Account::Households(rig.lane.origin);
        let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
        markets.price[origin_cell] = 1;
        assert!(markets.consign_owned(origin_cell, supplier, lost));
        rig.restore();
        for week in 1..=7 {
            rig.run(week);
        }

        let table = rig.contracts();
        let terms = &table.intermediation.carriage[&carriage];
        let progress = &table.carriage_progress[&carriage];
        let refund = i64::from(lost) * FREIGHT / 100;
        assert_eq!(terms.status, SettlementStatus::Closed);
        assert_eq!(terms.delivered_units, 100 - lost);
        assert!(terms.replacement.is_none());
        assert_eq!(
            (progress.original_paid, progress.original_refunded),
            (FREIGHT - refund, refund)
        );
        assert_eq!(table.intermediation.escrows[&carriage].balance, 0);
        assert_eq!(
            paid_to(rig.sim.world(), rig.agent, TransferKind::Withdraw),
            refund
        );
        assert_eq!(
            paid_to(rig.sim.world(), rig.agent, TransferKind::DelayPenalty),
            0
        );
        assert_eq!(rig.markets().owned_by(origin_cell, supplier), lost);
        let terms = &table.intermediation.agencies[&agency];
        assert_eq!(
            adjusted_minima(terms),
            (100 - lost, 7 * i64::from(100 - lost))
        );
        assert_eq!(
            terms.losses,
            [Loss {
                cause: LossCause::Raid,
                units: lost
            }]
        );
    }
}

#[test]
fn outside_original_finishes_multihop_route_after_agency_expiry() {
    for mode in [1, 2] {
        let mut rig = Rig::new(mode, false, true, false);
        let (agency, carriage) = rig.sign(20, 5);
        rig.first_weeks = 6;
        rig.apply_route_controls();
        for week in 0..=4 {
            rig.run(week);
        }
        assert_eq!(rig.cargo_units(carriage, false), 20);
        let mut terms = rig.contracts().intermediation.agencies[&agency].clone();
        assert_eq!((terms.closed_turn, terms.penalty), (Some(4), 140));
        rig.restore();
        for week in 5..=8 {
            rig.run(week);
        }

        rig.assert_ordinary(rig.cell(rig.lane.middle.unwrap()), 0);
        rig.assert_ordinary(rig.destination_cell, 20);
        assert_eq!(rig.cargo_units(carriage, false), 0);
        assert_eq!(
            rig.contracts().intermediation.carriage[&carriage].delivered_units,
            20
        );
        terms.loading = LoadingState::Unloaded;
        assert_eq!(rig.contracts().intermediation.agencies[&agency], terms);
        assert_outside_settlement(&rig, carriage, 3);
        assert_eq!(
            paid_to(rig.sim.world(), rig.owner, TransferKind::AgencyPenalty),
            140
        );
    }
}

#[test]
fn outside_in_kind_replacement_retains_title_after_agency_expiry() {
    for mode in [1, 2] {
        let mut rig = Rig::new(mode, false, false, false);
        let (agency, carriage) = rig.sign(20, 5);
        rig.run(0);
        rig.lose_to_carrier_fault(carriage, 9);
        let origin_cell = rig.cell(rig.lane.origin);
        let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
        markets.price[origin_cell] = 8;
        assert!(markets.consign_owned(origin_cell, Account::Households(rig.lane.origin), 8));
        for week in 1..=4 {
            rig.run(week);
        }

        let mut terms = rig.contracts().intermediation.agencies[&agency].clone();
        assert_eq!((terms.closed_turn, terms.penalty), (Some(4), 140));
        assert_eq!(adjusted_minima(&terms), (20, 700));
        assert_eq!(rig.cargo_units(carriage, true), 8);
        rig.assert_ordinary(rig.destination_cell, 11);
        rig.restore();
        for week in 5..=7 {
            rig.run(week);
        }
        rig.assert_ordinary(rig.destination_cell, 19);
        assert_eq!(rig.cargo_units(carriage, true), 0);
        terms.loading = LoadingState::Unloaded;
        assert_eq!(rig.contracts().intermediation.agencies[&agency], terms);
        let outside = &rig.contracts().intermediation.carriage[&carriage];
        let replacement = outside.replacement.as_ref().unwrap();
        assert_eq!(
            (outside.delivered_units, replacement.delivered_units),
            (11, 8)
        );
        assert_eq!(replacement.owner, Account::Group(rig.carrier));
        assert_eq!(replacement.freight_deposited, 0);
        assert_eq!(rig.contracts().carriage_progress[&carriage].damages_paid, 0);
        assert_outside_settlement(&rig, carriage, 3);
    }
}

/// Sets distinct rates for the three parties' currencies; returns the owner's and the agent's.
fn set_foreign_rates(rig: &mut Rig) -> (i32, i32) {
    let world = rig.sim.world();
    let nodes = rig.sim.context().services.get::<NodeTable>();
    let owner_currency = node_currency(nodes, rig.owner.node(world));
    let agent_currency = node_currency(nodes, rig.agent.node(world));
    let carrier_currency = node_currency(nodes, Account::Group(rig.carrier).node(world));
    assert_ne!(owner_currency, agent_currency);
    assert_ne!(owner_currency, carrier_currency);
    assert_ne!(carrier_currency, agent_currency);
    let rates = &mut rig
        .sim
        .context_mut()
        .world
        .get_mut::<CurrencyState>()
        .exchange_rate;
    rates[carrier_currency as usize] = Fx::ONE;
    rates[owner_currency as usize] = Fx::from_int(2);
    rates[agent_currency as usize] = Fx::from_int(4);
    (owner_currency, agent_currency)
}

fn assert_fault_damages_settled(
    rig: &Rig,
    (agency, carriage): (i32, i32),
    (owner_currency, agent_currency): (i32, i32),
) {
    let table = rig.contracts();
    let terms = &table.intermediation.carriage[&carriage];
    let progress = &table.carriage_progress[&carriage];
    assert_eq!(terms.status, SettlementStatus::Closed);
    assert_eq!(terms.currency, agent_currency);
    assert_eq!(progress.original_paid, FREIGHT);
    // One allowance unit leaves nine uncompensated units. The deadline conversion floors 117/2.
    assert_eq!(progress.damages_paid, 58);
    assert_eq!(
        paid_to(rig.sim.world(), rig.owner, TransferKind::CarriageDamages),
        58
    );
    assert_eq!(
        paid_to(rig.sim.world(), rig.agent, TransferKind::DelayPenalty),
        60
    );
    assert!(terms
        .settlements
        .iter()
        .any(|settlement| { settlement.damages == 58 && settlement.currency == owner_currency }));
    assert!(terms
        .settlements
        .iter()
        .any(|settlement| { settlement.penalty == 60 && settlement.currency == agent_currency }));
    let terms = &table.intermediation.agencies[&agency];
    assert_eq!(terms.cash_compensated_units, 9);
    assert_eq!(adjusted_minima(terms), (12, 400));
}

#[test]
#[ignore = "long gate: fullscale world with foreign parties"]
fn outside_fault_damages_use_consignor_currency_at_original_deadline() {
    let mut rig = Rig::new(1, false, false, true);
    let (owner_currency, agent_currency) = set_foreign_rates(&mut rig);
    let (agency, carriage) = rig.sign(21, 12);
    let table = rig.contracts();
    let deadline = table.intermediation.carriage[&carriage].deadline_turn;
    assert_eq!(
        table.intermediation.escrows[&carriage].currency,
        agent_currency
    );
    rig.run(0);
    rig.lose_to_carrier_fault(carriage, 10);
    for week in 1..=deadline {
        rig.run(week);
    }
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<CurrencyState>().exchange_rate[owner_currency as usize] = Fx::from_int(4);
    ctx.world.get_mut::<MarketStore>().price[rig.destination_cell] = 31;
    rig.restore();
    for week in deadline + 1..=deadline + 4 {
        rig.run(week);
    }
    assert_fault_damages_settled(&rig, (agency, carriage), (owner_currency, agent_currency));
}

fn assert_own_vehicle_quote(rig: &Rig, quote: &super::offer::AgencyQuote) {
    assert!(quote.is_own_vehicle());
    assert_eq!(quote.order().row, rig.row);
    let agreement = *quote.agreement();
    assert_eq!(agreement.destination, rig.lane.destination);
    assert_eq!(
        (agreement.eta, agreement.weeks, agreement.penalty_permille),
        (3, 12, 200)
    );
    assert_eq!((agreement.units, agreement.minimum_units), (20, 20));
    assert!(agreement.minimum_revenue > 0);
    assert!(agreement.commission_permille > 0);
}

#[test]
fn live_quote_accepts_and_delivers_to_the_forecast_market_in_both_modes() {
    use super::offer::{quote_agency, AgencyLoad};

    for mode in [1, 2] {
        let mut rig = Rig::new(mode, true, false, false);
        let origin_cell = rig.cell(rig.lane.origin);
        let destination_cell = rig.destination_cell;
        let load = AgencyLoad {
            consignor: rig.owner,
            source_holder: rig.source_holder,
            origin: rig.lane.origin,
            good: rig.lane.good,
            units: 20,
        };
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 1;
        ctx.world.get_mut::<CargoTable>().add_lot(
            load.source_holder,
            load.good,
            CargoLot::loaded(load.units, None, load.origin).with_delivery_title(load.consignor),
        );
        let cash = ctx.world.get_mut::<HouseholdCash>();
        cash.cash.fill(100_000_000);
        cash.pending_units[origin_cell] = 100;
        cash.pending_units[destination_cell] = 100;
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.weekly_demand[origin_cell] = 100;
        markets.weekly_demand[destination_cell] = 100;
        markets.price[origin_cell] = 1_000;
        markets.price[destination_cell] = 20_000;

        let before = rig.sim.save();
        let quote = quote_agency(rig.sim.context(), load, rig.row)
            .expect("funded demand at the reachable destination pays for own carriage");
        assert_eq!(rig.sim.save(), before);
        assert_own_vehicle_quote(&rig, &quote);

        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<MarketStore>().price[destination_cell] = 0;
        let before_rejection = rig.sim.save();
        assert!(quote.clone().accept(rig.sim.context_mut()).is_err());
        assert_eq!(rig.sim.save(), before_rejection);
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<MarketStore>().price[destination_cell] = 20_000;
        let agency = quote.accept(ctx).unwrap();
        for week in 1..=3 {
            rig.run(week);
        }
        assert_eq!(rig.contracts().agency_shelf[&agency].arrived, Some(3));
        let lots: Vec<_> = rig
            .markets()
            .titled_lots()
            .filter(|(cell, lot)| *cell == destination_cell && lot.owner == load.consignor)
            .collect();
        assert_eq!(
            lots.iter().map(|(_, lot)| lot.units).sum::<i32>(),
            load.units
        );
        assert!(lots.iter().all(|(_, lot)| lot
            .agency
            .is_some_and(|shelf| { shelf.contract == agency && shelf.custodian == rig.agent })));
    }
}
