use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::aid_choice::{recipes, AidDesign, AidKind, AidRecipe, GoodLines, Market};
use fes_forecast::price_rules::PriceRules;
use fes_forecast::report::{check, CheckOptions};

const RULES: PriceRules = PriceRules {
    adjust: 0.25,
    max_step: 0.15,
    anchor: 0.02,
    stock_pressure: 0.25,
};

const MARKET: Market<'static> = Market {
    rules: &RULES,
    choke: 5.0,
};

fn design() -> AidDesign {
    AidDesign::placeholders(0.7)
}

fn recipe(kind: AidKind, cost: f64, quantity: [f64; 4], price: [f64; 4]) -> AidRecipe {
    AidRecipe {
        key: "test".into(),
        kind,
        cost,
        aid_lines: 1,
        goods: vec![GoodLines {
            quantity,
            price,
            elasticity: if kind == AidKind::Quality { 0.6 } else { 1.5 },
        }],
    }
}

#[test]
fn quantity_gain_at_base_prices_is_the_lost_output() {
    // 100 units at 4 coins: 30% of 400.
    let r = recipe(
        AidKind::Quantity,
        100.0,
        [0.0, 100.0, 0.0, 0.0],
        [0.0, 4.0, 0.0, 0.0],
    );
    assert!((r.outcome(&design(), None, 0.0).gain - 120.0).abs() < 1e-9);
}

#[test]
fn quality_gain_at_base_prices_is_the_grade_step() {
    // 20% of 100 mid units move to high: 20 x (10 - 4). The best line does not move.
    let r = recipe(
        AidKind::Quality,
        100.0,
        [0.0, 100.0, 0.0, 5.0],
        [0.0, 4.0, 10.0, 24.0],
    );
    assert!((r.outcome(&design(), None, 0.0).gain - 120.0).abs() < 1e-9);
}

#[test]
fn a_grade_that_does_not_exist_takes_no_output() {
    let r = recipe(
        AidKind::Quality,
        100.0,
        [0.0, 100.0, 0.0, 0.0],
        [0.0, 4.0, 0.0, 0.0],
    );
    let out = r.outcome(&design(), Some(&MARKET), 0.8);
    assert_eq!(out.gain, 0.0);
    assert!((out.revenue_factor - 1.0).abs() < 1e-12);
}

#[test]
fn gain_falls_as_more_producers_buy() {
    for kind in [AidKind::Quantity, AidKind::Quality] {
        let r = recipe(kind, 1.0, [50.0, 100.0, 10.0, 0.0], [3.0, 4.0, 10.0, 24.0]);
        let few = r.outcome(&design(), Some(&MARKET), 0.3).gain;
        let many = r.outcome(&design(), Some(&MARKET), 0.8).gain;
        assert!(many < few, "{kind:?}: {many} vs {few}");
    }
}

#[test]
fn resting_share_stays_between_the_habits() {
    let r = recipe(
        AidKind::Quantity,
        0.0,
        [0.0, 100.0, 0.0, 0.0],
        [0.0, 4.0, 0.0, 0.0],
    );
    // A free aid: every calculating owner buys, the frugal fifth never does.
    assert!((r.resting_share(&design(), &MARKET, 0.0) - 0.8).abs() < 1e-12);
    // An aid dearer than the whole output: only the customary owners buy.
    assert!((r.resting_share(&design(), &MARKET, 1e9) - 0.3).abs() < 1e-12);
}

#[test]
fn resting_share_in_between_makes_the_aid_just_pay() {
    let r = recipe(
        AidKind::Quantity,
        0.0,
        [0.0, 100.0, 0.0, 0.0],
        [0.0, 4.0, 0.0, 0.0],
    );
    let d = design();
    let low = r.outcome(&d, Some(&MARKET), 0.8).gain;
    let high = r.outcome(&d, Some(&MARKET), 0.3).gain;
    let cost = low.midpoint(high);
    let share = r.resting_share(&d, &MARKET, cost);
    assert!(share > 0.3 && share < 0.8);
    assert!((r.outcome(&d, Some(&MARKET), share).gain - cost).abs() < 1e-6);
}

#[test]
fn a_subsidy_never_lowers_the_share() {
    let r = recipe(
        AidKind::Quality,
        0.0,
        [40.0, 54.0, 4.0, 2.0],
        [7.0, 10.0, 25.0, 60.0],
    );
    let d = design();
    for cost in [50.0, 150.0, 400.0] {
        assert!(r.resting_share(&d, &MARKET, cost * 0.5) >= r.resting_share(&d, &MARKET, cost));
    }
}

#[test]
fn check_reports_aid_choice_for_both_data_sets() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let out = check(&CheckOptions {
            data: dir,
            era: None,
            csv: None,
        })
        .unwrap();
        assert!(out.text.contains("Aid choice"));
        assert!(out.text.contains("era 2 quality:"));
        assert!(out.text.contains("era 2 quantity:"));
        let rows: Vec<_> = out
            .csv
            .lines()
            .filter(|line| line.starts_with("aid_choice,"))
            .collect();
        assert!(!rows.is_empty());
        for row in rows {
            let share: f64 = row.split(',').nth(5).unwrap().parse().unwrap();
            assert!((0.3..=0.8).contains(&share), "{row}");
        }
    }
}

#[test]
fn kind_follows_the_class_of_the_first_output() {
    let db = GameDatabase::load_at_era(&FileDataSource::new(free_data_dir()), 2).unwrap();
    let all = recipes(&db);
    let kind = |key: &str| all.iter().find(|r| r.key == key).map(|r| r.kind);
    assert_eq!(kind("bakery_e2"), Some(AidKind::Quality)); // bread: necessity
    assert_eq!(kind("goldsmith_e2"), Some(AidKind::Quantity)); // luxury
    assert_eq!(kind("grain_farm_e2"), Some(AidKind::Quantity)); // grain has no class
    assert_eq!(kind("bakery_e1"), None); // no aid, and not a recipe of era 2
}
