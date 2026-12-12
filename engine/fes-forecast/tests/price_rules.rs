use fes_forecast::price_rules::{
    floor_ratio, resting_price, runaway_pressure, simulate_ratio, PriceRules,
};

const DEFAULT: PriceRules = PriceRules {
    adjust: 0.25,
    max_step: 0.15,
    anchor: 0.02,
    stock_pressure: 0.25,
};

#[test]
fn thresholds_at_default_rules() {
    assert!((floor_ratio(&DEFAULT) - 0.117_647).abs() < 1e-6);
    assert!((runaway_pressure(&DEFAULT) - 0.08).abs() < 1e-12);
}

#[test]
fn shortage_rests_above_the_anchor_and_leaves_demand_unmet() {
    for (d0, want) in [
        (100.0, 1.0),
        (110.0, 1.0861),
        (150.0, 1.4296),
        (300.0, 2.7116),
    ] {
        let r = resting_price(&DEFAULT, d0, 100.0, 1.0, 5.0);
        assert!(
            (r.ratio - want).abs() < 1e-4 && !r.runaway,
            "demand {d0}: expected {want}, got {} (runaway: {})",
            r.ratio,
            r.runaway
        );
    }
    let r = resting_price(&DEFAULT, 150.0, 100.0, 1.0, 5.0);
    assert!(
        (r.unmet_share - 0.0469).abs() < 1e-3,
        "unmet share {}",
        r.unmet_share
    );
}

#[test]
fn stiff_demand_runs_away_to_the_choke() {
    let r = resting_price(&DEFAULT, 300.0, 100.0, 0.3, 5.0);
    assert!(
        r.runaway && r.ratio == 5.0,
        "ratio {}, runaway {}",
        r.ratio,
        r.runaway
    );
}

#[test]
fn glut_clears_or_stops_at_the_floor() {
    assert!((resting_price(&DEFAULT, 100.0, 105.0, 1.0, 5.0).ratio - 0.952_381).abs() < 1e-6);
    assert!(
        (resting_price(&DEFAULT, 1.0, 1000.0, 1.0, 5.0).ratio - floor_ratio(&DEFAULT)).abs()
            < 1e-12
    );
}

#[test]
fn the_closed_form_matches_the_price_step() {
    for (d0, s) in [
        (110.0, 100.0),
        (150.0, 100.0),
        (300.0, 100.0),
        (100.0, 105.0),
    ] {
        let want = resting_price(&DEFAULT, d0, s, 1.0, 5.0).ratio;
        let got = simulate_ratio(&DEFAULT, d0, s, 1.0, 5.0, 4000);
        assert!(
            (got - want).abs() < 1e-3,
            "demand {d0}, supply {s}: expected {want}, got {got}"
        );
    }
}
