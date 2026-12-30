use super::*;
use crate::agents::credit::Liens;
use crate::agents::groups::{HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL};
use crate::agents::production::AidWeek as AidTerms;
use crate::economy::metal_purchases::{MetalGood, PreemptBudget};
use crate::seasons::crops::SeasonNow;
use fes_core::Fx;

type RunResult = (Vec<i32>, Vec<i64>, Vec<i64>, Vec<Observation>, Vec<LotFill>);

/// One NPC facility with one 100-unit output line whose specialty can come out a grade higher.
fn run(detailed: bool, store: InputStore) -> RunResult {
    run_recipe(detailed, store, None)
}

fn recipe_lines(with_input: bool, with_second_output: bool) -> Lines {
    let mut lines = Lines {
        start: vec![0, 1],
        cell: vec![0],
        good: vec![0],
        modifier: vec![0],
        quantity: vec![100],
        is_input: vec![0],
        output_mul: vec![Fx::ONE_RAW],
        up_good: vec![1],
        up_cell: vec![1],
        up_modifier: vec![1],
        haul: vec![0],
        up_haul: vec![0],
        specialty: vec![1],
        aid_kind: vec![0],
        ..Lines::default()
    };
    if with_input {
        lines.start[1] += 1;
        lines.cell.insert(0, -1);
        lines.good.insert(0, 4);
        lines.quantity.insert(0, 5);
        lines.is_input.insert(0, INPUT_LINE);
        lines.input_cells.push(Vec::new());
        lines.modifier.insert(0, 0);
        lines.output_mul.insert(0, 0);
        lines.up_good.insert(0, -1);
        lines.up_cell.insert(0, -1);
        lines.up_modifier.insert(0, 0);
        lines.haul.insert(0, 0);
        lines.up_haul.insert(0, 0);
        lines.specialty.insert(0, 0);
        lines.aid_kind.insert(0, 0);
    }
    if with_second_output {
        lines.start[1] += 1;
        lines.cell.push(2);
        lines.good.push(2);
        lines.modifier.push(0);
        lines.quantity.push(50);
        lines.is_input.push(0);
        lines.output_mul.push(Fx::ONE_RAW);
        lines.up_good.push(-1);
        lines.up_cell.push(-1);
        lines.up_modifier.push(0);
        lines.haul.push(0);
        lines.up_haul.push(0);
        lines.specialty.push(0);
        lines.aid_kind.push(0);
    }
    lines
}

fn recipe_params(good_count: usize) -> JobParams {
    JobParams {
        seed: 1,
        turn: 0,
        stream: 7,
        grade_stream: 8,
        variance_permille: 100,
        good_count,
        grade_up_chance_raw: Fx::ONE_RAW / 4,
        expansion_bonus_raw: 0,
        unaided_output_raw: Fx::ONE_RAW,
        aided_grade_up_raw: 0,
        output_wage_raw: Fx::ONE_RAW / 2,
        store_cap_weeks: 8,
    }
}

mod crop;

fn run_recipe(
    detailed: bool,
    mut store: InputStore,
    second_output_price: Option<i32>,
) -> RunResult {
    let lines = recipe_lines(store.held(0, 4) > 0, second_output_price.is_some());
    let good_count = if second_output_price.is_some() { 3 } else { 2 };
    let p = recipe_params(good_count);
    let (mut produced, mut wage, mut input_cost, mut cash) =
        (vec![0; good_count], vec![0], vec![0], vec![0]);
    let mut markets = MarketStore::new(1, good_count, good_count);
    markets.price = vec![10, 20];
    markets.good_usual_price = vec![4, 8];
    if let Some(price) = second_output_price {
        markets.price.push(price);
        markets.good_usual_price.push(6);
    }

    let mut observed = Vec::new();
    ProductionJob {
        p,
        lines: &lines,
        facility_plan: &[Fx::ONE_RAW],
        facility_node: &[0],
        facility_owner: &[-1],
        facility_group: &[-1],
        facility_quality: &[0],
        facility_base_wage: &[11],
        facility_level: &[1],
        facility_efficiency: &[Fx::ONE_RAW],
        aid: &AidTerms {
            habit: vec![HABIT_CALCULATING],
            subsidy: vec![0],
            key: vec![-1],
        },
        node_float: &[0],
        household_account_node: &[0],
        subsidy_rate: &[0; 3],
        node_detail: &[u8::from(detailed)],
        modifier_mul: &[Fx::ONE_RAW; 2],
        cell_produced: &mut produced,
        facility_output_wage: &mut wage,
        facility_output_worth: &mut [0],
        facility_output_capacity: &mut [0],
        facility_handed: &mut [0],
        idle: &mut IdleWeek::new(1),
        facility_input_cost: &mut input_cost,
        facility_lack: &mut LackBook::default(),
        facility_cash: &mut cash,
        household_cash: &mut [0],
        bank_reserve: &mut [0],
        sovereign: &mut SovereignPurses::default(),
        markets: &mut markets,
        continent: &[0],
        merchant_home: &[],
        merchant_group: &[],
        merchant_cash: &mut [],
        player_cash: &mut [],
        group_node: &[],
        group_cash: &mut [],
        liens: &mut Liens::default(),
        subsidy_left: &mut [0],
        aid_runs: &mut [],
        aid_aided: &mut [],
        aid_lined: &mut [],
        store: &mut store,
        cargo: &mut CargoTable::default(),
        names: &mut Default::default(),
        warehouse: CargoCapacity::default(),
        harvests: Harvests::new(&[], &mut Default::default()),
        journal: &mut Journal::default(),
        metal_allowance: &BTreeMap::new(),
        metal: &mut Default::default(),
        #[cfg(feature = "testing")]
        staged: None,
    }
    .execute_observed(|_| true, |_, _| false, |_, event| observed.push(event));
    assert_eq!(markets.supply, vec![0; good_count]);
    let owned = (0..good_count).map(|c| markets.owned_units(c)).collect();
    let lots = markets.titled_lots().map(|(_, lot)| lot).collect();
    (owned, cash, wage, observed, lots)
}

