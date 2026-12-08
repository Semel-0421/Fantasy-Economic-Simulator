//! Economy-flow spec 12.4: a facility's inputs and aids reach up the chain (its store, its own
//! market, then each ancestor market that carries the good, nearest first), all or nothing; aids
//! post requests like inputs; hand tools are a common good the toolsmith makes outside the core.
mod common;

use common::build_sample;
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use fes_data::FileDataSource;
use fes_sim::agents::production::job::{JobParams, ProductionJob};
use fes_sim::agents::production::lines::{build_lines, Lines, AID_LINE, INPUT_LINE};
use fes_sim::agents::requests::post::{economics, units};
use fes_sim::agents::requests::{Poster, RequestBoard};
use fes_sim::agents::{BillTable, DevelopmentState, FacilityTable, InputStore};
use fes_sim::economy::{MarketFlows, MarketStore};
use fes_sim::stats::{Account, Journal, TransferKind};
use fes_sim::world::{NodeSpecialties, NodeTable, RoadDistances};
use fes_sim::Simulation;

/// Cells: 0 input A (own), 1 aid B (own), 2 aid B (city, haul 4), 3 output C, 4 input A (city,
/// haul 2). Prices 10, 20, 30, 7, 15. The input needs 10 units, the aid 5, the output is 100
/// (50 without the aid).
fn lines() -> Lines {
    let one = Fx::ONE_RAW;
    Lines {
        start: vec![0, 3],
        cell: vec![0, 1, 3],
        good: vec![0, 1, 2],
        modifier: vec![-1, -1, 0],
        quantity: vec![10, 5, 100],
        is_input: vec![INPUT_LINE, AID_LINE, 0],
        output_mul: vec![one; 3],
        up_good: vec![-1; 3],
        up_cell: vec![-1; 3],
        up_modifier: vec![-1; 3],
        haul: vec![0; 3],
        up_haul: vec![0; 3],
        input_cells: vec![
            vec![(0, 0, 0), (0, 4, 2)],
            vec![(1, 1, 0), (1, 2, 4)],
            vec![],
        ],
        ..Lines::default()
    }
}

/// What one week of the job left.
struct Week {
    stock: Vec<i32>,
    supply: Vec<i32>,
    cash: i64,
    haul: i64,
    float: i64,
    journal: Journal,
}

/// One facility, 10 000 coins, the given stock in cells 0, 1, 2, 4, nothing in its store.
fn run(own_a: i32, own_b: i32, city_b: i32, city_a: i32) -> Week {
    let one = Fx::ONE_RAW;
    let lines = lines();
    let p = JobParams {
        seed: 1,
        turn: 0,
        stream: 7,
        grade_stream: 8,
        variance_permille: 0,
        good_count: 3,
        grade_up_chance_raw: 0,
        expansion_bonus_raw: 0,
        unaided_output_raw: one / 2,
        output_wage_raw: 0,
        spread_raw: 0,
        bill_producers: false,
        bill_discount_raw: 0,
        bill_weeks: 0,
        store_cap_weeks: 8,
    };
    let (mut produced, mut wage, mut input_cost, mut cash) =
        (vec![0; 5], vec![0], vec![0], vec![10_000]);
    let mut haul = vec![0];
    let (mut float, mut left) = (vec![1_000_000], vec![0]);
    let mut stock = vec![own_a, own_b, city_b, 0, city_a];
    let (mut supply, mut demand, mut bid) = (vec![0; 5], vec![0; 5], vec![0; 5]);
    let (mut room, mut bank_room) = (vec![0], vec![0]);
    let mut journal = Journal::default();
    let mut bills = BillTable::default();
    let mut player = Vec::new();
    let mut store = InputStore::default();
    ProductionJob {
        p,
        lines: &lines,
        cell_plan: &[one; 5],
        good_base_price: &[4, 8, 8],
        facility_node: &[0],
        facility_owner: &[-1],
        facility_level: &[1],
        facility_efficiency: &[one],
        node_float: &[0],
        household_account_node: &[0],
        float_reserve: &[0],
        subsidy_rate: &[0, 0, 0],
        node_detail: &[0],
        modifier_mul: &[one],
        price: &[10, 20, 30, 7, 15],
        cell_produced: &mut produced,
        facility_output_wage: &mut wage,
        facility_output_capacity: &mut [0],
        facility_handed: &mut [0],
        facility_input_cost: &mut input_cost,
        facility_cash: &mut cash,
        float: &mut float,
        household_cash: &mut haul,
        bank_reserve: &mut [0],
        subsidy_left: &mut left,
        stock: &mut stock,
        supply: &mut supply,
        demand: &mut demand,
        input_bid: &mut bid,
        bill_room: &mut room,
        bill_bank_room: &mut bank_room,
        bills: &mut bills,
        store: &mut store,
        player_output: &mut player,
        journal: &mut journal,
    }
    .execute();
    Week {
        stock,
        supply,
        cash: cash[0],
        haul: haul[0],
        float: float[0],
        journal,
    }
}

