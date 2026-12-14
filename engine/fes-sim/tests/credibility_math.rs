//! Pure rules of Plan 4c Task 1: fiscal score, coin base and fiscal credit steps, bond spread.
use fes_sim::economy::credibility_math::{
    bond_spread, fiscal_score, step_base, step_coin_base, weekly_spread,
};

#[test]
fn sound_nation_scores_one() {
    assert_eq!(fiscal_score(0, 0, false), 1000);
}
#[test]
fn worst_nation_scores_zero() {
    assert_eq!(fiscal_score(1000, 4, false), 0);
}
#[test]
fn score_mixes_debt_and_deficits() {
    assert_eq!(fiscal_score(900, 2, false), 300);
    assert_eq!(fiscal_score(901, 0, false), 550);
}
#[test]
fn deficits_beyond_four_count_as_four() {
    assert_eq!(fiscal_score(0, 9, false), 500);
}
#[test]
fn a_nation_behind_scores_zero() {
    assert_eq!(fiscal_score(0, 0, true), 0);
}
#[test]
fn coin_base_follows_the_record() {
    let (r, f) = (20, 200);
    assert_eq!(step_coin_base(1000, true, r, f, 400), 800);
    assert_eq!(step_coin_base(800, false, r, f, 400), 820);
    assert_eq!(step_coin_base(500, true, r, f, 400), 400);
    assert_eq!(step_coin_base(400, true, r, f, 400), 400);
    assert_eq!(step_coin_base(990, false, r, f, 400), 1000);
}
#[test]
fn base_falls_fast() {
    assert_eq!(step_base(1000, 270, 20, 200), 800);
}
#[test]
fn base_rises_slowly() {
    assert_eq!(step_base(500, 1000, 20, 200), 520);
}
#[test]
fn base_stops_at_the_target() {
    assert_eq!(step_base(990, 1000, 20, 200), 1000);
}
#[test]
fn spread_is_five_points_at_half() {
    assert_eq!(bond_spread(500, 100), 50);
}
#[test]
fn full_credit_pays_no_spread() {
    assert_eq!(bond_spread(1000, 100), 0);
}
#[test]
fn weekly_spread_rounds_down_once() {
    assert_eq!(weekly_spread(5200, 50), 5);
    assert_eq!(weekly_spread(1040, 50), 1);
    assert_eq!(weekly_spread(1039, 50), 0);
}

// Edge tests that follow the spec (V2, V2a, V3, V5).
#[test]
fn debt_ratio_above_one_counts_as_one() {
    assert_eq!(fiscal_score(5000, 0, false), 500);
}
#[test]
fn behind_overrides_a_sound_record() {
    assert_eq!(fiscal_score(0, 0, true), 0);
    assert_eq!(fiscal_score(1000, 4, true), 0);
}
#[test]
fn coin_base_floor_is_its_own_number() {
    let (r, f) = (20, 200);
    let mut base = 1000;
    let mut seen = Vec::new();
    for _ in 0..5 {
        base = step_coin_base(base, true, r, f, 300);
        seen.push(base);
    }
    assert_eq!(seen, vec![800, 600, 400, 300, 300]);
}
#[test]
fn coin_base_never_exceeds_one() {
    assert_eq!(step_coin_base(1000, false, 20, 200, 400), 1000);
}
#[test]
fn base_falls_to_a_near_target_without_overshoot() {
    assert_eq!(step_base(500, 400, 20, 200), 400);
}
#[test]
fn base_stays_when_at_target() {
    assert_eq!(step_base(700, 700, 20, 200), 700);
}
#[test]
fn spread_never_negative() {
    assert_eq!(bond_spread(1200, 100), 0);
    assert_eq!(bond_spread(0, 100), 100);
}
#[test]
fn weekly_spread_does_not_overflow() {
    assert_eq!(
        weekly_spread(i64::MAX / 2, 1000),
        (((i64::MAX / 2) as i128) * 1000 / 52_000) as i64
    );
}

#[test]
fn step_coin_base_is_exact_at_the_i64_edge() {
    assert_eq!(step_coin_base(i64::MAX, false, 20, 200, 400), 1000);
    assert_eq!(step_coin_base(i64::MAX, true, 20, i64::MIN, 400), i64::MAX);
    assert_eq!(step_coin_base(i64::MIN, true, 20, 200, 400), i64::MIN);
    assert_eq!(
        step_coin_base(i64::MIN, false, i64::MIN, 200, 400),
        i64::MIN
    );
}
#[test]
fn step_base_is_exact_at_the_i64_edge() {
    assert_eq!(step_base(i64::MAX - 1, i64::MAX, i64::MAX, 5), i64::MAX);
    assert_eq!(step_base(i64::MIN + 1, i64::MIN, 5, i64::MAX), i64::MIN);
    assert_eq!(step_base(i64::MAX, 500, 20, i64::MIN), i64::MAX);
    assert_eq!(step_base(i64::MIN, -500, i64::MIN, 20), i64::MIN);
}
#[test]
fn bond_spread_does_not_overflow() {
    assert_eq!(bond_spread(i64::MIN, i64::MAX), i64::MAX); // (1000 + 2^63) * MAX / 1000 clamps
    assert_eq!(bond_spread(0, i64::MAX), i64::MAX);
    assert_eq!(bond_spread(i64::MAX, i64::MAX), 0);
}
#[test]
fn weekly_spread_clamps_an_out_of_range_result() {
    assert_eq!(weekly_spread(i64::MAX, i64::MAX), i64::MAX);
    assert_eq!(weekly_spread(i64::MIN, i64::MAX), i64::MIN);
}