#[test]
fn an_aggregate_facility_makes_the_expected_output_and_grade_up_share() {
    // No variance: 100 units; a quarter of them one grade higher.
    let (supply, cash, wage, _, _) = run(false, InputStore::default());
    assert_eq!(supply, vec![75, 25]);
    assert_eq!(cash, vec![0], "depositing output pays no sale proceeds");
    assert_eq!(wage, vec![25 * 8 / 2 + 75 * 4 / 2]);
}

#[test]
fn production_lots_retain_the_full_accrued_payroll_across_grades() {
    let (_, cash, wages, _, lots) = run(false, InputStore::default());
    assert_eq!(cash, vec![0]);
    // The facility owes 250 for production and 11 in fixed wages.
    assert_eq!(wages, vec![250]);
    let costs: Vec<_> = lots
        .into_iter()
        .map(|lot| (lot.units, lot.basis.map(|basis| basis.book)))
        .collect();
    assert_eq!(costs, vec![(75, Some(196)), (25, Some(65))]);
}

#[test]
fn joint_outputs_allocate_the_full_production_cost_by_relative_sales_value() {
    let (_, _, wages, _, lots) = run_recipe(false, InputStore::default(), Some(30));
    assert_eq!(wages, vec![400]);
    let costs: Vec<_> = lots
        .into_iter()
        .map(|lot| (lot.units, lot.basis.map(|basis| basis.book)))
        .collect();
    // Split the 411-coin payroll by observed values of 750, 500 and 1500 coins.
    assert_eq!(
        costs,
        vec![(75, Some(112)), (25, Some(74)), (50, Some(225))]
    );
}

#[test]
fn joint_outputs_remain_unvalued_when_one_product_has_no_positive_price() {
    let (supply, _, _, _, lots) = run_recipe(false, InputStore::default(), Some(0));
    assert_eq!(supply, vec![75, 25, 50]);
    assert!(lots.iter().all(|lot| lot.basis.is_none()));
}

#[test]
fn production_carries_paid_stored_input_cost_and_marks_legacy_input_unknown() {
    for basis in [
        Some(InventoryBasis {
            book: 71,
            group: None,
            tax: None,
        }),
        None,
    ] {
        let mut store = InputStore::default();
        store.set_cap(0, 4, 10);
        assert_eq!(store.add_with_basis(0, 4, 10, basis), 0);
        let (_, _, _, _, outputs) = run(false, store);
        assert_eq!(outputs.len(), 2);
        if basis.is_some() {
            assert_eq!(
                outputs
                    .iter()
                    .map(|lot| lot.basis.unwrap().book)
                    .sum::<i64>(),
                261 + 35
            );
        } else {
            assert!(outputs.iter().all(|lot| lot.basis.is_none()));
        }
    }
}

#[test]
fn producer_values_actual_graded_output_at_the_market_price_on_deposit() {
    let (_, cash, _, observations, _) = run(false, InputStore::default());
    assert_eq!(cash, vec![0]);
    for (good, units, list) in [(0, 75, 750), (1, 25, 500)] {
        assert!(observations.contains(&Observation::goods(
            ProductionClass::FacilityOutput,
            good,
            units,
            Some(list)
        )));
        assert!(observations.contains(&Observation::goods(
            ProductionClass::FacilityListOutput,
            good,
            units,
            Some(list)
        )));
        assert!(observations.contains(&Observation::goods(
            ProductionClass::ConsignedOutput,
            good,
            units,
            Some(list)
        )));
    }
}

#[test]
fn deposit_records_the_offer_without_a_receivable_or_sale_proceeds() {
    let (_, cash, _, rows, _) = run(false, InputStore::default());
    assert_eq!(cash, vec![0]);
    assert!(rows.contains(&Observation::goods(
        ProductionClass::ConsignedOutput,
        1,
        25,
        Some(500)
    )));
    assert!(rows.iter().all(|r| !matches!(
        r.class,
        ProductionClass::DeliveredOffer
            | ProductionClass::DeliveryFloatCoins
            | ProductionClass::DeliveryBillFace
    )));
}

#[test]
fn a_detailed_facility_rolls_variance_and_grades_all_or_nothing() {
    let (supply, _, _, _, _) = run(true, InputStore::default());
    let total = supply[0] + supply[1];
    assert!((90..=110).contains(&total), "{total}");
    assert!(supply[0] == 0 || supply[1] == 0, "{supply:?}");
}

