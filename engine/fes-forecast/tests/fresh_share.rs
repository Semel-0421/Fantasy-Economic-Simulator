use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::fresh_share::{groups, household_share, FreshDesign, Group, Preserver};

fn group(fresh_weight: f64, spoil: f64, season_weeks: f64) -> Group {
    Group {
        name: "test",
        spoil,
        season_weeks,
        fresh_weight,
        preservers: vec![Preserver {
            recipe: "test".into(),
            weight: 20.0,
            yield_per_fresh: 2.0,
            bid: 1.4,
            kept_value: 2.0,
        }],
    }
}

fn close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-9, "{left} != {right}");
}

#[test]
fn households_leave_fresh_food_in_a_straight_line() {
    let d = FreshDesign::placeholders();
    close(household_share(&d, 0.8), 1.0);
    close(household_share(&d, 1.0), 1.0);
    close(household_share(&d, 1.25), 0.5);
    close(household_share(&d, 1.5), 0.0);
    close(household_share(&d, 2.0), 0.0);
}

#[test]
fn supply_and_yield_follow_todays_weights() {
    // Fresh 10 and preserved 20 at 2 per fresh unit: 10 + 10 fresh a week for a need of 30.
    let g = group(10.0, 0.0, 52.0);
    close(g.need(), 30.0);
    close(g.fresh_supply(), 20.0);
    close(g.mean_yield(), 2.0);
    close(g.mean_bid(1.0), 1.4);
    // Preserved food at 0.75 of its anchor is worth 0.25 × 2.0 less per fresh unit.
    close(g.mean_bid(0.75), 0.9);
}

#[test]
fn without_season_or_spoilage_the_split_is_todays() {
    let s = group(10.0, 0.0, 52.0).split(&FreshDesign::placeholders(), 0);
    close(s.fresh_share, 1.0 / 3.0);
    close(s.supply_needed, 1.0);
    // Households take a third fresh at a gap of 1.5 − 0.5 / 3.
    close(s.preserved_ratio, 1.0 / (1.5 - 0.5 / 3.0));
    close(s.margin, 1.4 + (s.preserved_ratio - 1.0) * 2.0);
}

#[test]
fn spoilage_on_the_way_cuts_the_fresh_share_and_lifts_the_preserved_price() {
    let d = FreshDesign::placeholders();
    let g = group(10.0, 0.25, 52.0);
    let (near, far) = (g.split(&d, 0), g.split(&d, 2));
    // (30 − 40) ÷ (30 × (1 − 2 ÷ 0.5625)) = 0.1304: fresh that spoils on the way feeds fewer.
    close(far.fresh_share, 10.0 / (30.0 * (2.0 / 0.5625 - 1.0)));
    assert!(far.fresh_share < near.fresh_share);
    assert!(far.preserved_ratio > near.preserved_ratio);
    close(far.supply_needed, 1.0);
}

#[test]
fn a_short_season_caps_fresh_food_and_needs_less_fresh_output() {
    let s = group(10.0, 0.0, 13.0).split(&FreshDesign::placeholders(), 0);
    // 13 weeks cannot eat a year's fresh share: all of the need in season, the rest preserved.
    close(s.fresh_share, 1.0);
    close(
        s.supply_needed,
        (13.0 * 30.0 + (52.0 - 13.0) * 30.0 / 2.0) / (52.0 * 20.0),
    );
    close(s.preserved_ratio, 1.0);
    close(s.margin, 1.4);
}

fn names(dir: std::path::PathBuf, era: u8) -> Vec<&'static str> {
    let db = GameDatabase::load_at_era(&FileDataSource::new(dir), era).unwrap();
    groups(&db).iter().map(|g| g.name).collect()
}

#[test]
fn the_data_has_the_three_groups() {
    assert_eq!(names(free_data_dir(), 2), ["greens", "meat", "fish"]);
    assert_eq!(names(fullscale_data_dir(), 4), ["greens", "meat", "fish"]);
}
