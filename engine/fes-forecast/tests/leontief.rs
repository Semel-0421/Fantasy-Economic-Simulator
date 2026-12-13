use fes_forecast::{
    leontief::{break_even, cost_price, gross_output, margins, turnover_multiplier},
    technology::Coefficients,
    ForecastError,
};

fn coeffs() -> Coefficients {
    Coefficients {
        a: vec![vec![0.0, 0.5], vec![0.0, 0.0]],
        upkeep: vec![0.0, 2.0],
        chosen: vec![None, Some(0)],
        left_out: Vec::new(),
    }
}

#[test]
fn bread_costs_its_wheat_plus_upkeep() {
    let p = cost_price(&coeffs(), &[10.0, 12.0]).unwrap();
    assert!((p[0] - 10.0).abs() < 1e-9);
    assert!((p[1] - 7.0).abs() < 1e-9);
}

#[test]
fn bread_breaks_even_at_its_inputs_upkeep_and_wages() {
    let r = break_even(&coeffs(), &[10.0, 12.0], 0.3).unwrap();
    assert!(r[0].is_none());
    assert!((r[1].unwrap() - 0.883_333_333).abs() < 1e-6, "{r:?}");
    let r = break_even(&coeffs(), &[10.0, 12.0], 0.0).unwrap();
    assert!((r[1].unwrap() - 0.583_333_333).abs() < 1e-6, "{r:?}");
    assert!(break_even(&coeffs(), &[10.0, 0.0], 0.0).unwrap()[1].is_none());
}

#[test]
fn break_even_rejects_mismatched_prices() {
    assert!(matches!(
        break_even(&coeffs(), &[10.0], 0.0),
        Err(ForecastError::Domain(_))
    ));
}

#[test]
fn margin_is_measured_against_base_price() {
    let m = margins(&[10.0, 7.0], &[10.0, 12.0]);
    assert!((m[1].margin_pct - 41.666_666_666).abs() < 1e-6);
}

#[test]
fn four_bread_need_two_wheat() {
    let x = gross_output(&coeffs().a, &[0.0, 4.0]).unwrap();
    assert!((x[0] - 2.0).abs() < 1e-9 && (x[1] - 4.0).abs() < 1e-9);
}

#[test]
fn turnover_counts_intermediate_sales() {
    let k = turnover_multiplier(&coeffs().a, &[0.0, 4.0], &[10.0, 12.0]).unwrap();
    assert!((k - 68.0 / 48.0).abs() < 1e-9);
}

#[test]
fn an_unviable_chain_gives_an_error_not_a_negative_price() {
    assert!(matches!(
        gross_output(&[vec![0.0, 2.0], vec![1.0, 0.0]], &[1.0, 1.0]),
        Err(ForecastError::Domain(_))
    ));
}
