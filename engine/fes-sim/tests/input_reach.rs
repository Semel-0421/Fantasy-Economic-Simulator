//! Economy-flow spec 12.4: a facility's inputs and aids reach up the chain (its store, its own
//! market, then each ancestor market that carries the good, nearest first), all or nothing; aids
//! post requests like inputs; hand tools are a common good the toolsmith makes outside the core.
use crate::common;

use common::build_sample;
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use fes_data::FileDataSource;
use fes_sim::agents::production::job::{JobParams, ProductionJob};
use fes_sim::agents::production::lines::{build_lines, Lines, AID_LINE, AID_QUANTITY, INPUT_LINE};
use fes_sim::agents::production::AidWeek;
use fes_sim::agents::requests::post::{economics, units};
use fes_sim::agents::requests::{Poster, RequestBoard};
use fes_sim::agents::{DevelopmentState, FacilityTable, InputStore};
use fes_sim::economy::markets::InventoryBasis;
use fes_sim::economy::sovereign_sales::SovereignPurses;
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
        start: vec![0, 3, 3],
        cell: vec![0, 1, 3],
        good: vec![0, 1, 4],
        modifier: vec![-1, -1, 0],
        quantity: vec![10, 5, 100],
        is_input: vec![INPUT_LINE, AID_LINE, 0],
        output_mul: vec![one; 3],
        up_good: vec![-1; 3],
        up_cell: vec![-1; 3],
        up_modifier: vec![-1; 3],
        haul: vec![0; 3],
        up_haul: vec![0; 3],
        specialty: vec![0; 3],
        aid_kind: vec![AID_QUANTITY; 3],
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
    owned_output: i32,
    cash: i64,
    haul: i64,
    wholesaler_cash: i64,
    supplier_cash: i64,
    owned_input: i32,
    output_basis: Option<InventoryBasis>,
    journal: Journal,
}

/// One facility, 10 000 coins, the given stock in cells 0, 1, 2, 4, nothing in its store.
fn run(own_a: i32, own_b: i32, city_b: i32, city_a: i32) -> Week {
    run_with_lots(own_a, own_b, city_b, city_a, &[])
}

fn job_params() -> JobParams {
    JobParams {
        seed: 1,
        turn: 0,
        stream: 7,
        grade_stream: 8,
        variance_permille: 0,
        good_count: 5,
        grade_up_chance_raw: 0,
        expansion_bonus_raw: 0,
        unaided_output_raw: Fx::ONE_RAW / 2,
        aided_grade_up_raw: 0,
        output_wage_raw: 0,
        store_cap_weeks: 8,
    }
}

fn stocked_market(
    cell_units: [i32; 5],
    lots: &[(usize, Account, i32, Option<InventoryBasis>)],
) -> MarketStore {
    let mut markets = MarketStore::new(1, 5, 5);
    markets.good_base_price = vec![4, 8, 0, 0, 8];
    markets.price = vec![10, 20, 30, 7, 15];
    for (cell, units) in cell_units.into_iter().enumerate() {
        if units > 0 {
            assert!(markets.consign_owned(cell, Account::Group(0), units));
        }
    }
    for &(cell, owner, units, basis) in lots {
        assert!(match basis {
            Some(basis) => markets.consign_owned_with_basis(cell, owner, units, basis),
            None => markets.consign_owned(cell, owner, units),
        });
    }
    markets
}