/// A facility with one 100-unit output line (cell 0; its one-grade-higher target cell 1) and,
/// unless `kind` is 0, one aid line (one unit, cell 2) sold by the households.
#[derive(Clone, Copy)]
struct AidCase {
    kind: u8,
    aid_stock: i32,
    aid_quantity: i32,
    /// What a coin-metal mine may dig this week.
    allowance: Option<i64>,
    /// The share of capacity the market's forecast asks for, permille.
    plan: i64,
    /// G5a: what the crown wants of it this week.
    crown_share: i64,
    /// The coins of the nation.
    wallet: i64,
    specialty: bool,
    up: bool,
    best: bool,
    detailed: bool,
    /// The spread of a detailed week.
    variance_permille: i32,
    turn: i32,
    /// Output, higher grade, aid.
    prices: [i32; 3],
    cash: i64,
    owner: i32,
    /// Raw Fx land and specialty multiplier of the output.
    output_mul: i64,
    /// A required input of this good, one week of it in the store.
    input: Option<i32>,
    /// The market cell of that input, or -1.
    input_cell: i32,
    /// The owner's habit; the player's facility is customary whatever this says.
    habit: u8,
    /// Permille of the aid's cost the state pays (a live aid subsidy).
    aid_subsidy: i64,
    /// What this week's subsidies may still pay.
    room: i64,
    /// Facilities of this recipe at the node, run in turn.
    copies: usize,
    /// The last copy's recipe has no aid line.
    aidless_last: bool,
    /// Every facility's float and base good, as `aid_week` keys them.
    key: i32,
    /// Every facility's level; 0 is closed.
    level: i32,
    /// The harvest the facilities are at; `None` for a trade without seasons.
    season: Option<SeasonNow>,
    /// The output's market cell and the haul to it.
    outlet: (i32, i32),
    /// No output of the recipe has a market.
    unsold: bool,
}

const AID_CASE: AidCase = AidCase {
    kind: 2,
    aid_stock: 5,
    aid_quantity: 1,
    allowance: None,
    plan: 1000,
    crown_share: 0,
    wallet: 0,
    specialty: false,
    up: true,
    best: false,
    detailed: false,
    variance_permille: 0,
    turn: 0,
    prices: [10, 20, 1],
    cash: 1_000,
    owner: -1,
    output_mul: Fx::ONE_RAW,
    input: None,
    input_cell: -1,
    habit: HABIT_CALCULATING,
    aid_subsidy: 0,
    room: 0,
    copies: 1,
    aidless_last: false,
    key: 0,
    level: 1,
    season: None,
    outlet: (0, 0),
    unsold: false,
};

/// What one week left: the facility's units in cells 0 and 1, the aid on offer, its bid.
#[derive(Debug, PartialEq, Eq)]
struct AidWeek {
    made: [i32; 2],
    aid_left: i32,
    aid_bid: i32,
}

fn aid_lines(case: AidCase) -> Lines {
    let one = Fx::ONE_RAW;
    let good = if case.best { 3 } else { 1 };
    let mut lines = Lines {
        start: vec![0, 1],
        cell: vec![0],
        good: vec![good],
        modifier: vec![0],
        quantity: vec![100],
        is_input: vec![0],
        output_mul: vec![case.output_mul],
        up_good: vec![if case.up { good + 1 } else { -1 }],
        up_cell: vec![if case.up { 1 } else { -1 }],
        up_modifier: vec![if case.up { 1 } else { -1 }],
        haul: vec![0],
        up_haul: vec![0],
        input_cells: vec![Vec::new()],
        specialty: vec![u8::from(case.specialty)],
        aid_kind: vec![case.kind],
        ..Lines::default()
    };
    if case.kind != 0 {
        lines.start[1] = 2;
        lines.cell.insert(0, 2);
        lines.good.insert(0, 5);
        lines.modifier.insert(0, -1);
        lines.quantity.insert(0, case.aid_quantity);
        lines.is_input.insert(0, AID_LINE);
        lines.output_mul.insert(0, one);
        lines.up_good.insert(0, -1);
        lines.up_cell.insert(0, -1);
        lines.up_modifier.insert(0, -1);
        lines.haul.insert(0, 0);
        lines.up_haul.insert(0, 0);
        lines.input_cells.insert(0, vec![(5, 2, 0)]);
        lines.specialty.insert(0, 0);
        lines.aid_kind.insert(0, case.kind);
    }
    if let Some(input) = case.input {
        lines.start[1] += 1;
        lines.cell.insert(0, case.input_cell);
        lines.good.insert(0, input);
        lines.modifier.insert(0, -1);
        lines.quantity.insert(0, 1);
        lines.is_input.insert(0, INPUT_LINE);
        lines.output_mul.insert(0, one);
        lines.up_good.insert(0, -1);
        lines.up_cell.insert(0, -1);
        lines.up_modifier.insert(0, -1);
        lines.haul.insert(0, 0);
        lines.up_haul.insert(0, 0);
        let sold = (case.input_cell >= 0).then_some((input, case.input_cell as usize, 0));
        lines.input_cells.insert(0, sold.into_iter().collect());
        lines.specialty.insert(0, 0);
        lines.aid_kind.insert(0, case.kind);
    }
    // The output's base by grade: only the output and its higher grade have a market.
    let market = |g: i32| match g - good {
        0 => (g, case.outlet.0, 0, case.outlet.1),
        1 if case.up => (g, 1, 1, 0),
        _ => (g, -1, -1, 0),
    };
    lines.output_grades = vec![[0, 1, 2, 3].map(market); lines.good.len()];
    if case.unsold {
        let output = lines.good.len() - 1;
        lines.cell[output] = -1;
        lines.output_grades[output] = [0, 1, 2, 3].map(|g| (g, -1, -1, 0));
    }
    lines
}

fn run_aid(case: AidCase) -> AidWeek {
    run_aid_full(case).week
}

/// The week, what was observed, the facility's cash and the nation's coins afterwards, and the
/// week's runs and aided runs.
struct AidRun {
    week: AidWeek,
    observed: Vec<Observation>,
    cash: i64,
    wallet: i64,
    runs: [i32; 2],
    lined: i32,
}

fn run_aid_full(case: AidCase) -> AidRun {
    let mut observed = Vec::new();
    let mut run = run_aid_job(case, |job| {
        job.execute_observed(|_| true, |_, _| false, |_, event| observed.push(event))
    });
    run.observed = observed;
    run
}

