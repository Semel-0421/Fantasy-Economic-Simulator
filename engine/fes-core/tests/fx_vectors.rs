use fes_core::testing::fixture_json;
use fes_core::Fx;
use std::panic::catch_unwind;

fn num(v: &serde_json::Value, k: &str) -> i64 {
    v[k].as_str().unwrap().parse().unwrap()
}

fn apply(op: &str, a: i64, b: i64) -> i64 {
    let (fa, fb) = (Fx::from_raw(a), Fx::from_raw(b));
    match op {
        "FromInt" => Fx::from_int(a).raw(),
        "FromPermille" => Fx::from_permille(a).raw(),
        "RoundShift" => Fx::round_shift(a),
        "FromRatio" => Fx::from_ratio(a, b).raw(),
        "MulInt" => fa.mul_int(b),
        "MulIntRaw" => Fx::mul_int_raw(a, b),
        "+" => (fa + fb).raw(),
        "-" => (fa - fb).raw(),
        "*" => (fa * fb).raw(),
        "/" => (fa / fb).raw(),
        _ => panic!("unknown op {op}"),
    }
}

#[test]
fn all_ops_match_csharp() {
    let data = fixture_json("primitives.json");
    let rows = data["fx"].as_array().unwrap();
    assert!(rows.len() >= 3000, "only {} fx rows", rows.len());
    for row in rows {
        let op = row["op"].as_str().unwrap();
        let (a, b, want) = (num(row, "a"), num(row, "b"), num(row, "result"));
        let got = apply(op, a, b);
        assert_eq!(got, want, "op {op} a={a} b={b}");
    }
}

#[test]
fn skipped_inputs_fail_instead_of_returning() {
    let data = fixture_json("primitives.json");
    let skipped = data["fx_skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 81);
    for row in skipped {
        let op = row["op"].as_str().unwrap();
        let (a, b) = (num(row, "a"), num(row, "b"));
        let r = catch_unwind(|| apply(op, a, b));
        assert!(r.is_err(), "op {op} a={a} b={b} returned {r:?}");
    }
}

/// A margin of 400 gold a unit is past 2^31 raw: the saturating product would call it a fortune.
#[test]
fn the_clamped_product_is_exact_where_the_raw_one_saturates() {
    let margin = Fx::from_int(40_000).raw();
    assert_eq!(Fx::mul_int_raw(3, margin), i64::MAX >> 16);
    assert_eq!(Fx::mul_int_clamped(3, margin), 120_000);
    assert_eq!(Fx::mul_int_clamped(-3, margin + 1), -120_000);
    assert_eq!(Fx::mul_int_clamped(5_000_000_000, 32_768), 2_500_000_000);
    assert_eq!(Fx::mul_int_clamped(i64::MAX, 3 << 16), i64::MAX >> 16);
    assert_eq!(Fx::mul_int_clamped(i64::MIN, 3 << 16), -(i64::MAX >> 16));
    for (a, b) in [(7, 32_768), (-7, 32_768), (0, i64::MAX), (1 << 30, 65_537)] {
        assert_eq!(Fx::mul_int_clamped(a, b), Fx::mul_int_raw(a, b), "{a} {b}");
    }
}

#[test]
fn the_wide_product_is_the_operator_without_its_wrap() {
    for (a, b) in [
        (7, 32_768),
        (-7, 32_768),
        (-1, 1),
        (0, i64::MAX),
        (1 << 40, 65_537),
    ] {
        let (a, b) = (Fx::from_raw(a), Fx::from_raw(b));
        assert_eq!(a.mul_wide(b), a * b, "{a:?} {b:?}");
    }
    let amount = Fx::from_int(5_000_000_000);
    assert_eq!(
        amount.mul_wide(Fx::from_int(10)),
        Fx::from_int(50_000_000_000)
    );
    assert_ne!(amount * Fx::from_int(10), Fx::from_int(50_000_000_000));
}
