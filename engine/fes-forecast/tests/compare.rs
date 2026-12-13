use fes_forecast::{
    actuals::Actuals,
    compare::{compare, pearson, Comparison, Inputs, Row},
    money::MintRules,
    price_rules::{adjustment_rate, remaining_gap, resting_price, PriceRules},
};

const RULES: PriceRules = PriceRules {
    adjust: 0.25,
    max_step: 0.15,
    anchor: 0.02,
    stock_pressure: 0.25,
};
const MINT: MintRules = MintRules {
    baseline_money: 5e6,
    mintable_coins: 2e7,
    rate: 0.03,
};
const FIXTURE: &str = include_str!("fixtures/actuals_small.csv");

fn run() -> Comparison {
    run_with(FIXTURE)
}

fn run_with(text: &str) -> Comparison {
    run_with_break_even(text, &|_| None)
}

fn run_with_break_even(text: &str, break_even: &dyn Fn(&str) -> Option<f64>) -> Comparison {
    let a = Actuals::parse(text).unwrap();
    compare(
        &Inputs {
            price: &RULES,
            mint: &MINT,
            turnover_multiplier: 1.5,
            elasticity: &|g| (g == "bread").then_some(1.0),
            break_even,
            unaided: 0.7,
            choke: 5.0,
        },
        &a,
    )
}

fn row<'a>(c: &'a Comparison, year: u32, metric: &str) -> &'a Row {
    c.rows
        .iter()
        .find(|r| r.slot.year == year && r.metric == metric)
        .unwrap()
}

#[test]
fn the_slowest_adjustment_leaves_the_largest_year_end_gap() {
    let actuals = Actuals::parse(&format!(
        "{FIXTURE}1,1,0,price_ratio,silk,1.30\n1,1,0,demand_supply,silk,1.20\n"
    ))
    .unwrap();
    let c = compare(
        &Inputs {
            price: &RULES,
            mint: &MINT,
            turnover_multiplier: 1.5,
            elasticity: &|good| match good {
                "bread" => Some(0.6),
                "silk" => Some(1.5),
                _ => None,
            },
            break_even: &|_| None,
            unaided: 0.7,
            choke: 5.0,
        },
        &actuals,
    );
    let bread = row(&c, 1, "price_ratio");
    assert_eq!(bread.key, "bread");
    let rate = adjustment_rate(&RULES, bread.predicted, 0.6).unwrap();
    assert_eq!(c.slowest, Some(("bread".into(), remaining_gap(rate, 52))));
}

#[test]
fn measured_prices_group_facilities_by_break_even() {
    let compare =
        |text, ratio| run_with_break_even(text, &|good| (good == "bread").then_some(ratio));
    let below = compare(FIXTURE, 1.5);
    let r = row(&below, 1, "break_even");
    assert_eq!((r.predicted, r.actual), (1.5, 1.3));
    assert!(
        (r.error_pct.unwrap() + 13.333333).abs() < 1e-4,
        "{:?}",
        r.error_pct
    );
    assert_eq!(below.below_break_even, 1);
    assert_eq!(below.bankruptcy_rate_below, Some(0.2));
    assert_eq!(below.bankruptcy_rate_above, None);

    let above = compare(FIXTURE, 1.0);
    assert_eq!(above.below_break_even, 0);
    assert_eq!(above.bankruptcy_rate_below, None);
    assert_eq!(above.bankruptcy_rate_above, Some(0.2));
}

#[test]
fn missing_or_zero_facility_counts_are_excluded_from_both_rates() {
    for replacement in ["", "1,1,0,good_facilities,bread,0"] {
        let text = FIXTURE.replace("1,1,0,good_facilities,bread,50", replacement);
        for ratio in [1.0, 1.5] {
            let c = run_with_break_even(&text, &|good| (good == "bread").then_some(ratio));
            assert_eq!(c.below_break_even, usize::from(ratio > 1.3));
            assert_eq!(c.bankruptcy_rate_below, None);
            assert_eq!(c.bankruptcy_rate_above, None);
        }
    }
}

#[test]
fn price_index_is_set_against_the_mint_path() {
    let c = run();
    let r = row(&c, 1, "price_index");
    assert!(
        (r.predicted - 1.12).abs() < 1e-9 && r.actual == 1.10,
        "predicted {}, actual {}",
        r.predicted,
        r.actual
    );
    assert!(
        (r.error_pct.unwrap() + 1.785_714).abs() < 1e-4,
        "error {:?}",
        r.error_pct
    );
}

#[test]
fn velocity_is_set_against_the_required_velocity() {
    let c = run();
    let r = row(&c, 1, "velocity");
    assert!(
        (r.predicted - 1.2).abs() < 1e-9,
        "predicted {}",
        r.predicted
    );
    assert!((r.actual - 9.0 / 5.6).abs() < 1e-9, "actual {}", r.actual);
    let predicted = row(&c, 2, "velocity").predicted;
    assert!(
        (predicted - 1.5).abs() < 1e-9,
        "year 2 predicted {predicted}"
    );
    assert_eq!(c.v_max, Some(2.0));
}