#[test]
fn aid_buys_from_the_city_when_the_village_is_empty() {
    // Input in the village (10 at 10), the aid only in the city: 5 at 30, 4 a unit to haul.
    let w = run(10, 0, 5, 0);
    assert_eq!(vec![0, 0, 0, 0, 0], w.stock, "the city's aid was used");
    assert_eq!(100, w.supply[3], "aided output");
    assert_eq!(20, w.haul, "5 units over a road costing 4");
    assert_eq!(10_000 - 100 - 150 - 20 + 700, w.cash);
    assert_eq!(
        1_000_000 + 250 - 700,
        w.float,
        "only the market purchase reaches the float"
    );
    assert_eq!(
        w.journal
            .records()
            .iter()
            .map(|record| (record.payer, record.payee, record.amount, record.kind))
            .collect::<Vec<_>>(),
        [
            (
                Account::Facility(0),
                Account::Float(0),
                100,
                TransferKind::Purchase
            ),
            (
                Account::Facility(0),
                Account::Float(0),
                150,
                TransferKind::Purchase
            ),
            (
                Account::Facility(0),
                Account::Households(0),
                20,
                TransferKind::Fee
            ),
            (
                Account::Float(0),
                Account::Facility(0),
                700,
                TransferKind::Purchase
            ),
        ],
    );
    assert_eq!(
        w.journal
            .goods()
            .iter()
            .map(|record| (
                record.seller,
                record.buyer,
                record.good,
                record.qty,
                record.value
            ))
            .collect::<Vec<_>>(),
        [
            (Account::Float(0), Account::Facility(0), 0, 10, 100),
            (Account::Float(0), Account::Facility(0), 1, 5, 150),
            (Account::Facility(0), Account::Float(0), 2, 100, 700),
        ],
    );

    // Own market first, the city for the rest: 3 at 20, then 2 at 30 plus the haul.
    let w = run(10, 3, 5, 0);
    assert_eq!(vec![0, 0, 3, 0, 0], w.stock);
    assert_eq!(100, w.supply[3]);
    assert_eq!(8, w.haul);
    assert_eq!(10_000 - 100 - (3 * 20 + 2 * 30) - 8 + 700, w.cash);

    // An input reaches the city too: 4 at 10 in the village, 6 at 15 plus 2 a unit in the city.
    let w = run(4, 5, 0, 6);
    assert_eq!(vec![0, 0, 0, 0, 0], w.stock);
    assert_eq!(12, w.haul);
    assert_eq!(10_000 - (4 * 10 + 6 * 15) - 5 * 20 - 12 + 700, w.cash);
}

