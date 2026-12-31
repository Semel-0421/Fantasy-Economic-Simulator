use super::*;
use crate::agents::cargo::merchant_holder;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::KIND_CARRIER;
use crate::agents::intermediation::SettlementStatus;
use crate::agents::merchants::MerchantSystem;
use crate::agents::CargoTable;
use crate::economy::MarketStore;
use crate::pipeline::System;
use crate::stats::TransferKind;
use crate::world::RouteHazards;
use crate::{SimClock, Simulation, SimulationBuilder};
use fes_core::testing::written_roads_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

#[path = "quote_tests/asks.rs"]
mod asks;

struct QuoteFixture {
    sim: Simulation,
    load: CarriageLoad,
    rows: [i32; 2],
    travel: i32,
}

impl QuoteFixture {
    fn new(mode: CarriageMode) -> Self {
        let source = FileDataSource::new(written_roads_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.lod_mode = if mode.aggregate() { 2 } else { 1 };
        db.config.merchant_traits_enabled = false;
        db.config.merchant_upkeep.fill(2);
        db.config.labor_weekly_wage = 10;
        db.config.licensed_merchant_permille = 0;
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let origin = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
        let destination = nodes.try_find("aur_n1_r1_c1").unwrap().0;
        let travel = ctx
            .services
            .get::<crate::world::RoadDistances>()
            .turns(origin, destination)
            .unwrap();
        let good = ctx
            .services
            .database
            .try_get_good("grain", QualityGrade::Low)
            .unwrap()
            .0;
        let cell = ctx
            .world
            .get::<MarketStore>()
            .try_find_cell(destination as usize, good)
            .unwrap();
        assert!(ctx.world.get::<MarketStore>().consign_room(cell) >= 2);
        let detail = if mode.aggregate() {
            SimDetail::Aggregate
        } else {
            SimDetail::Detailed
        };
        ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
        ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
        ctx.world.get_mut::<PolicyState>().licensed.fill(0);
        let rows = [0, 1].map(|_| {
            let carrier =
                ctx.world
                    .get_mut::<GroupTable>()
                    .add(KIND_CARRIER, origin, -1, 1_000, false);
            let agents = ctx.world.get_mut::<AgentTable>();
            let row = agents.add(origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
            agents.group[row] = carrier;
            row as i32
        });
        let agents = ctx.world.get_mut::<AgentTable>();
        for row in 0..rows[0] as usize {
            agents.mode[row] = 0;
        }
        let shipper = agents.add(origin, OWNER_NPC, 0, 0, 1_000) as i32;
        let holder = merchant_holder(shipper);
        ctx.world.get_mut::<CargoTable>().change(holder, good, 2);
        let load = CarriageLoad {
            shipper: Account::Merchant(shipper),
            source_holder: holder,
            origin,
            destination,
            intake: CarriageIntake::MarketShelf,
            good,
            units: 2,
            unit_value: 20,
            latest_deadline: travel + 1,
        };
        ctx.world.journal.clear();
        Self {
            sim,
            load,
            rows,
            travel,
        }
    }

    fn offers(&self) -> [CarriageQuote; 2] {
        self.rows.map(|row| {
            quote_carriage(
                self.sim.context(),
                self.load,
                row,
                CarriageFaultForecast::default(),
            )
            .unwrap()
        })
    }

    fn outstanding(&self) -> (usize, i32, usize) {
        let world = self.sim.world();
        (
            world.journal.records().len(),
            world
                .get::<CargoTable>()
                .quantity_of(self.load.source_holder, self.load.good),
            world.get::<ContractTable>().intermediation.escrows.len(),
        )
    }

    fn walk_to_destination(&mut self) {
        let mut system = MerchantSystem::default();
        for turn in 0..=self.travel {
            let ctx = self.sim.context_mut();
            ctx.world.get_mut::<SimClock>().turn = turn;
            system.execute(ctx).unwrap();
        }
    }
}

#[test]
fn general_merchant_does_not_quote_outside_carriage() {
    use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;

    for mode in [CarriageMode::Detailed, CarriageMode::Aggregate] {
        let mut fixture = QuoteFixture::new(mode);
        let _ = fixture.offers();
        let row = fixture.rows[0];
        let ctx = fixture.sim.context_mut();
        let group = ctx.world.get::<AgentTable>().group[row as usize] as usize;
        ctx.world.get_mut::<GroupTable>().kind[group] = KIND_PRIVATE_ENTERPRISE;
        assert!(quote_carriage(ctx, fixture.load, row, CarriageFaultForecast::default()).is_none());
    }
}

fn assert_selection_rules(
    fixture: &QuoteFixture,
    offers: &[CarriageQuote; 3],
    winner: &CarriageQuote,
    before: (usize, i32, usize),
) {
    let load = fixture.load;
    let currency = winner.currency();
    assert_eq!(
        select_carriage(load, offers, currency, None),
        Some(CarriageChoice::Outside(winner.clone()))
    );
    let hire = TaxAmount::from_coins(winner.order.freight);
    assert_eq!(
        select_carriage(load, offers, currency, Some(hire)),
        Some(CarriageChoice::DirectHire)
    );
    let impossible = CarriageLoad {
        latest_deadline: fixture.travel,
        ..load
    };
    assert_eq!(select_carriage(impossible, offers, currency, None), None);
    assert!(quote_carriage(
        fixture.sim.context(),
        impossible,
        fixture.rows[0],
        CarriageFaultForecast::default()
    )
    .is_none());
    let missing = CarriageLoad {
        intake: CarriageIntake::FacilityInput(i32::MAX),
        ..load
    };
    assert!(quote_carriage(
        fixture.sim.context(),
        missing,
        fixture.rows[0],
        CarriageFaultForecast::default()
    )
    .is_none());
    assert_eq!(before, fixture.outstanding());
}

fn assert_licensing_blocks_acceptance(
    fixture: &mut QuoteFixture,
    winner: &CarriageQuote,
    before: (usize, i32, usize),
) {
    let load = fixture.load;
    fixture
        .sim
        .context_mut()
        .world
        .get_mut::<PolicyState>()
        .licensed
        .fill(1);
    assert!(quote_carriage(
        fixture.sim.context(),
        load,
        fixture.rows[0],
        CarriageFaultForecast::default()
    )
    .is_none());
    assert!(winner.clone().accept(fixture.sim.context_mut()).is_err());
    assert_eq!(before, fixture.outstanding());
    fixture
        .sim
        .context_mut()
        .world
        .get_mut::<PolicyState>()
        .licensed
        .fill(0);
}

fn assert_accepted_and_delivered(
    fixture: &mut QuoteFixture,
    contract: i32,
    mode: CarriageMode,
    (fare, currency): (i64, i32),
) {
    let load = fixture.load;
    assert_eq!(
        fixture.outstanding(),
        (1, if mode.aggregate() { load.units } else { 0 }, 1)
    );
    let table = fixture.sim.world().get::<ContractTable>();
    assert_eq!(table.intermediation.escrows[&contract].balance, fare);
    assert_eq!(table.intermediation.escrows[&contract].currency, currency);
    assert_eq!(table.detailed_carriage[&contract].row, fixture.rows[0]);
    let terms = &table.intermediation.carriage[&contract];
    assert_eq!(terms.deadline_turn, fixture.travel + 1);
    assert_eq!(terms.replacement_deadline_turn, fixture.travel + 5);
    assert_eq!(terms.risk.allowance_permille, 50);
    assert_eq!(terms.risk.weekly_penalty_permille, 15);
    assert_eq!(table.carriage_progress[&contract].intake, load.intake);

    fixture.walk_to_destination();
    let world = fixture.sim.world();
    let terms = &world.get::<ContractTable>().intermediation.carriage[&contract];
    assert_eq!(terms.delivered_units, load.units);
    assert_eq!(terms.status, SettlementStatus::Closed);
    assert_eq!(
        world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::CarriageFreight)
            .map(|record| record.amount)
            .sum::<i64>(),
        fare
    );
    assert!(world
        .journal
        .records()
        .iter()
        .any(|record| record.kind == TransferKind::InternalFunding
            && record.payee == Account::Merchant(fixture.rows[0])));
}

fn compare_and_accept(mode: CarriageMode) {
    let mut fixture = QuoteFixture::new(mode);
    let [winner, rival] = fixture.offers();
    let before = fixture.outstanding();
    assert_eq!(rival.order.freight, winner.order.freight);
    let mut late = rival.clone();
    late.deadline += 1;
    late.order.freight -= 1;
    let offers = [late, rival, winner.clone()];
    assert_selection_rules(&fixture, &offers, &winner, before);
    assert_licensing_blocks_acceptance(&mut fixture, &winner, before);
    let fare = winner.order.freight;
    let currency = winner.currency();
    let contract = winner.accept(fixture.sim.context_mut()).unwrap();
    assert_accepted_and_delivered(&mut fixture, contract, mode, (fare, currency));
}

#[test]
fn detailed_carriage_selects_a_feasible_row_and_escrows_only_on_acceptance() {
    compare_and_accept(CarriageMode::Detailed);
}

#[test]
fn aggregate_carriage_selects_a_feasible_row_and_escrows_only_on_acceptance() {
    compare_and_accept(CarriageMode::Aggregate);
}

#[test]
fn v45_direct_and_outside_worked_cases_use_the_same_quarter_and_load() {
    let fixed = |mode| {
        direct_hire_cost(
            mode,
            TaxAmount::from_coins(10),
            TaxAmount::from_coins(2),
            2,
            TaxAmount::from_coins(6),
        )
    };
    assert_eq!(fixed(CarriageMode::Detailed), TaxAmount::from_coins(162));
    assert_eq!(fixed(CarriageMode::Aggregate), TaxAmount::from_coins(140));
    let fare = |mode, utilization| {
        FreightForecast {
            risk: FreightRisk::Aggregate {
                route_loss: Fx::ZERO,
            },
            costs: TaxAmount::from_raw(projected_cost(mode, 10, 2, 2, (utilization, 13), 6)),
            fault_damages: TaxAmount::default(),
            fault_weeks: 0,
            weekly_penalty_permille: 15,
            receipt_fee: Fx::ZERO,
            tax_permille: 200,
        }
        .minimum_freight(200)
    };
    assert_eq!(fare(CarriageMode::Detailed, 2), Some(163));
    assert_eq!(fare(CarriageMode::Detailed, 8), Some(46));
    assert_eq!(fare(CarriageMode::Aggregate, 2), Some(141));
    assert_eq!(fare(CarriageMode::Aggregate, 8), Some(43));
}

#[test]
fn a_quote_counts_no_toll_for_a_trail_arrival() {
    use fes_core::RouteTerrain;

    let mut fixture = QuoteFixture::new(CarriageMode::Aggregate);
    let load = fixture.load;
    let ctx = fixture.sim.context_mut();
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(Fx::ONE.raw());
    tolls.specialty_surcharge.fill(0);
    let route = route_between(ctx, load.origin, load.destination, None).unwrap();
    let currency = node_currency(ctx.services.get::<NodeTable>(), load.origin);
    assert!(route_tolls(ctx, load, &route, currency) > 0);
    for &road in &route.roads {
        ctx.services.get_mut::<RouteTable>().terrain[road as usize] = RouteTerrain::Trail as u8;
    }
    assert_eq!(route_tolls(ctx, load, &route, currency), 0);
}