/// One week of the case's required input in the store.
fn aid_store(case: AidCase) -> InputStore {
    let mut store = InputStore::default();
    if let Some(input) = case.input {
        store.set_cap(0, input, 1);
        store.add(0, input, 1);
    }
    store
}

/// `aid_lines` once for each of the case's facilities.
fn copied_lines(case: AidCase) -> Lines {
    let mut lines = aid_lines(case);
    for copy in 1..case.copies {
        let one = if case.aidless_last && copy + 1 == case.copies {
            aid_lines(AidCase { kind: 0, ..case })
        } else {
            aid_lines(case)
        };
        let end = *lines.start.last().expect("a facility");
        lines.start.push(end + one.start[1]);
        lines.cell.extend_from_slice(&one.cell);
        lines.good.extend_from_slice(&one.good);
        lines.modifier.extend_from_slice(&one.modifier);
        lines.quantity.extend_from_slice(&one.quantity);
        lines.is_input.extend_from_slice(&one.is_input);
        lines.output_mul.extend_from_slice(&one.output_mul);
        lines.up_good.extend_from_slice(&one.up_good);
        lines.up_cell.extend_from_slice(&one.up_cell);
        lines.up_modifier.extend_from_slice(&one.up_modifier);
        lines.haul.extend_from_slice(&one.haul);
        lines.up_haul.extend_from_slice(&one.up_haul);
        lines.input_cells.extend_from_slice(&one.input_cells);
        lines.output_grades.extend_from_slice(&one.output_grades);
        lines.specialty.extend_from_slice(&one.specialty);
        lines.aid_kind.extend_from_slice(&one.aid_kind);
    }
    lines
}

fn aid_params(case: AidCase) -> JobParams {
    JobParams {
        seed: 1,
        turn: case.turn,
        stream: 7,
        grade_stream: 8,
        variance_permille: case.variance_permille,
        good_count: 12,
        grade_up_chance_raw: Fx::from_permille(200).raw(),
        expansion_bonus_raw: 0,
        unaided_output_raw: Fx::from_permille(700).raw(),
        aided_grade_up_raw: Fx::from_permille(200).raw(),
        output_wage_raw: 0,
        store_cap_weeks: 8,
    }
}

/// The case's aid terms for each of its facilities; the player's are customary.
fn aid_terms(case: AidCase) -> AidTerms {
    let habit = if case.owner == OWNER_PLAYER {
        HABIT_CUSTOMARY
    } else {
        case.habit
    };
    AidTerms {
        habit: vec![habit; case.copies],
        subsidy: vec![Fx::from_permille(case.aid_subsidy).raw(); case.copies],
        key: vec![case.key; case.copies],
    }
}

fn run_aid_job(case: AidCase, act: impl FnOnce(&mut ProductionJob)) -> AidRun {
    run_job_on(case, &copied_lines(case), act)
}

fn run_job_on(case: AidCase, lines: &Lines, act: impl FnOnce(&mut ProductionJob)) -> AidRun {
    let n = case.copies;
    let (season, mut crops) = (vec![case.season; n], Default::default());
    let (mut store, mut markets) = (aid_store(case), MarketStore::new(1, 3, 12));
    markets.price = case.prices.to_vec();
    // Weighed goods: the player's empty warehouse holds none of the output.
    markets.good_weight = vec![1; 12];
    if case.aid_stock > 0 {
        assert!(markets.consign_owned(2, Account::Households(0), case.aid_stock));
    }
    let (mut cash, mut wallet) = (vec![case.cash; n], vec![case.wallet]);
    let key = case.key as usize;
    let [mut runs, mut aided, mut lined] = [0; 3].map(|_| vec![0; key + 1]);
    let mut job = ProductionJob {
        harvests: Harvests::new(&season, &mut crops),
        p: aid_params(case),
        lines,
        facility_plan: &vec![Fx::from_permille(case.plan).raw(); n],
        facility_node: &vec![0; n],
        facility_owner: &vec![case.owner; n],
        facility_group: &vec![-1; n],
        facility_quality: &[],
        facility_base_wage: &vec![0; n],
        facility_level: &vec![case.level; n],
        facility_efficiency: &vec![Fx::ONE_RAW; n],
        aid: &aid_terms(case),
        node_float: &[0],
        household_account_node: &[0],
        subsidy_rate: &[0; 12],
        node_detail: &[u8::from(case.detailed)],
        modifier_mul: &[Fx::ONE_RAW; 2],
        cell_produced: &mut [0; 3],
        facility_output_wage: &mut vec![0; n],
        facility_output_worth: &mut vec![0; n],
        facility_output_capacity: &mut vec![0; n],
        facility_handed: &mut vec![0; n],
        idle: &mut IdleWeek::new(n),
        facility_input_cost: &mut vec![0; n],
        facility_lack: &mut LackBook::default(),
        facility_cash: &mut cash,
        household_cash: &mut [0],
        bank_reserve: &mut wallet,
        sovereign: &mut SovereignPurses::default(),
        markets: &mut markets,
        continent: &[0],
        merchant_home: &[],
        merchant_group: &[],
        merchant_cash: &mut [],
        player_cash: &mut [0],
        group_node: &[],
        group_cash: &mut [],
        liens: &mut Liens::default(),
        subsidy_left: &mut [case.room],
        aid_runs: &mut runs,
        aid_aided: &mut aided,
        aid_lined: &mut lined,
        store: &mut store,
        cargo: &mut CargoTable::default(),
        names: &mut Default::default(),
        warehouse: CargoCapacity::default(),
        journal: &mut Journal::default(),
        metal_allowance: &case.allowance.map(|units| (0, units)).into_iter().collect(),
        metal: &mut MetalWeek {
            crown_shares: BTreeMap::from([(0, case.crown_share)]),
            ..MetalWeek::default()
        },
        #[cfg(feature = "testing")]
        staged: None,
    };
    act(&mut job);
    AidRun {
        week: AidWeek {
            made: [0, 1].map(|c| markets.owned_by(c, Account::Facility(0))),
            aid_left: markets.owned_by(2, Account::Households(0)),
            aid_bid: markets.input_bid[2],
        },
        observed: Vec::new(),
        cash: cash[0],
        wallet: wallet[0],
        runs: [runs[key], aided[key]],
        lined: lined[key],
    }
}

