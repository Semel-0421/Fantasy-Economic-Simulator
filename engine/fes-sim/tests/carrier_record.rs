//! Carriers ask by their founder's character and pay for their record (dispositions design 7.10, T1
//! and T2).
use crate::common::metals::set_turn;
use crate::common::{build, written_roads_config};
use fes_core::{QualityGrade, SimDetail};
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::KIND_CARRIER;
use fes_sim::agents::intermediation::carriage::{
    fault_forecast, marked_up, quote_carriage, select_carriage, CarriageChoice,
    CarriageFaultForecast, CarriageLoad, CarriageQuote,
};
use fes_sim::agents::intermediation::tax::TaxAmount;
use fes_sim::agents::intermediation::{CarriageIntake, Loss, LossCause, SettlementStatus};
use fes_sim::agents::trade_books::TradeBooks;
use fes_sim::agents::{AgentTable, CargoTable, ContractTable, GroupTable, LodState, PolicyState};
use fes_sim::stats::Account;
use fes_sim::world::{NodeTable, RoadDistances, RouteHazards};
use fes_sim::{Simulation, SimulationBuilder, WorldState};

const CAUTIOUS: u8 = 0;
const NORMAL: u8 = 1;
const BOLD: u8 = 2;
const UNITS: i32 = 10;
const LINES: &[&str] = &[
    "trail.max_per_place,0",
    "labor.weekly_wage,10",
    "merchants.continent.upkeep,2",
    "merchants.nation.upkeep,2",
    "merchants.region.upkeep,2",
    "merchants.city.upkeep,2",
    "merchants.village.upkeep,2",
];

/// A merchant in a village with goods for the town, and two carriers beside it. Nobody else acts.
struct Stand {
    sim: Simulation,
    load: CarriageLoad,
    carriers: [i32; 2],
    rows: [i32; 2],
}