fn run_with_lots(
    own_a: i32,
    own_b: i32,
    city_b: i32,
    city_a: i32,
    lots: &[(usize, Account, i32, Option<InventoryBasis>)],
) -> Week {
    let one = Fx::ONE_RAW;
    let (mut produced, mut wage, mut input_cost, mut cash) =
        (vec![0; 5], vec![0; 2], vec![0; 2], vec![10_000, 0]);
    let (mut wholesaler_cash, mut left, mut haul) = (vec![1_000_000], vec![0], vec![0]);
    let mut markets = stocked_market([own_a, own_b, city_b, 0, city_a], lots);
    let (mut journal, mut store) = (Journal::default(), InputStore::default());
    ProductionJob {
        p: job_params(),
        lines: &lines(),
        facility_plan: &[one; 2],
        facility_node: &[0, 0],
        facility_owner: &[-1; 2],
        facility_group: &[1; 2],
        facility_quality: &[0; 2],
        facility_base_wage: &[0; 2],
        facility_level: &[1, 0],
        facility_efficiency: &[one, one],
        aid: &AidWeek {
            habit: vec![0; 2],
            subsidy: vec![0; 2],
            key: vec![-1; 2],
        },
        node_float: &[0],
        household_account_node: &[0],
        subsidy_rate: &[0; 5],
        node_detail: &[0],
        modifier_mul: &[one],
        cell_produced: &mut produced,
        markets: &mut markets,
        continent: &[0],
        merchant_home: &[],
        merchant_group: &[],
        merchant_cash: &mut [],
        player_cash: &mut [],
        facility_output_wage: &mut wage,
        facility_output_worth: &mut [0; 2],
        facility_output_capacity: &mut [0; 2],
        facility_handed: &mut [0; 2],
        idle: &mut fes_sim::stats::series::idle::IdleWeek::new(2),
        facility_input_cost: &mut input_cost,
        facility_lack: &mut Default::default(),
        facility_cash: &mut cash,
        household_cash: &mut haul,
        bank_reserve: &mut [0],
        sovereign: &mut SovereignPurses::default(),
        subsidy_left: &mut left,
        aid_runs: &mut [],
        aid_aided: &mut [],
        aid_lined: &mut [],
        store: &mut store,
        cargo: &mut fes_sim::agents::CargoTable::default(),
        names: &mut Default::default(),
        warehouse: fes_sim::agents::cargo::CargoCapacity::default(),
        harvests: fes_sim::agents::production::job::Harvests::new(&[], &mut Default::default()),
        group_node: &[0],
        group_cash: &mut wholesaler_cash,
        liens: &mut Default::default(),
        journal: &mut journal,
        metal_allowance: &Default::default(),
        metal: &mut Default::default(),
        staged: None,
    }
    .execute();
    let output_basis = markets
        .titled_lots()
        .find_map(|(cell, lot)| (cell == 3).then_some(lot.basis))
        .flatten();
    Week {
        owned_output: markets.owned_units(3),
        output_basis,
        supplier_cash: cash[1],
        owned_input: markets.owned_units(0),
        stock: (0..5)
            .map(|c| markets.owned_by(c, Account::Group(0)))
            .collect(),
        cash: cash[0],
        haul: haul[0],
        wholesaler_cash: wholesaler_cash[0],
        journal,
    }
}

type Payment = (Account, Account, i64, TransferKind);

fn payments(journal: &Journal) -> Vec<Payment> {
    journal
        .records()
        .iter()
        .map(|record| (record.payer, record.payee, record.amount, record.kind))
        .collect()
}

fn goods_moved(journal: &Journal) -> Vec<(Account, Account, i32, i64, i64)> {
    journal
        .goods()
        .iter()
        .map(|record| {
            (
                record.seller,
                record.buyer,
                record.good,
                record.qty,
                record.value,
            )
        })
        .collect()
}

#[test]
fn aid_buys_from_the_city_when_the_village_is_empty() {
    // Input in the village (10 at 10), the aid only in the city: 5 at 30, 4 a unit to haul.
    let w = run(10, 0, 5, 0);
    assert_eq!(vec![0, 0, 0, 0, 0], w.stock, "the city's aid was used");
    assert_eq!(100, w.owned_output, "aided output");
    assert_eq!(20, w.haul, "5 units over a road costing 4");
    assert_eq!(
        w.output_basis,
        Some(InventoryBasis {
            book: 270,
            group: Some((1, 270)),
            tax: None
        })
    );
    assert_eq!(10_000 - 100 - 150 - 20, w.cash);
    assert_eq!(
        1_000_000 + 250,
        w.wholesaler_cash,
        "only the market purchase reaches the wholesaler"
    );
    assert_eq!(
        payments(&w.journal),
        [
            (
                Account::Facility(0),
                Account::Group(0),
                100,
                TransferKind::Purchase
            ),
            (
                Account::Facility(0),
                Account::Group(0),
                150,
                TransferKind::Purchase
            ),
            (
                Account::Facility(0),
                Account::Households(0),
                20,
                TransferKind::Fee
            ),
        ],
    );
    assert_eq!(
        goods_moved(&w.journal),
        [
            (Account::Group(0), Account::Facility(0), 0, 10, 100),
            (Account::Group(0), Account::Facility(0), 1, 5, 150),
        ],
    );
}