fn made(case: AidCase) -> [i32; 2] {
    run_aid(case).made
}

#[test]
fn an_aided_quality_line_moves_a_fifth_up() {
    assert_eq!(made(AID_CASE), [80, 20]);
}

#[test]
fn an_unaided_quality_line_is_made_in_full() {
    let case = AidCase {
        aid_stock: 0,
        ..AID_CASE
    };
    assert_eq!(made(case), [100, 0]);
}

#[test]
fn a_specialty_and_the_aid_both_move_their_share() {
    let case = AidCase {
        specialty: true,
        ..AID_CASE
    };
    assert_eq!(made(case), [60, 40]);
}

#[test]
fn a_best_line_does_not_move() {
    let case = AidCase {
        best: true,
        up: false,
        ..AID_CASE
    };
    assert_eq!(made(case), [100, 0]);
}

#[test]
fn an_unaided_quantity_line_is_seventy_percent() {
    let case = AidCase {
        kind: 1,
        aid_stock: 0,
        ..AID_CASE
    };
    assert_eq!(made(case), [70, 0]);
}

#[test]
fn a_detailed_node_moves_the_share_without_a_draw() {
    for turn in 0..20 {
        let case = AidCase {
            detailed: true,
            turn,
            ..AID_CASE
        };
        assert_eq!(made(case), [80, 20], "week {turn}");
    }
}

/// A quantity recipe whose output is worth 400: the aid adds 120.
const QUANTITY_CASE: AidCase = AidCase {
    kind: 1,
    up: false,
    prices: [4, 0, 168],
    ..AID_CASE
};

/// The week with the aid on offer, and the bid with none on offer.
fn bought_and_bid(case: AidCase) -> (AidWeek, i32) {
    let short = AidCase {
        aid_stock: 0,
        ..case
    };
    (run_aid(case), run_aid(short).aid_bid)
}

#[test]
fn an_aid_that_costs_more_than_it_adds_is_not_bought() {
    let (week, bid) = bought_and_bid(QUANTITY_CASE);
    let unaided = AidWeek {
        made: [70, 0],
        aid_left: 5,
        aid_bid: 0,
    };
    assert_eq!((week, bid), (unaided, 0));
}

#[test]
fn an_aid_that_pays_is_bought() {
    let case = AidCase {
        prices: [4, 0, 100],
        ..QUANTITY_CASE
    };
    let (week, bid) = bought_and_bid(case);
    let aided = AidWeek {
        made: [100, 0],
        aid_left: 4,
        aid_bid: 0,
    };
    assert_eq!((week, bid), (aided, 1));
}

#[test]
fn a_quality_aid_is_judged_by_the_grade_gap() {
    // 100 Mid at 10, High at 18: a fifth moved up adds 160.
    let at = |aid: i32| {
        made(AidCase {
            prices: [10, 18, aid],
            ..AID_CASE
        })
    };
    assert_eq!(at(150), [80, 20]);
    assert_eq!(at(170), [100, 0]);
}

#[test]
fn an_aid_capped_at_the_input_grade_is_not_bought_or_bid_for() {
    // The input is of the output's grade, so the share moved up comes back down: no gain.
    let case = AidCase {
        input: Some(9),
        ..AID_CASE
    };
    let (week, bid) = bought_and_bid(case);
    let unaided = AidWeek {
        made: [100, 0],
        aid_left: 5,
        aid_bid: 0,
    };
    assert_eq!((week, bid), (unaided, 0));
}

#[test]
fn an_aid_under_a_higher_input_grade_is_bought() {
    let case = AidCase {
        input: Some(10),
        ..AID_CASE
    };
    let (week, bid) = bought_and_bid(case);
    let aided = AidWeek {
        made: [80, 20],
        aid_left: 4,
        aid_bid: 0,
    };
    assert_eq!((week, bid), (aided, 1));
}

#[test]
fn no_up_market_means_no_purchase() {
    let case = AidCase {
        up: false,
        ..AID_CASE
    };
    let (week, bid) = bought_and_bid(case);
    let unaided = AidWeek {
        made: [100, 0],
        aid_left: 5,
        aid_bid: 0,
    };
    assert_eq!((week, bid), (unaided, 0));
}

#[test]
fn cash_for_inputs_only_runs_unaided_and_does_not_bid() {
    let case = AidCase {
        prices: [4, 0, 100],
        cash: 50,
        ..QUANTITY_CASE
    };
    let (week, bid) = bought_and_bid(case);
    let unaided = AidWeek {
        made: [70, 0],
        aid_left: 5,
        aid_bid: 0,
    };
    assert_eq!((week, bid), (unaided, 0));
}

#[test]
fn the_player_still_buys_when_it_can() {
    let case = AidCase {
        owner: OWNER_PLAYER,
        ..QUANTITY_CASE
    };
    let week = run_aid(case);
    assert_eq!((week.made, week.aid_left), ([100, 0], 4));
}