impl Stand {
    fn new(detail: SimDetail) -> Self {
        let source = written_roads_config(LINES);
        let systems = build(&source, 42).system_infos();
        let others = systems.iter().filter(|(id, ..)| *id != "agents.merchants");
        let builder = SimulationBuilder::from_data(&source, 42).unwrap();
        let builder = others.fold(builder, |builder, &(id, ..)| builder.remove_system(id));
        let mut sim = builder.build().unwrap();
        let ctx = sim.context_mut();
        ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
        ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
        let nodes = ctx.services.get::<NodeTable>();
        let [origin, destination] =
            ["aur_n1_r1_c1_v1", "aur_n1_r1_c1"].map(|key| nodes.try_find(key).unwrap().0);
        let roads = ctx.services.get::<RoadDistances>();
        let travel = roads.turns(origin, destination).unwrap();
        let goods = &ctx.services.database;
        let good = goods.try_get_good("grain", QualityGrade::Low).unwrap().0;
        let world = &mut ctx.world;
        world.get_mut::<PolicyState>().licensed.fill(0);
        world.get_mut::<AgentTable>().mode.fill(0);
        let carriers = [(); 2].map(|()| {
            let groups = world.get_mut::<GroupTable>();
            groups.add(KIND_CARRIER, origin, -1, 100_000, false)
        });
        let agents = world.get_mut::<AgentTable>();
        let rows = carriers.map(|carrier| {
            let row = agents.add(origin, OWNER_NPC, 2, MODE_AUTOMATED, 0);
            agents.group[row] = carrier;
            row as i32
        });
        let shipper = agents.add(origin, OWNER_NPC, 0, 0, 100_000) as i32;
        let holder = merchant_holder(shipper);
        world
            .get_mut::<CargoTable>()
            .change(holder, good, 2 * UNITS);
        let load = CarriageLoad {
            shipper: Account::Merchant(shipper),
            source_holder: holder,
            origin,
            destination,
            intake: CarriageIntake::MarketShelf,
            good,
            units: UNITS,
            unit_value: 200,
            latest_deadline: travel + 1,
        };
        let mut stand = Self {
            sim,
            load,
            carriers,
            rows,
        };
        stand.set_styles([BOLD; 2]);
        stand
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn set_styles(&mut self, styles: [u8; 2]) {
        for (carrier, style) in self.carriers.into_iter().zip(styles) {
            let types = self.world().get_mut::<Dispositions>();
            types.set_style(carrier, style);
        }
    }

    fn set_record(&mut self, firm: usize, (loads, faults): (i32, i32)) {
        let carrier = self.carriers[firm] as usize;
        let books = self.world().get_mut::<TradeBooks>();
        let rows = books.loads.len().max(carrier + 1);
        books.loads.resize(rows, 0);
        books.faults.resize(rows, 0);
        (books.loads[carrier], books.faults[carrier]) = (loads, faults);
    }

    fn record(&self, firm: usize) -> (i32, i32) {
        let books = self.sim.world().get::<TradeBooks>();
        let carrier = self.carriers[firm] as usize;
        (books.loads[carrier], books.faults[carrier])
    }

    fn set_purse(&mut self, coins: i64) {
        let Account::Merchant(shipper) = self.load.shipper else {
            panic!("a merchant ships");
        };
        self.world().get_mut::<AgentTable>().cash[shipper as usize] = coins;
    }

    /// The offer of a firm to a customer who knows its record.
    fn offer(&self, firm: usize) -> Option<CarriageQuote> {
        let ctx = self.sim.context();
        let books = ctx.world.get::<TradeBooks>();
        let value = self.load.unit_value * i64::from(self.load.units);
        let fault = fault_forecast(books, self.carriers[firm], value);
        quote_carriage(ctx, self.load, self.rows[firm], fault)
    }

    /// What the offer asks, and the least it would take.
    fn asks(&self, firm: usize) -> (i64, i64) {
        let offer = self.offer(firm).expect("an offer");
        (offer.order().freight, offer.least())
    }

    fn winner(&self) -> i32 {
        let offers = [0, 1].map(|firm| self.offer(firm).expect("an offer"));
        let currency = offers[0].currency();
        match select_carriage(self.load, &offers, currency, None) {
            Some(CarriageChoice::Outside(offer)) => match offer.order().carrier {
                carrier if carrier == self.carriers[0] => 0,
                _ => 1,
            },
            choice => panic!("an outside carrier, not {choice:?}"),
        }
    }

    /// The first firm sets off with the load; `mishap` strikes on the way, and the carriage ends.
    fn carry(&mut self, mishap: impl FnOnce(&mut WorldState, i32, i32)) {
        let offer = self.offer(0).expect("an offer");
        let contract = offer.accept(self.sim.context_mut()).unwrap();
        self.sim.step().unwrap();
        let row = self.rows[0];
        mishap(self.world(), contract, row);
        for _ in 0..12 {
            assert_eq!(self.record(0), (0, 0), "a load on the way is no record");
            self.sim.step().unwrap();
            let table = self.sim.world().get::<ContractTable>();
            if table.intermediation.carriage[&contract].status == SettlementStatus::Closed {
                return;
            }
        }
        panic!("the carriage did not end");
    }
}

/// `units` of the load are gone for a reason of the carrier's or not.
fn lose(cause: LossCause, units: i32) -> impl Fn(&mut WorldState, i32, i32) {
    move |world, contract, row| {
        let table = world.get::<ContractTable>();
        let good = table.detailed_carriage[&contract].good;
        let shipper = table.intermediation.carriage[&contract].shipper;
        let cargo = world.get_mut::<CargoTable>();
        cargo.take_for_owner(merchant_holder(row), good, shipper, units);
        let table = &mut world.get_mut::<ContractTable>().intermediation;
        let terms = table.carriage.get_mut(&contract).unwrap();
        terms.losses.push(Loss { cause, units });
        for shipment in table.shipments.values_mut() {
            shipment.units -= units;
        }
    }
}

fn delay(weeks: i32) -> impl Fn(&mut WorldState, i32, i32) {
    move |world, _, row| {
        world.get_mut::<AgentTable>().arrival_turn[row as usize] += weeks;
        let table = &mut world.get_mut::<ContractTable>().intermediation;
        for shipment in table.shipments.values_mut() {
            shipment.arrival_turn += weeks;
        }
    }
}

const DETAILS: [SimDetail; 2] = [SimDetail::Detailed, SimDetail::Aggregate];

#[test]
fn the_founders_character_sets_the_markup() {
    let mut stand = Stand::new(SimDetail::Detailed);
    let rules = &stand.sim.context().services.database.config.dispositions;
    for (style, least, asked) in [
        (Some(CAUTIOUS), 1_000, 1_100),
        (Some(NORMAL), 1_000, 1_050),
        (Some(BOLD), 1_000, 1_000),
        (None, 1_000, 1_000),
        (Some(NORMAL), 1, 2),
        (Some(CAUTIOUS), 0, 0),
        (Some(CAUTIOUS), i64::MAX, i64::MAX),
    ] {
        assert_eq!(marked_up(least, style, rules), asked, "{style:?} {least}");
    }
    let rules = rules.clone();
    let (least, same) = stand.asks(0);
    assert_eq!(least, same, "a bold firm asks its least");
    for style in [CAUTIOUS, NORMAL] {
        stand.set_styles([style, BOLD]);
        let asked = marked_up(least, Some(style), &rules);
        assert!(asked > least);
        assert_eq!(stand.asks(0), (asked, least));
    }
}

#[test]
fn a_firm_comes_down_before_it_loses_the_load_but_not_under_its_least() {
    let mut stand = Stand::new(SimDetail::Detailed);
    stand.set_styles([CAUTIOUS, BOLD]);
    let (asked, least) = stand.asks(0);
    for (purse, freight) in [
        (asked, Some(asked)),
        (asked - 1, Some(asked - 1)),
        (least, Some(least)),
        (least - 1, None),
    ] {
        stand.set_purse(purse);
        let offer = stand.offer(0).map(|offer| offer.order().freight);
        assert_eq!(offer, freight, "a purse of {purse}");
    }
}

#[test]
fn a_clean_dearer_firm_beats_a_faulty_one() {
    let mut stand = Stand::new(SimDetail::Detailed);
    stand.set_styles([BOLD, CAUTIOUS]);
    assert_eq!(stand.winner(), 0, "the bold firm asks less");
    let clean = stand.asks(0).0;
    stand.set_record(0, (10, 5));
    stand.set_record(1, (10, 0));
    assert_eq!(stand.winner(), 1);
    let books = stand.sim.world().get::<TradeBooks>();
    let expected = fault_forecast(books, stand.carriers[0], 2_000);
    assert_eq!(expected.damages, TaxAmount::from_coins(1_000));
    assert_eq!(expected.weeks_late, 0);
    assert!(stand.asks(0).0 >= clean + 1_000, "the price pays for them");
}

#[test]
fn a_raid_is_no_fault() {
    for detail in DETAILS {
        let mut stand = Stand::new(detail);
        stand.carry(lose(LossCause::Raid, 4));
        assert_eq!(stand.record(0), (1, 0));
        assert_eq!(stand.record(1), (0, 0));
    }
}

#[test]
fn a_late_load_and_a_lost_load_are_faults() {
    for detail in DETAILS {
        let mut stand = Stand::new(detail);
        stand.carry(|_, _, _| ());
        assert_eq!(stand.record(0), (1, 0), "in time and whole");
        let mut stand = Stand::new(detail);
        stand.carry(delay(3));
        assert_eq!(stand.record(0), (1, 1), "late");
        let mut stand = Stand::new(detail);
        stand.carry(lose(LossCause::Spoilage, 4));
        assert_eq!(stand.record(0), (1, 1), "lost");
    }
}

#[test]
fn the_record_halves_each_year() {
    let mut stand = Stand::new(SimDetail::Detailed);
    stand.set_record(0, (5, 3));
    stand.set_record(1, (1, 1));
    set_turn(&mut stand.sim, 50);
    stand.sim.step().unwrap();
    assert_eq!([stand.record(0), stand.record(1)], [(5, 3), (1, 1)]);
    stand.sim.step().unwrap();
    assert_eq!([stand.record(0), stand.record(1)], [(2, 1), (0, 0)]);
}

#[test]
fn an_entrant_starts_clean() {
    let mut stand = Stand::new(SimDetail::Detailed);
    let books = stand.sim.world().get::<TradeBooks>();
    let clean = CarriageFaultForecast::default();
    assert_eq!(fault_forecast(books, stand.carriers[0], 2_000), clean);
    let clean_offer = stand.asks(0);
    stand.set_record(0, (4, 4));
    let entrant = {
        let groups = stand.world().get_mut::<GroupTable>();
        let node = groups.node[0];
        groups.add(KIND_CARRIER, node, -1, 0, false)
    };
    let books = stand.sim.world().get::<TradeBooks>();
    assert_eq!(fault_forecast(books, entrant, 2_000), clean);
    assert_ne!(fault_forecast(books, stand.carriers[0], 2_000), clean);
    assert_eq!(stand.asks(1), clean_offer);
}

#[test]
fn a_save_with_a_record_there_cannot_be_is_refused() {
    let stand = Stand::new(SimDetail::Detailed);
    let load = |record: (i32, i32)| {
        let services = &stand.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let mut copy = Simulation::load(db.clone(), map.clone(), &stand.sim.save())?;
        let books = copy.context_mut().world.get_mut::<TradeBooks>();
        (books.loads[0], books.faults[0]) = record;
        Simulation::load(db, map, &copy.save())
    };
    assert!(load((3, 3)).is_ok());
    for record in [(3, 4), (-1, -1), (0, -1)] {
        assert!(load(record).is_err(), "{record:?}");
    }
}