#[test]
fn price_ratio_uses_demand_recovered_at_the_anchor() {
    let c = run();
    let want = resting_price(&RULES, 1.2 * 1.3, 1.0, 1.0, 5.0);
    assert_eq!(row(&c, 1, "price_ratio").predicted, want.ratio);
    assert_eq!(row(&c, 1, "unmet_share").predicted, want.unmet_share);
    assert_eq!(row(&c, 1, "unmet_share").actual, 0.04);
}

#[test]
fn a_price_under_the_floor_shows_as_a_negative_error() {
    let c = run();
    let r = row(&c, 1, "floor");
    assert!(
        (r.predicted - 0.117_647).abs() < 1e-6 && r.actual == 0.10,
        "predicted {}, actual {}",
        r.predicted,
        r.actual
    );
    assert!(r.error_pct.unwrap() < 0.0);
}

#[test]
fn missing_inputs_skip_the_row_and_are_counted() {
    let c = run();
    assert!(!c
        .rows
        .iter()
        .any(|r| r.slot.year == 2 && r.metric == "price_index"));
    assert!(c.skipped >= 2);
    assert!(c
        .rows
        .iter()
        .all(|r| r.predicted.is_finite() && r.actual.is_finite()));
}

#[test]
fn an_unknown_good_is_named_once() {
    let text = format!(
        "{FIXTURE}1,1,0,price_ratio,unobtainium,1.0\n1,1,0,demand_supply,unobtainium,1.0\n"
    );
    let c = run_with(&text);
    assert_eq!(c.unknown_goods, vec!["unobtainium".to_string()]);
}

#[test]
fn pearson_of_a_straight_line_is_one_and_needs_three_points() {
    let value = pearson(&[1.0, 2.0, 3.0], &[0.1, 0.2, 0.3]).unwrap();
    assert!((value - 1.0).abs() < 1e-12, "correlation {value}");
    assert_eq!(pearson(&[1.0, 2.0], &[1.0, 2.0]), None);
    assert_eq!(run().tightness_bankruptcy_corr, None);
}

#[test]
fn zero_denominators_skip_dependent_rows() {
    let text = FIXTURE
        .replace(
            "1,1,0,demand_supply,bread,1.20",
            "1,1,0,demand_supply,bread,0",
        )
        .replace("1,1,0,money_total,,5600000", "1,1,0,money_total,,0");
    let c = run_with(&text);
    assert!(!c.rows.iter().any(|r| r.slot.year == 1
        && ["velocity", "price_ratio", "unmet_share"].contains(&r.metric.as_str())));
    assert_eq!(row(&c, 1, "floor").actual, 0.10);
    assert!(c.aid.iter().all(|a| a.slot.year != 1));
    assert_eq!(c.skipped, run().skipped + 4);
}

fn run_aid(extra: &str) -> Comparison {
    let text = format!(
        "seed,year,continent,metric,key,value\n\
         1,1,0,demand_supply,bread,0.7\n\
         1,1,0,aided_share,bread,1.0\n\
         1,1,0,profit_aided,bread,40\n{extra}"
    );
    compare(
        &Inputs {
            price: &RULES,
            mint: &MINT,
            turnover_multiplier: 1.5,
            elasticity: &|good| (good == "bread").then_some(0.6),
            break_even: &|_| None,
            unaided: 0.7,
            choke: 5.0,
        },
        &Actuals::parse(&text).unwrap(),
    )
}

#[test]
fn aid_that_pays_each_maker_and_shrinks_the_sector_is_a_dilemma() {
    let c = run_aid("1,1,0,profit_unaided,bread,30\n");
    let [aid] = c.aid.as_slice() else {
        panic!("expected one aid row, got {}", c.aid.len());
    };
    assert_eq!((aid.key.as_str(), aid.aided_share), ("bread", 1.0));
    assert!((aid.effect.sector_revenue_factor - 0.788_374).abs() < 1e-5);
    assert_eq!(
        (aid.profit_aided, aid.profit_unaided),
        (Some(40.0), Some(30.0))
    );
    assert!(aid.dilemma);
    assert!(c.rows.iter().all(|r| r.metric != "aid_sector_revenue"));

    let c = run_aid("");
    assert_eq!(c.aid.len(), 1);
    assert_eq!(c.aid[0].profit_unaided, None);
    assert!(!c.aid[0].dilemma);
}

#[test]
fn an_aided_good_the_data_does_not_know_is_named_once() {
    let c = run_aid("1,1,0,demand_supply,unobtainium,1.0\n1,1,0,aided_share,unobtainium,0.5\n");
    assert_eq!(c.aid.len(), 1);
    assert_eq!(c.unknown_goods, vec!["unobtainium".to_string()]);
}