#[test]
fn the_own_market_is_used_before_the_city() {
    // Own market first, the city for the rest: 3 at 20, then 2 at 30 plus the haul.
    let w = run(10, 3, 5, 0);
    assert_eq!(vec![0, 0, 3, 0, 0], w.stock);
    assert_eq!(100, w.owned_output);
    assert_eq!(8, w.haul);
    assert_eq!(10_000 - 100 - (3 * 20 + 2 * 30) - 8, w.cash);
}

#[test]
fn an_input_reaches_the_city_too() {
    // An input reaches the city too: 4 at 10 in the village, 6 at 15 plus 2 a unit in the city.
    let w = run(4, 5, 0, 6);
    assert_eq!(vec![0, 0, 0, 0, 0], w.stock);
    assert_eq!(12, w.haul);
    assert_eq!(10_000 - (4 * 10 + 6 * 15) - 5 * 20 - 12, w.cash);
}

#[test]
fn input_buyers_withdraw_their_own_lots_and_pay_actual_sellers() {
    let w = run_with_lots(
        0,
        0,
        0,
        0,
        &[
            (0, Account::Facility(0), 3, None),
            (0, Account::Facility(1), 8, None),
            (0, Account::Households(0), 4, None),
        ],
    );
    assert_eq!(w.owned_input, 5);
    assert_eq!(w.owned_output, 50);
    assert_eq!(w.output_basis, None);
    assert_eq!(
        (w.cash, w.haul, w.supplier_cash, w.wholesaler_cash),
        (9_930, 40, 30, 1_000_000)
    );
    let sales: Vec<_> = w
        .journal
        .goods()
        .iter()
        .map(|r| (r.seller, r.buyer, r.qty, r.value))
        .collect();
    assert_eq!(
        sales,
        [
            (Account::Households(0), Account::Facility(0), 4, 40),
            (Account::Facility(1), Account::Facility(0), 3, 30),
        ]
    );
}

#[test]
fn production_preserves_group_cost_for_owned_and_internal_market_inputs() {
    let w = run_with_lots(
        0,
        0,
        0,
        0,
        &[
            (
                0,
                Account::Facility(0),
                3,
                Some(InventoryBasis {
                    book: 6,
                    group: None,
                    tax: None,
                }),
            ),
            (
                0,
                Account::Facility(1),
                8,
                Some(InventoryBasis {
                    book: 40,
                    group: Some((1, 24)),
                    tax: None,
                }),
            ),
        ],
    );
    assert_eq!(w.owned_output, 50);
    assert_eq!(
        w.output_basis,
        Some(InventoryBasis {
            book: 76,
            group: Some((1, 27)),
            tax: None
        })
    );
}

#[test]
fn full_output_cell_leaves_the_recipe_inputs_and_wallet_untouched() {
    let w = run_with_lots(10, 5, 0, 0, &[(3, Account::Facility(1), i32::MAX, None)]);
    assert_eq!(w.stock, [10, 5, 0, 0, 0]);
    assert_eq!(w.cash, 10_000);
    assert_eq!(w.owned_output, i32::MAX);
    assert!(w.journal.goods().is_empty());
}

#[test]
fn input_reach_keeps_all_or_nothing() {
    // Aid short across the village and the city together (1 + 2 < 5): nothing is bought for it and
    // the facility makes its unaided half.
    let w = run(10, 1, 2, 0);
    assert_eq!(vec![0, 1, 2, 0, 0], w.stock, "no part of the aid is taken");
    assert_eq!(50, w.owned_output, "unaided output");
    assert_eq!(0, w.haul);
    assert_eq!(10_000 - 100, w.cash);

    // Input short across both (4 + 5 < 10): it buys nothing and makes nothing.
    let w = run(4, 5, 0, 5);
    assert_eq!(vec![4, 5, 0, 0, 5], w.stock);
    assert_eq!(0, w.owned_output);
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
        common::clear_market_cell(w.get_mut::<MarketStore>(), cell);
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
