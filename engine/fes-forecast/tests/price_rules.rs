use fes_forecast::price_rules::{
    adjustment_rate, aid_effect, floor_ratio, half_life_weeks, mean_gap, remaining_gap,
    resting_price, runaway_pressure, simulate_from, simulate_ratio, PriceRules,
};

const DEFAULT: PriceRules = PriceRules {
    adjust: 0.25,
    max_step: 0.15,
    anchor: 0.02,
    stock_pressure: 0.25,
};

#[test]
fn rate_at_balance_follows_the_closed_form() {
    assert!((adjustment_rate(&DEFAULT, 1.0, 0.6).unwrap() - 0.905).abs() < 1e-9);
    assert!((adjustment_rate(&DEFAULT, 1.0, 1.5).unwrap() - 0.7925).abs() < 1e-9);
}

#[test]
fn rate_matches_the_simulated_step() {
    for (d0, supply) in [(100.0, 100.0), (150.0, 100.0)] {
        let rest = resting_price(&DEFAULT, d0, supply, 0.6, 5.0).ratio;
        let start = rest * 0.99;
        let end = simulate_from(&DEFAULT, start, d0, supply, 0.6, 5.0, 10);
        let measured = ((end - rest) / (start - rest)).powf(0.1);
        let predicted = adjustment_rate(&DEFAULT, rest, 0.6).unwrap();
        assert!(
            (measured - predicted).abs() < 1e-3,
            "{measured} vs {predicted}"
        );
    }
}

#[test]
fn half_life_and_gaps() {
    assert!((half_life_weeks(0.905).unwrap() - 6.9440).abs() < 1e-3);
    assert!((remaining_gap(0.905, 52) - 0.005568).abs() < 1e-6);
    assert!((mean_gap(0.905, 52) - 0.201302).abs() < 1e-5);
    assert!(half_life_weeks(1.0).is_none() && half_life_weeks(0.0).is_none());
}

#[test]
fn no_rate_below_the_anchor_at_the_clamp_or_outside_the_valid_range() {
    assert!(adjustment_rate(&DEFAULT, 0.5, 0.6).is_none());
    let clamped = PriceRules {
        max_step: 0.01,
        ..DEFAULT
    };
    assert!(adjustment_rate(&clamped, 2.0, 0.6).is_none());
    assert!(adjustment_rate(&DEFAULT, 1.0, 10.0).is_none());
    assert!(adjustment_rate(&DEFAULT, 1.0, -1.0).is_none());
}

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

#[test]
fn aid_moves_supply_price_and_sector_revenue() {
    // demand_supply, aided_share, unaided, elasticity, then the three factors.
    for (x, share, unaided, elasticity, supply, price, revenue) in [
        (0.7, 1.0, 0.7, 0.6, 1.428_571, 0.551_861, 0.788_374),
        (1.0, 1.0, 0.7, 0.6, 1.428_571, 0.612_034, 0.874_334),
        (1.0, 0.5, 0.7, 1.5, 1.214_286, 0.889_050, 1.079_560),
        (0.7, 1.0, 0.7, 1.5, 1.428_571, 0.788_374, 1.126_248),
    ] {
        let effect = aid_effect(&DEFAULT, x, share, unaided, elasticity, 5.0).unwrap();
        for (got, want) in [
            (effect.supply_factor, supply),
            (effect.price_factor, price),
            (effect.sector_revenue_factor, revenue),
        ] {
            assert!(
                (got - want).abs() < 1e-5,
                "x {x}, share {share}, elasticity {elasticity}: {got} vs {want}"
            );
        }
    }
}

#[test]
fn no_aid_changes_nothing() {
    let effect = aid_effect(&DEFAULT, 1.2, 0.0, 0.7, 0.6, 5.0).unwrap();
    assert_eq!(
        (
            effect.supply_factor,
            effect.price_factor,
            effect.sector_revenue_factor
        ),
        (1.0, 1.0, 1.0)
    );
}

#[test]
fn aid_outside_its_domain_has_no_effect_figure() {
    assert!(aid_effect(&DEFAULT, 1.0, 1.0, 0.0, 0.6, 5.0).is_none());
    assert!(aid_effect(&DEFAULT, 1.0, 1.0, 1.1, 0.6, 5.0).is_none());
    assert!(aid_effect(&DEFAULT, 1.0, 1.2, 0.7, 0.6, 5.0).is_none());
    assert!(aid_effect(&DEFAULT, 1.0, -0.1, 0.7, 0.6, 5.0).is_none());
    assert!(aid_effect(&DEFAULT, 0.0, 1.0, 0.7, 0.6, 5.0).is_none());
}