#[test]
fn input_reach_keeps_all_or_nothing() {
    // Aid short across the village and the city together (1 + 2 < 5): nothing is bought for it and
    // the facility makes its unaided half.
    let w = run(10, 1, 2, 0);
    assert_eq!(vec![0, 1, 2, 0, 0], w.stock, "no part of the aid is taken");
    assert_eq!(50, w.supply[3], "unaided output");
    assert_eq!(0, w.haul);
    assert_eq!(10_000 - 100 + 350, w.cash);

    // Input short across both (4 + 5 < 10): it buys nothing and makes nothing.
    let w = run(4, 5, 0, 5);
    assert_eq!(vec![4, 5, 0, 0, 5], w.stock);
    assert_eq!(0, w.supply[3]);
    assert_eq!(0, w.haul);
    assert_eq!(10_000, w.cash);
}

fn sim_lines(sim: &Simulation) -> Lines {
    let s = &sim.context().services;
    let w = sim.world();
    build_lines(
        &s.database,
        s.get::<NodeTable>(),
        w.get::<MarketStore>(),
        s.get::<MarketFlows>(),
        s.get::<NodeSpecialties>(),
        s.get::<RoadDistances>(),
        w.get::<FacilityTable>(),
        w.get::<DevelopmentState>(),
    )
}

#[test]
fn aid_line_posts_a_request() {
    let mut sim = build_sample(&["facility.dividend_permille,0"]);
    let lines = sim_lines(&sim);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let (f, k) = {
        let t = sim.world().get::<FacilityTable>();
        (0..t.count())
            .filter(|&f| !db.facilities[t.def_index[f] as usize].state_owned && t.level[f] > 0)
            .find_map(|f| {
                (lines.start[f]..lines.start[f + 1])
                    .find(|&k| lines.is_input[k] == AID_LINE && lines.cell[k] >= 0)
                    .map(|k| (f, k))
            })
            .expect("a facility with an aid line")
    };
    let (good, cell) = (lines.good[k], lines.cell[k] as usize);
    {
        let w = &mut sim.context_mut().world;
        let store = w.get_mut::<InputStore>();
        let held: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
        for (g, q) in held {
            store.take(f, g, q);
        }
        w.get_mut::<FacilityTable>().cash[f] = 1_000_000_000;
        w.get_mut::<MarketStore>().stock[cell] = 0;
    }
    let need = {
        let e = economics(
            &db,
            sim.world().get::<FacilityTable>(),
            sim.world().get::<MarketStore>(),
            &lines,
            f,
        );
        units(&lines, k, e.output)
    };
    assert!(need > 0);
    let money: Vec<i64> = (0..common::continent_count(&sim))
        .map(|c| common::continent_money(&sim, c))
        .collect();
    sim.step().expect("step");
    let board = sim.world().get::<RequestBoard>();
    let q = board
        .requests()
        .iter()
        .find(|q| q.poster == Poster::Facility(f as i32) && q.good == good && !q.closed)
        .expect("the aid is requested");
    assert_eq!(
        i64::from(db.config.request_store_weeks) * need,
        q.open,
        "tops the aid store up to the store weeks"
    );
    let after: Vec<i64> = (0..common::continent_count(&sim))
        .map(|c| common::continent_money(&sim, c))
        .collect();
    assert_eq!(
        money, after,
        "escrow and hauls keep the money on its continent"
    );
}

#[test]
fn hand_tools_are_not_licensed() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = GameDatabase::load(&FileDataSource::new(dir)).expect("database");
        let tools: Vec<_> = db
            .goods
            .iter()
            .filter(|g| g.base_key == "hand_tools")
            .collect();
        assert!(!tools.is_empty());
        for g in tools {
            assert!(!g.tags.has(GoodTags::LICENSED), "{} is licensed", g.key());
        }
    }
}

#[test]
fn toolsmiths_spawn_outside_the_core() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = GameDatabase::load(&FileDataSource::new(dir)).expect("database");
        let def = db
            .facilities
            .iter()
            .find(|d| d.key == "toolsmith")
            .expect("toolsmith");
        assert!(!def.core_only, "the toolsmith may stand in any town");
    }
}
