use fes_forecast::standing::StandingDesign;

#[test]
fn a_steady_gain_rests_at_nine_times_itself() {
    let d = StandingDesign::placeholders();
    assert!((d.resting(50.0) - 450.0).abs() < 1e-9);
    assert!((d.gain_needed(450.0) - 50.0).abs() < 1e-9);
}

#[test]
fn a_gain_too_small_never_reaches_the_threshold() {
    let d = StandingDesign::placeholders();
    assert_eq!(d.years_to(400.0, 40.0), None);
    // 45 a year rests at 405: reached, but slowly.
    assert!(d.years_to(400.0, 45.0).unwrap() > 30);
    assert_eq!(d.years_to(90.0, 100.0), Some(1));
}

#[test]
fn gifts_fill_what_contribution_lacks() {
    let d = StandingDesign::placeholders();
    // 300 needs 33.3 a year; 20 come from contribution, the rest costs 50 coins a point.
    assert!((d.yearly_gift(300.0, 20.0) - (300.0 / 9.0 - 20.0) * 50.0).abs() < 1e-9);
    assert_eq!(d.yearly_gift(300.0, 40.0), 0.0);
}