#[test]
fn the_gain_counts_the_land_multiplier() {
    // Twice the land: the aid restores 60 units worth 240, more than its 168.
    let case = AidCase {
        output_mul: Fx::from_int(2).raw(),
        ..QUANTITY_CASE
    };
    let week = run_aid(case);
    assert_eq!((week.made, week.aid_left), ([200, 0], 4));
}

#[test]
fn a_gain_past_two_to_the_31_is_not_saturated() {
    // 30 units restored at 30M add 900M, short of the 1G aid.
    let case = AidCase {
        prices: [30_000_000, 0, 1_000_000_000],
        cash: 2_000_000_000,
        ..QUANTITY_CASE
    };
    assert_eq!(run_aid(case).aid_left, 5);
}

#[test]
fn the_players_bid_waits_until_the_aid_is_worth_less_than_the_output() {
    let short = |aid: i32| {
        run_aid(AidCase {
            owner: OWNER_PLAYER,
            aid_stock: 0,
            prices: [4, 0, aid],
            ..QUANTITY_CASE
        })
        .aid_bid
    };
    assert_eq!((short(168), short(400)), (1, 0));
}

#[test]
fn a_capped_mine_uses_the_inputs_of_what_it_digs() {
    for (allowance, dug, aids) in [(None, 100, 4), (Some(100), 100, 4), (Some(25), 25, 1)] {
        let case = AidCase {
            kind: 1,
            aid_quantity: 4,
            aid_stock: 10,
            allowance,
            cash: 1_000,
            ..AID_CASE
        };
        let week = run_aid(case);
        assert_eq!(week.made, [dug, 0], "{allowance:?}");
        assert_eq!(week.aid_left, 10 - aids, "{allowance:?}");
    }
}

#[test]
fn metal_the_crown_cannot_pay_for_stays_with_the_mine() {
    for (wallet, taken) in [(160, 2), (159, 0)] {
        let case = AidCase { wallet, ..AID_CASE };
        run_aid_job(case, |job| {
            let good = MetalGood {
                metal: 0,
                grade: 1000,
                par: 100,
                preempt: 80,
            };
            job.metal.goods.insert(0, good);
            job.metal.budget = PreemptBudget {
                gap_value: vec![200],
                floor: vec![0],
            };
            let cash = job.facility_cash[0];
            let mut outputs = vec![output::Output {
                good: 0,
                cell: 0,
                haul: 0,
                units: 5,
                stored: 0,
                kept: 0,
                seed_line: -1,
                taken: 2,
            }];
            job.sell_to_crown(0, &mut outputs, &mut |_| {});
            assert_eq!((outputs[0].taken, outputs[0].sent()), (taken, 5 - taken));
            assert_eq!(job.facility_cash[0], cash + i64::from(taken) * 80);
            assert_eq!(job.metal.taken.len(), usize::from(taken > 0));
        });
    }
}

#[test]
fn a_mine_digs_the_crowns_share_over_the_market_plan() {
    // (market plan, crown's share, allowance) of a capacity of 100 units, what it digs, its tools
    for (plan, crown_share, allowance, dug, aids) in [
        (100, 0, 100, 10, 1),
        (100, 30, 100, 40, 4),
        (100, 30, 20, 20, 2),
        (100, 60, 60, 60, 6),
        (500, 500, 1000, 100, 10),
    ] {
        let week = run_aid(AidCase {
            kind: 1,
            aid_quantity: 10,
            aid_stock: 10,
            allowance: Some(allowance),
            plan,
            crown_share,
            cash: 10_000,
            ..AID_CASE
        });
        let case = (plan, crown_share, allowance);
        assert_eq!(week.made, [dug, 0], "{case:?}");
        assert_eq!(week.aid_left, 10 - aids, "{case:?}");
    }
}

/// A quantity recipe whose aid at 100 pays and at 168 does not.
fn quantity_week(aid: i32, habit: u8) -> (AidWeek, i32) {
    bought_and_bid(AidCase {
        habit,
        prices: [4, 0, aid],
        ..QUANTITY_CASE
    })
}

const UNAIDED: AidWeek = AidWeek {
    made: [70, 0],
    aid_left: 5,
    aid_bid: 0,
};

const AIDED: AidWeek = AidWeek {
    made: [100, 0],
    aid_left: 4,
    aid_bid: 0,
};

#[test]
fn a_frugal_owner_never_buys_or_bids_even_when_the_aid_pays() {
    assert_eq!(quantity_week(100, HABIT_FRUGAL), (UNAIDED, 0));
}

#[test]
fn a_customary_owner_buys_a_losing_aid() {
    assert_eq!(quantity_week(168, HABIT_CUSTOMARY), (AIDED, 1));
}

#[test]
fn a_calculating_owner_follows_the_profit_test() {
    assert_eq!(quantity_week(100, HABIT_CALCULATING), (AIDED, 1));
    assert_eq!(quantity_week(168, HABIT_CALCULATING), (UNAIDED, 0));
}

#[test]
fn a_mandate_on_a_recipe_without_an_aid_does_nothing() {
    // A mandate reads as a customary habit; with no aid line there is nothing to buy.
    let run = run_aid_full(AidCase {
        kind: 0,
        habit: HABIT_CUSTOMARY,
        ..AID_CASE
    });
    assert_eq!(run.week.made, [100, 0]);
    assert_eq!((run.week.aid_left, run.week.aid_bid), (5, 0));
    assert_eq!(run.runs, [1, 0], "a run without an aid counts, unaided");
}

/// The close call: gain 120, aid 168, the state pays half while the room lasts.
const SUBSIDISED: AidCase = AidCase {
    aid_subsidy: 500,
    room: 1_000,
    wallet: 1_000,
    ..QUANTITY_CASE
};

