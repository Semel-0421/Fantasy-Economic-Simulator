use super::*;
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
        ..Lines::default()
    };
    if with_input {
        lines.start[1] += 1;
        lines.cell.insert(0, -1);
        lines.good.insert(0, 3);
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
    }
    lines
}

fn run_recipe(
    detailed: bool,
    mut store: InputStore,
    second_output_price: Option<i32>,
) -> RunResult {
    let lines = recipe_lines(store.held(0, 3) > 0, second_output_price.is_some());
    let good_count = if second_output_price.is_some() { 3 } else { 2 };
    let p = JobParams {
        seed: 1,
        turn: 0,
        stream: 7,
        grade_stream: 8,
        variance_permille: 100,
        good_count,
        grade_up_chance_raw: Fx::ONE_RAW / 4,
        expansion_bonus_raw: 0,
        unaided_output_raw: Fx::ONE_RAW,
        output_wage_raw: Fx::ONE_RAW / 2,
        store_cap_weeks: 8,
    };
    let (mut produced, mut wage, mut input_cost, mut cash) =
        (vec![0; good_count], vec![0], vec![0], vec![0]);
    let mut left = vec![0];
    let mut markets = MarketStore::new(1, good_count, good_count);
    markets.price = vec![10, 20];
    markets.good_base_price = vec![4, 8];
    if let Some(price) = second_output_price {
        markets.price.push(price);
        markets.good_base_price.push(6);
    }

    let mut observed = Vec::new();
    ProductionJob {
        p,
        lines: &lines,
        cell_plan: &[Fx::ONE_RAW; 3],
        facility_node: &[0],
        facility_owner: &[-1],
        facility_group: &[-1],
        facility_base_wage: &[11],
        facility_level: &[1],
        facility_efficiency: &[Fx::ONE_RAW],
        node_float: &[0],
        household_account_node: &[0],
        subsidy_rate: &[0; 3],
        node_detail: &[u8::from(detailed)],
        modifier_mul: &[Fx::ONE_RAW; 2],
        cell_produced: &mut produced,
        facility_output_wage: &mut wage,
        facility_output_capacity: &mut [0],
        facility_handed: &mut [0],
        facility_input_cost: &mut input_cost,
        facility_cash: &mut cash,
        household_cash: &mut [0],
        bank_reserve: &mut [0],
        markets: &mut markets,
        continent: &[0],
        merchant_home: &[],
        merchant_group: &[],
        merchant_cash: &mut [],
        player_cash: &mut [],
        group_node: &[],
        group_cash: &mut [],
        subsidy_left: &mut left,
        store: &mut store,
        cargo: &mut CargoTable::default(),
        warehouse: CargoCapacity {
            max_weight: 0,
            max_size: 0,
        },
        journal: &mut Journal::default(),
    }
    .execute_observed(|_| true, |_, _| false, |_, event| observed.push(event));
    assert_eq!(markets.supply, vec![0; good_count]);
    let owned = (0..good_count).map(|c| markets.owned_units(c)).collect();
    (
        owned,
        cash,
        wage,
        observed,
        markets.titled_lots().map(|(_, lot)| lot).collect(),
    )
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
        store.set_cap(0, 3, 10);
        assert_eq!(store.add_with_basis(0, 3, 10, basis), 0);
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