#[test]
fn a_subsidy_tips_a_close_call() {
    let run = run_aid_full(SUBSIDISED);
    assert_eq!(run.week, AIDED);
    assert_eq!((run.cash, run.wallet), (1_000 - 84, 1_000 - 84));
    let grants: Vec<_> = run
        .observed
        .iter()
        .filter(|o| o.class == ProductionClass::AidSubsidy)
        .collect();
    assert_eq!(
        grants,
        [&Observation::coins(ProductionClass::AidSubsidy, 84)]
    );
    assert!(run
        .observed
        .iter()
        .all(|o| o.class != ProductionClass::ProductSubsidy));
}

#[test]
fn an_empty_subsidy_room_means_full_price() {
    let run = run_aid_full(AidCase {
        room: 0,
        ..SUBSIDISED
    });
    assert_eq!(run.week, UNAIDED);
    assert_eq!((run.cash, run.wallet), (1_000, 1_000));
}

#[test]
fn a_subsidy_room_that_runs_short_leaves_the_rest_at_full_price() {
    // Room for one grant of 84: the second facility sees the full 168 and runs unaided.
    let run = run_aid_full(AidCase {
        room: 84,
        copies: 2,
        ..SUBSIDISED
    });
    assert_eq!(run.wallet, 1_000 - 84);
    assert_eq!(run.runs, [2, 1]);
}

#[test]
fn a_run_without_an_aid_line_counts_under_its_float_and_base_good() {
    // A real facility whose first output has no aid line, keyed by `aid_week` itself.
    let (db, map) = crate::survey_definitions();
    let sim = crate::SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (w, db) = (sim.world(), &sim.context().services.database);
    let facilities = w.get::<crate::agents::FacilityTable>();
    let float = &w.get::<crate::agents::PurseState>().node_float;
    let recipe = |f: usize| {
        &db.recipes[db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe]
    };
    let f = (0..facilities.count())
        .find(|&f| recipe(f).aids.is_empty() && float[facilities.node[f] as usize] >= 0)
        .expect("a facility without an aid line");
    let nation = float[facilities.node[f] as usize];
    let base = recipe(f).outputs[0].good.base_index();
    let key = nation * db.base_good_count() as i32 + base;
    assert_eq!(crate::agents::production::aid_week(w, db).key[f], key);
    // One aided run and one without an aid line under that key: two runs, one aided.
    let run = run_aid_full(AidCase {
        copies: 2,
        aidless_last: true,
        key,
        ..AID_CASE
    });
    assert_eq!(run.runs, [2, 1]);
}

#[test]
fn aided_share_counts_last_week() {
    // Two aids in stock for three facilities: two run aided, the third unaided.
    let run = run_aid_full(AidCase {
        aid_stock: 2,
        copies: 3,
        ..AID_CASE
    });
    assert_eq!(run.runs, [3, 2]);
}

#[test]
fn a_subsidy_above_two_to_the_31_pays_exactly_its_share() {
    let full = 1_i64 << 40;
    let mut cost = (0, 0);
    let case = AidCase {
        room: i64::MAX / 2,
        wallet: i64::MAX / 2,
        ..SUBSIDISED
    };
    run_aid_job(case, |job| cost = job.aid_cost(0, full));
    let (own, grant) = cost;
    assert_eq!(grant, full / 2);
    assert!(own >= 0);
    assert_eq!(own + grant, full);
}

#[test]
fn a_closed_facility_is_no_run() {
    let run = run_aid_full(AidCase {
        level: 0,
        habit: HABIT_CUSTOMARY,
        ..AID_CASE
    });
    assert_eq!((run.runs, run.lined), ([0, 0], 0));
}

mod unsold;

mod idle_log {
    use super::*;
    use crate::agents::production::job::survey::Batching;
    use crate::parallel::ForkJoin;
    use crate::stats::series::idle::{IdleTotals, Outcome};

    /// One output line, all multipliers 1, no variance, no aid, cash and room in plenty.
    const PLAIN: AidCase = AidCase {
        kind: 0,
        up: false,
        copies: 3,
        ..AID_CASE
    };

    /// The week's log and the capacity column the wages are computed from.
    #[derive(Debug, PartialEq, Eq)]
    struct Logged {
        outcome: Vec<u8>,
        capacity: Vec<i64>,
        made: Vec<i64>,
        wage_capacity: Vec<i64>,
    }

    const SMALL: Batching = Batching {
        batch: 2,
        chunk: 1,
        min_forked: 0,
    };

    /// One job of the case, surveyed with more than one worker; facility 0 is `allowed` or blocked, the others run.
    fn logged(case: AidCase, allowed: bool, workers: usize) -> Logged {
        let mut log = None;
        let may = |f: usize| allowed || f > 0;
        run_aid_job(case, |job| {
            let (fork, probe) = (ForkJoin::new(workers), Probe::default());
            job.execute_forked(fork, SMALL, &probe, may, |_, _| false, |_, _| {});
            log = Some(Logged {
                outcome: job.idle.outcome.clone(),
                capacity: job.idle.capacity.clone(),
                made: job.idle.made.clone(),
                wage_capacity: job.facility_output_capacity.to_vec(),
            });
        });
        log.unwrap()
    }

    /// The log of both paths, which must agree.
    fn on_both_paths(case: AidCase, allowed: bool) -> Logged {
        let single = logged(case, allowed, 1);
        assert_eq!(logged(case, allowed, 4), single);
        single
    }

    #[test]
    fn a_plain_run_makes_its_capacity() {
        let log = on_both_paths(PLAIN, true);
        assert_eq!(log.outcome, [Outcome::Ran as u8; 3]);
        assert_eq!(log.capacity, [100; 3]);
        assert_eq!(log.made, log.capacity);
    }

    #[test]
    fn a_blocked_facility_has_its_capacity_and_the_same_wages() {
        let (ran, blocked) = (on_both_paths(PLAIN, true), on_both_paths(PLAIN, false));
        assert_eq!(blocked.capacity, ran.capacity);
        assert_eq!(blocked.wage_capacity, [0, 100, 100]);
        assert_eq!(blocked.made, [0, 100, 100]);
    }

    #[test]
    fn a_blocked_facility_is_logged_blocked_on_both_paths() {
        let log = on_both_paths(PLAIN, false);
        let ran = Outcome::Ran as u8;
        assert_eq!(log.outcome, [Outcome::Blocked as u8, ran, ran]);
    }

    #[test]
    fn a_blocked_facility_at_level_zero_has_no_capacity_week() {
        let closed = AidCase { level: 0, ..PLAIN };
        for allowed in [false, true] {
            let log = on_both_paths(closed, allowed);
            assert_eq!(log.outcome, [Outcome::NoCapacity as u8; 3]);
            let mut row = IdleTotals::default();
            row.record(log.outcome[0], log.capacity[0], log.made[0]);
            assert_eq!(row, IdleTotals::default());
        }
    }

    #[test]
    fn a_facility_that_lacks_an_input_without_a_market_is_missing_input() {
        // Level 2 needs two of the input and the store holds one; the input has no market.
        let short = AidCase {
            input: Some(7),
            level: 2,
            ..PLAIN
        };
        let log = on_both_paths(short, true);
        assert_eq!(log.outcome, [Outcome::MissingInput as u8; 3]);
        assert_eq!(log.made, [0; 3]);
        assert_eq!(log.capacity, [200; 3]);
    }

    /// What a facility whose output has no market did with its one week of input: the outcome, the
    /// input left, the units it put into a warehouse of that weight, and the coins it spent.
    fn unsold_week(owner: i32, warehouse: i64) -> (u8, i64, i32, i64) {
        let case = AidCase {
            input: Some(7),
            unsold: true,
            owner,
            copies: 1,
            ..PLAIN
        };
        let mut left = None;
        run_aid_job(case, |job| {
            job.facility_base_wage = &[11];
            job.warehouse = CargoCapacity {
                max_weight: warehouse,
                max_size: warehouse,
            };
            job.execute_observed(|_| true, |_, _| false, |_, _| {});
            left = Some((
                job.idle.outcome[0],
                job.store.held(0, 7),
                job.cargo.quantity_of(warehouse_holder(0), 1),
                case.cash - job.facility_cash[0],
            ));
        });
        left.unwrap()
    }

    #[test]
    fn without_a_market_for_its_output_a_facility_waits_and_spends_nothing() {
        let waits = (Outcome::NoDemand as u8, 1, 0, 0);
        assert_eq!(unsold_week(AID_CASE.owner, 1000), waits);
        assert_eq!(unsold_week(OWNER_PLAYER, 0), waits, "nowhere to put it");
        let (outcome, input, stored, _) = unsold_week(OWNER_PLAYER, 100);
        assert_eq!((outcome, input, stored), (Outcome::Ran as u8, 0, 100));
    }

    /// Level 4 makes 4000 coins of output from four units of an input with a market; the store
    /// holds one of them.
    const BOUGHT_INPUT: AidCase = AidCase {
        input: Some(5),
        input_cell: 2,
        level: 4,
        cash: 1_000_000,
        ..PLAIN
    };

    #[test]
    fn why_a_facility_stood_idle() {
        let cases = [
            (Outcome::Ran, 100, 900, 1_000_000, 1000),
            (Outcome::MissingInput, 0, 900, 1_000_000, 1000),
            (Outcome::Unprofitable, 0, 1_001, 1_000_000, 1000),
            // The input is short and too dear, or on offer and too dear.
            (Outcome::NoCash, 0, 900, 1_000, 1000),
            (Outcome::NoCash, 100, 900, 1_000, 1000),
            (Outcome::NoDemand, 100, 900, 1_000_000, 0),
        ];
        for (outcome, aid_stock, price, cash, plan) in cases {
            let case = AidCase {
                aid_stock,
                prices: [10, 20, price],
                cash,
                plan,
                ..BOUGHT_INPUT
            };
            let log = on_both_paths(case, true);
            let case = (aid_stock, price, cash, plan);
            assert_eq!(log.outcome, [outcome as u8; 3], "{case:?}");
            assert_eq!(log.capacity, [400; 3]);
            assert_eq!(log.made[0] > 0, outcome == Outcome::Ran);
        }
    }

    /// A field at a multiplier that rounds its capacity to none; the week's spread may still make
    /// a unit.
    #[test]
    fn a_facility_without_capacity_reads_no_utilisation() {
        let mut totals = IdleTotals::default();
        for turn in 0..60 {
            let poor = AidCase {
                output_mul: 314,
                detailed: true,
                variance_permille: 100,
                turn,
                ..PLAIN
            };
            let log = on_both_paths(poor, true);
            assert_eq!(log.capacity, [0; 3]);
            for f in 0..3 {
                totals.record(log.outcome[f], log.capacity[f], log.made[f]);
            }
        }
        assert!(totals.made_units > 0, "a unit was made");
        assert!(totals.valid(), "{totals:?}");
        assert_eq!(totals.utilisation_permille(), 0);
        // It lifts no row that it shares with others.
        for outcome in [Outcome::Ran, Outcome::MissingInput] {
            totals.record(outcome as u8, 100, 0);
        }
        assert_eq!(totals.utilisation_permille(), 500);
    }
}
