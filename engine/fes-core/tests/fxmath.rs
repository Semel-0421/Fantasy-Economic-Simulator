//! `fxmath` against `f64` references on seeded inputs. Floats appear only here, as the reference.
use fes_core::fxmath::{ew_update, isqrt, normal_cdf};
use fes_core::{DetRandom, Fx};

const ONE: f64 = 65536.0;
/// 2^47, the first value past the range of `Fx`.
const LIMIT: f64 = 140_737_488_355_328.0;
/// The spec's bound for ln, log2, exp and pow.
const BOUND: f64 = 1.0 / 4096.0;
const STEP: f64 = 1.0 / ONE;
/// The largest raw whose exponential fits: `ln(2^47)` is 2_135_026.4 raw steps.
const EXP_LAST_RAW: i64 = 2_135_026;
const SAMPLES: usize = 200_000;
const EDGES: [i64; 9] = [
    i64::MIN,
    i64::MIN + 1,
    -Fx::ONE_RAW,
    -1,
    0,
    1,
    Fx::ONE_RAW,
    i64::MAX - 1,
    i64::MAX,
];

fn f(x: Fx) -> f64 {
    x.raw() as f64 / ONE
}

/// A positive raw with a random bit length up to `max_bits`, so every magnitude is sampled.
fn positive_raw(rng: &mut DetRandom, max_bits: u32) -> i64 {
    let bits = 1 + (rng.next_u64() % u64::from(max_bits)) as u32;
    ((rng.next_u64() >> (64 - bits)) | (1 << (bits - 1))) as i64
}

/// A raw uniformly in `[lo, hi)`, both in whole units.
fn raw_between(rng: &mut DetRandom, lo: i64, hi: i64) -> i64 {
    let span = ((hi - lo) * Fx::ONE_RAW) as u64;
    lo * Fx::ONE_RAW + (rng.next_u64() % span) as i64
}

fn any_raw(rng: &mut DetRandom) -> i64 {
    let v = positive_raw(rng, 63);
    match rng.next_u64() % 3 {
        0 => v,
        1 => -v,
        _ => rng.next_u64() as i64,
    }
}

fn report(name: &str, worst: f64) {
    eprintln!("fxmath max error: {name} = {worst:.3e}");
}

#[test]
fn isqrt_is_the_exact_floor() {
    let check = |n: u128| {
        let r = u128::from(isqrt(n));
        assert!(r * r <= n, "isqrt({n}) too large");
        assert!(
            (r + 1).checked_mul(r + 1).is_none_or(|next| next > n),
            "isqrt({n}) too small"
        );
    };
    for n in [
        0,
        1,
        2,
        3,
        4,
        u128::from(u64::MAX),
        u128::MAX - 1,
        u128::MAX,
    ] {
        check(n);
    }
    let mut rng = DetRandom::new(1);
    for _ in 0..SAMPLES {
        let wide = (u128::from(rng.next_u64()) << 64) | u128::from(rng.next_u64());
        let n = wide >> (rng.next_u64() % 128);
        check(n);
        let root = u128::from(rng.next_u64() >> (rng.next_u64() % 64));
        check(root * root);
        check((root * root).saturating_sub(1));
        check(root * root + 1);
    }
}

#[test]
fn sqrt_is_the_exact_floor_in_fx() {
    let mut rng = DetRandom::new(2);
    let mut worst = 0f64;
    let mut inputs: Vec<i64> = (0..SAMPLES).map(|_| positive_raw(&mut rng, 63)).collect();
    inputs.extend([0, 1, Fx::ONE_RAW, i64::MAX]);
    for &raw in &inputs {
        let r = Fx::from_raw(raw).sqrt().raw() as u128;
        let target = (raw as u128) << 16;
        assert!(
            r * r <= target && (r + 1) * (r + 1) > target,
            "sqrt raw {raw}"
        );
        worst = worst.max((r as f64 / ONE - (raw as f64 / ONE).sqrt()).abs());
    }
    assert!(worst <= STEP, "{worst}");
    for raw in [i64::MIN, -Fx::ONE_RAW, -1] {
        assert_eq!(Fx::from_raw(raw).sqrt(), Fx::ZERO);
    }
    inputs.sort_unstable();
    assert!(inputs
        .windows(2)
        .all(|w| Fx::from_raw(w[0]).sqrt() <= Fx::from_raw(w[1]).sqrt()));
    report("sqrt abs (floor)", worst);
}

#[test]
fn ln_and_log2_stay_within_the_bound() {
    let mut rng = DetRandom::new(3);
    let (mut worst_ln, mut worst_log2) = (0f64, 0f64);
    for i in 0..SAMPLES {
        // Half of the samples near 1, where a price ratio lives.
        let raw = if i % 2 == 0 {
            positive_raw(&mut rng, 63)
        } else {
            1 + (rng.next_u64() % (8 * Fx::ONE_RAW as u64)) as i64
        };
        let x = Fx::from_raw(raw);
        worst_ln = worst_ln.max((f(x.ln()) - f(x).ln()).abs());
        worst_log2 = worst_log2.max((f(x.log2()) - f(x).log2()).abs());
    }
    assert!(worst_ln <= BOUND, "ln {worst_ln}");
    assert!(worst_log2 <= BOUND, "log2 {worst_log2}");
    report("ln abs", worst_ln);
    report("log2 abs", worst_log2);
}

#[test]
fn log2_is_exact_on_powers_of_two_and_ln_of_one_is_zero() {
    for bit in 0..63 {
        let x = Fx::from_raw(1 << bit);
        assert_eq!(x.log2(), Fx::from_int(bit - 16));
    }
    assert_eq!(Fx::ONE.ln(), Fx::ZERO);
}

#[test]
fn ln_and_log2_are_monotone() {
    let mut last = (Fx::from_raw(1).ln(), Fx::from_raw(1).log2());
    for raw in 2..=(1i64 << 19) {
        let now = (Fx::from_raw(raw).ln(), Fx::from_raw(raw).log2());
        assert!(now.0 >= last.0 && now.1 >= last.1, "raw {raw}");
        last = now;
    }
    let mut rng = DetRandom::new(4);
    let mut inputs: Vec<i64> = (0..SAMPLES).map(|_| positive_raw(&mut rng, 63)).collect();
    inputs.extend(inputs.clone().iter().map(|&v| v.saturating_add(1)));
    inputs.sort_unstable();
    for w in inputs.windows(2) {
        let (a, b) = (Fx::from_raw(w[0]), Fx::from_raw(w[1]));
        assert!(a.ln() <= b.ln() && a.log2() <= b.log2(), "{w:?}");
    }
}

#[test]
fn ln_and_log2_of_a_non_positive_value_do_not_panic() {
    let lowest = Fx::from_raw(1);
    for raw in [i64::MIN, -Fx::ONE_RAW, -1, 0] {
        let x = Fx::from_raw(raw);
        assert_eq!(x.checked_ln(), None);
        assert_eq!(x.checked_log2(), None);
        assert_eq!(x.ln(), lowest.ln());
        assert_eq!(x.log2(), lowest.log2());
    }
    assert_eq!(lowest.log2(), Fx::from_int(-16));
    assert_eq!(
        Fx::from_raw(i64::MAX).checked_ln(),
        Some(Fx::from_raw(i64::MAX).ln())
    );
}

/// The relative error left after the half raw step that rounding to nearest may cost.
fn relative_excess(got: Fx, want: f64) -> f64 {
    ((f(got) - want).abs() - 0.5 * STEP).max(0.0) / want.abs()
}

#[test]
fn exp_stays_within_the_relative_bound() {
    let mut rng = DetRandom::new(5);
    let (mut worst, mut worst_large) = (0f64, 0f64);
    for _ in 0..SAMPLES {
        let x = Fx::from_raw(raw_between(&mut rng, -12, 33).min(EXP_LAST_RAW));
        let got = x.exp();
        worst = worst.max(relative_excess(got, f(x).exp()));
        if got.raw() >= 1 << 20 {
            worst_large = worst_large.max((f(got) - f(x).exp()).abs() / f(x).exp());
        }
        assert_eq!(x.checked_exp(), Some(got));
    }
    assert!(worst <= BOUND, "{worst}");
    assert!(worst_large <= BOUND, "{worst_large}");
    assert_eq!(Fx::ZERO.exp(), Fx::ONE);
    report("exp relative beyond half a raw step", worst);
    report("exp relative, results >= 16", worst_large);
}

#[test]
fn exp_saturates_and_never_panics() {
    let mut rng = DetRandom::new(6);
    let inputs = EDGES
        .into_iter()
        .chain((0..SAMPLES).map(|_| any_raw(&mut rng)));
    for raw in inputs {
        let x = Fx::from_raw(raw);
        let got = x.exp();
        assert!(got >= Fx::ZERO, "exp raw {raw}");
        if raw > EXP_LAST_RAW {
            assert_eq!((x.checked_exp(), got.raw()), (None, i64::MAX));
        } else {
            assert_eq!(x.checked_exp(), Some(got));
        }
        if raw <= -12 * Fx::ONE_RAW {
            assert_eq!(got, Fx::ZERO);
        }
    }
}

#[test]
fn exp_overflows_exactly_past_the_last_representable_result() {
    let last = Fx::from_raw(EXP_LAST_RAW);
    let past = Fx::from_raw(EXP_LAST_RAW + 1);
    assert!(f(last).exp() < LIMIT && f(past).exp() > LIMIT);
    assert_eq!(last.checked_exp(), Some(last.exp()));
    assert!(relative_excess(last.exp(), f(last).exp()) <= BOUND);
    assert_eq!(past.checked_exp(), None);
    assert_eq!(past.exp().raw(), i64::MAX);
}

#[test]
fn exp_is_monotone() {
    let mut last = Fx::from_int(-13).exp();
    for raw in (-13 * Fx::ONE_RAW + 1)..=(4 * Fx::ONE_RAW) {
        let now = Fx::from_raw(raw).exp();
        assert!(now >= last, "raw {raw}");
        last = now;
    }
    let mut rng = DetRandom::new(7);
    let mut inputs: Vec<i64> = (0..SAMPLES)
        .map(|_| raw_between(&mut rng, -13, 34))
        .collect();
    inputs.extend(inputs.clone().iter().map(|&v| v + 1));
    inputs.sort_unstable();
    for w in inputs.windows(2) {
        assert!(
            Fx::from_raw(w[0]).exp() <= Fx::from_raw(w[1]).exp(),
            "{w:?}"
        );
    }
}

#[test]
fn exp_of_ln_returns_the_value() {
    let mut rng = DetRandom::new(8);
    let mut worst = 0f64;
    for _ in 0..SAMPLES {
        let x = Fx::from_raw(positive_raw(&mut rng, 63));
        let back = x.ln().exp();
        // ln is rounded to one raw step, which alone moves exp by 2^-17 of the value.
        let excess = ((f(back) - f(x)).abs() - 2.0 * STEP).max(0.0) / f(x);
        worst = worst.max(excess);
    }
    assert!(worst <= BOUND, "{worst}");
    report("exp(ln x) relative beyond two raw steps", worst);
}

#[test]
fn pow_stays_within_the_relative_bound() {
    let mut rng = DetRandom::new(9);
    let mut worst = 0f64;
    for i in 0..SAMPLES {
        // Any base with an ordinary exponent, then a base near one with a long exponent.
        let (x, y) = if i % 2 == 0 {
            let x = raw_between(&mut rng, 0, 16).max(Fx::ONE_RAW / 16);
            (x, raw_between(&mut rng, -8, 8))
        } else {
            let x = Fx::ONE_RAW * 9 / 10 + (rng.next_u64() % (Fx::ONE_RAW as u64 / 5)) as i64;
            (x, raw_between(&mut rng, -256, 256))
        };
        let (x, y) = (Fx::from_raw(x), Fx::from_raw(y));
        let got = x.pow(y);
        worst = worst.max(relative_excess(got, f(x).powf(f(y))));
        assert_eq!(x.checked_pow(y), Some(got));
    }
    assert!(worst <= BOUND, "{worst}");
    report("pow relative beyond half a raw step", worst);
}

/// Any base of the whole range with the exponent that brings the result to a chosen power of two,
/// from below the raw step to past the overflow; every second base lies next to one.
#[test]
fn pow_meets_the_bound_for_every_representable_result() {
    let mut rng = DetRandom::new(15);
    let (mut worst, mut worst_small, mut longest) = (0f64, 0f64, 0f64);
    for i in 0..SAMPLES {
        let x = Fx::from_raw(if i % 2 == 0 {
            positive_raw(&mut rng, 63)
        } else {
            let away = positive_raw(&mut rng, 13);
            Fx::ONE_RAW + if i % 4 == 1 { away } else { -away }
        });
        if x == Fx::ONE {
            continue;
        }
        let target = f(Fx::from_raw(raw_between(&mut rng, -19, 48)));
        let y = Fx::from_raw((target / f(x).log2() * ONE) as i64);
        let want = f(x).powf(f(y));
        if want > LIMIT * (1.0 + BOUND) {
            assert_eq!(x.checked_pow(y), None, "{x:?}^{y:?}");
        } else if want < LIMIT * (1.0 - BOUND) {
            let got = x.checked_pow(y).expect("representable");
            let error = relative_excess(got, want);
            assert!(error <= BOUND, "{x:?}^{y:?}: {error}");
            longest = longest.max(f(y).abs());
            if want >= 1.0 {
                worst = worst.max(error);
            } else {
                worst_small = worst_small.max(error);
            }
        }
    }
    assert!(longest > 1e6, "{longest}");
    report("pow relative beyond half a raw step, results >= 1", worst);
    report(
        "pow relative beyond half a raw step, results < 1",
        worst_small,
    );
}

#[test]
fn pow_meets_the_bound_next_to_one() {
    for (raw, y) in [
        (65_969, 600),
        (65_537, 2_000_000),
        (65_537, 2_135_000),
        (65_535, -2_135_000),
        (65_535, 700_000),
    ] {
        let x = Fx::from_raw(raw);
        let error = relative_excess(x.pow(Fx::from_int(y)), f(x).powf(y as f64));
        assert!(error <= BOUND, "{raw}^{y}: {error}");
    }
}

#[test]
fn pow_of_a_base_below_one_reaches_the_overflow_boundary() {
    let half = Fx::from_raw(Fx::ONE_RAW / 2);
    let last = Fx::from_raw(-47 * Fx::ONE_RAW + 1);
    assert_eq!(
        half.checked_pow(Fx::from_int(-46)),
        Some(Fx::from_int(1 << 46))
    );
    assert_eq!(half.checked_pow(Fx::from_int(-47)), None);
    assert!(relative_excess(half.checked_pow(last).unwrap(), 0.5f64.powf(f(last))) <= BOUND);
    assert_eq!(
        Fx::from_raw(1).checked_pow(Fx::from_int(-2)),
        Some(Fx::from_int(1 << 32))
    );
    assert_eq!(Fx::from_raw(1).checked_pow(Fx::from_int(-3)), None);
}

fn assert_pow_follows_the_base(low: i64, high: i64, y: Fx) {
    let (a, b) = (Fx::from_raw(low).pow(y), Fx::from_raw(high).pow(y));
    let ordered = if y >= Fx::ZERO { a <= b } else { a >= b };
    assert!(ordered, "raw {low}..{high} to the {y:?}: {a:?} {b:?}");
}

#[test]
fn pow_is_monotone_in_the_base() {
    let exponents = [12_345, Fx::ONE_RAW, 12 * Fx::ONE_RAW, 2_000_000 << 16];
    for y in exponents.into_iter().flat_map(|y| [y, -y]) {
        for raw in 1..(3 * Fx::ONE_RAW) {
            assert_pow_follows_the_base(raw, raw + 1, Fx::from_raw(y));
        }
    }
    // Large bases, whose result crosses from one slot of the exponential's table to the next.
    let two = Fx::from_int(2);
    for slot in 0..(6 * 64) {
        let base = two.pow(Fx::from_raw((40 << 16) + slot * 1024)).raw();
        for away in (0..=34).map(|bit| 1i64 << bit) {
            for y in [Fx::ONE, -Fx::from_permille(100)] {
                assert_pow_follows_the_base(base - away, base + away, y);
            }
        }
    }
}

#[test]
fn pow_handles_the_edges_without_panic() {
    let (zero, one, two) = (Fx::ZERO, Fx::ONE, Fx::from_int(2));
    assert_eq!(zero.checked_pow(two), Some(zero));
    assert_eq!(zero.checked_pow(zero), Some(one));
    assert_eq!(zero.checked_pow(-one), None);
    assert_eq!(zero.pow(-one).raw(), i64::MAX);
    assert_eq!((-one).checked_pow(two), None);
    assert_eq!((-one).pow(two), zero);
    assert_eq!(two.pow(Fx::from_int(10)), Fx::from_int(1024));
    assert_eq!(two.pow(Fx::from_int(-3)), Fx::from_raw(Fx::ONE_RAW / 8));
    assert_eq!(two.checked_pow(Fx::from_int(47)), None);
    assert_eq!(two.pow(Fx::from_int(47)).raw(), i64::MAX);
}

#[test]
fn pow_is_total_on_the_whole_range() {
    let (zero, one) = (Fx::ZERO, Fx::ONE);
    let mut rng = DetRandom::new(10);
    for i in 0..SAMPLES {
        let x = Fx::from_raw(any_raw(&mut rng));
        let y = Fx::from_raw(any_raw(&mut rng));
        assert!(x.pow(y) >= zero);
        assert_eq!(x.pow(zero), if x < zero { zero } else { one });
        let (a, b) = (EDGES[i % 9], EDGES[(i / 9) % 9]);
        assert!(Fx::from_raw(a).pow(Fx::from_raw(b)) >= zero);
    }
}

#[test]
fn powi_matches_the_reference() {
    let mut rng = DetRandom::new(11);
    let mut worst = 0f64;
    for _ in 0..SAMPLES {
        let magnitude = raw_between(&mut rng, 0, 2).max(Fx::ONE_RAW / 2);
        let x = Fx::from_raw(if rng.next_u64().is_multiple_of(4) {
            -magnitude
        } else {
            magnitude
        });
        let n = (rng.next_u64() % 91) as i32 - 45;
        let want = f(x).powi(n);
        let got = x.powi(n);
        worst = worst.max(relative_excess(got, want));
        assert_eq!(x.checked_powi(n), Some(got));
    }
    assert!(worst <= BOUND, "{worst}");
    report("powi relative beyond half a raw step", worst);
}

#[test]
fn powi_handles_the_edges_without_panic() {
    let (zero, one, two) = (Fx::ZERO, Fx::ONE, Fx::from_int(2));
    assert_eq!(two.powi(10), Fx::from_int(1024));
    assert_eq!(two.powi(-4), Fx::from_raw(Fx::ONE_RAW / 16));
    assert_eq!((-two).powi(3), Fx::from_int(-8));
    assert_eq!((-two).powi(46), Fx::from_int(1 << 46));
    assert_eq!(two.checked_powi(47), None);
    assert_eq!(two.powi(47).raw(), i64::MAX);
    assert_eq!((-two).powi(49).raw(), i64::MIN);
    assert_eq!(zero.powi(0), one);
    assert_eq!(zero.powi(5), zero);
    assert_eq!(zero.checked_powi(-1), None);
    assert_eq!(zero.powi(-1).raw(), i64::MAX);
}

#[test]
fn powi_is_exactly_some_or_none_at_the_edges_of_the_range() {
    let (min, max) = (i64::MIN, i64::MAX);
    let half = Fx::ONE_RAW / 2;
    let two = 2 * Fx::ONE_RAW;
    for (raw, n, want) in [
        // The lowest value is representable, its positive twin is not.
        (min, 1, Some(min)),
        (-two, 47, Some(min)),
        (-half, -47, Some(min)),
        (two, 47, None),
        (half, -47, None),
        (-two - 1, 47, None),
        (-two, 48, None),
        (-two, 49, None),
        (max, 1, Some(max)),
        (max, 2, None),
        (min, 2, None),
        (min, 3, None),
        (min, -1, Some(0)),
        (max, -1, Some(0)),
        (min, 0, Some(Fx::ONE_RAW)),
        (1, -2, Some(1 << 48)),
        (1, -3, None),
        (-1, -1, Some(-(1 << 32))),
        (-1, -3, None),
        (1, 2, Some(0)),
        (0, i32::MIN, None),
        (0, i32::MAX, Some(0)),
        (two, i32::MAX, None),
        (two, i32::MIN, Some(0)),
    ] {
        let got = Fx::from_raw(raw).checked_powi(n).map(Fx::raw);
        assert_eq!(got, want, "raw {raw} to the {n}");
    }
    let mut rng = DetRandom::new(16);
    for raw in EDGES
        .into_iter()
        .chain((0..SAMPLES).map(|_| any_raw(&mut rng)))
    {
        let x = Fx::from_raw(raw);
        assert_eq!(x.checked_powi(1), Some(x));
    }
}

#[test]
fn powi_is_total_on_the_whole_range() {
    let one = Fx::ONE;
    for n in [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX] {
        assert_eq!(one.powi(n), one);
        assert_eq!((-one).powi(n), if n % 2 == 0 { one } else { -one });
        for raw in EDGES {
            let x = Fx::from_raw(raw);
            let limit = if raw < 0 && n % 2 != 0 {
                i64::MIN
            } else {
                i64::MAX
            };
            assert_eq!(x.powi(n), x.checked_powi(n).unwrap_or(Fx::from_raw(limit)));
        }
    }
    assert_eq!(Fx::from_raw(Fx::ONE_RAW + 1).powi(i32::MIN), Fx::ZERO);
}

/// The normal distribution by its power series, which has only positive terms for `z >= 0`.
fn cdf_reference(z: f64) -> f64 {
    let a = z.abs();
    let (mut term, mut sum, mut n) = (a, a, 0.0);
    while term > 1e-18 * sum {
        n += 1.0;
        term *= a * a / (2.0 * n + 1.0);
        sum += term;
    }
    let upper = 0.5 + sum * (-a * a / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt();
    if z >= 0.0 {
        upper.min(1.0)
    } else {
        1.0 - upper.min(1.0)
    }
}

#[test]
fn normal_cdf_stays_within_the_bound() {
    assert!((cdf_reference(1.96) - 0.975_002_104_851_78).abs() < 1e-12);
    let mut rng = DetRandom::new(12);
    let mut worst = 0f64;
    let seeded = (0..SAMPLES).map(|_| raw_between(&mut rng, -9, 9));
    for raw in seeded.chain(-(5 * Fx::ONE_RAW)..=(5 * Fx::ONE_RAW)) {
        let z = Fx::from_raw(raw);
        worst = worst.max((f(normal_cdf(z)) - cdf_reference(f(z))).abs());
    }
    assert!(worst <= 1e-4, "{worst}");
    report("normal_cdf abs", worst);
}

#[test]
fn normal_cdf_is_symmetric_monotone_and_total() {
    assert_eq!(normal_cdf(Fx::ZERO).raw(), Fx::ONE_RAW / 2);
    let mut last = normal_cdf(Fx::from_int(-5));
    for raw in (-5 * Fx::ONE_RAW + 1)..=(5 * Fx::ONE_RAW) {
        let z = Fx::from_raw(raw);
        let now = normal_cdf(z);
        assert!(now >= last, "raw {raw}");
        assert_eq!(now + normal_cdf(-z), Fx::ONE, "raw {raw}");
        last = now;
    }
    for raw in EDGES {
        let p = normal_cdf(Fx::from_raw(raw));
        assert!(p >= Fx::ZERO && p <= Fx::ONE);
    }
    let end = normal_cdf(Fx::from_int(4));
    assert!(end < Fx::ONE && end > Fx::from_permille(999));
    for far in [5 * Fx::ONE_RAW, i64::MAX] {
        assert_eq!(normal_cdf(Fx::from_raw(far)), end);
        assert_eq!(normal_cdf(Fx::from_raw(-far)), Fx::ONE - end);
    }
}

fn ew_reference(mean: f64, var: f64, x: f64, lambda: f64) -> (f64, f64) {
    let m = lambda * mean + (1.0 - lambda) * x;
    (m, lambda * var + (1.0 - lambda) * (x - m) * (x - m))
}

#[test]
fn ew_update_matches_the_reference_within_a_raw_step() {
    let mut rng = DetRandom::new(13);
    let (mut worst_mean, mut worst_var) = (0f64, 0f64);
    for _ in 0..SAMPLES {
        let mean = Fx::from_raw(raw_between(&mut rng, -100, 100));
        let var = Fx::from_raw(raw_between(&mut rng, 0, 1000));
        let x = Fx::from_raw(raw_between(&mut rng, -100, 100));
        let lambda = Fx::from_raw((rng.next_u64() % (Fx::ONE_RAW as u64 + 1)) as i64);
        let (m, v) = ew_update(mean, var, x, lambda);
        let (want_m, _) = ew_reference(f(mean), f(var), f(x), f(lambda));
        // The variance is taken around the rounded mean, as the next step will see it.
        let want_v = f(lambda) * f(var) + (1.0 - f(lambda)) * (f(x) - f(m)) * (f(x) - f(m));
        worst_mean = worst_mean.max((f(m) - want_m).abs());
        worst_var = worst_var.max((f(v) - want_v).abs());
    }
    assert!(worst_mean <= 0.5 * STEP + 1e-12, "{worst_mean}");
    assert!(worst_var <= 0.5 * STEP + 1e-9, "{worst_var}");
    report("ew_update mean abs", worst_mean);
    report("ew_update variance abs", worst_var);
}

#[test]
fn ew_update_tracks_a_series() {
    let mut rng = DetRandom::new(14);
    let lambda = Fx::from_permille(940);
    let (mut m, mut v) = (Fx::ZERO, Fx::ZERO);
    let (mut rm, mut rv) = (0f64, 0f64);
    for _ in 0..2_000 {
        // A weekly log price change of a few percent.
        let x = Fx::from_raw(rng.next_u64() as i64 % 4_000);
        (m, v) = ew_update(m, v, x, lambda);
        (rm, rv) = ew_reference(rm, rv, f(x), f(lambda));
    }
    assert!((f(m) - rm).abs() <= 16.0 * STEP, "{} {rm}", f(m));
    assert!((f(v) - rv).abs() <= 16.0 * STEP, "{} {rv}", f(v));
    assert!(v > Fx::ZERO);
}

#[test]
fn ew_update_keeps_its_limits_on_the_whole_range() {
    let (m, v, x) = (Fx::from_int(3), Fx::from_int(7), Fx::from_int(-11));
    assert_eq!(ew_update(m, v, x, Fx::ONE), (m, v));
    assert_eq!(ew_update(m, v, x, Fx::from_int(5)), (m, v));
    assert_eq!(ew_update(m, v, x, Fx::ZERO), (x, Fx::ZERO));
    assert_eq!(ew_update(m, v, x, -Fx::ONE), (x, Fx::ZERO));
    let half = Fx::from_permille(500);
    let (up, var_up) = ew_update(m, v, x, half);
    let (down, var_down) = ew_update(-m, v, -x, half);
    assert_eq!((up, var_up), (-down, var_down));
    for i in 0..9usize.pow(4) {
        let pick = |k: u32| Fx::from_raw(EDGES[(i / 9usize.pow(k)) % 9]);
        let (mean, var, x, lambda) = (pick(0), pick(1), pick(2), pick(3));
        let (m, v) = ew_update(mean, var, x, lambda);
        assert!(m >= Fx::min(mean, x) && m <= Fx::max(mean, x), "case {i}");
        assert!(v >= Fx::ZERO, "case {i}");
    }
    assert_eq!(
        ew_update(
            Fx::from_raw(i64::MIN),
            Fx::ZERO,
            Fx::from_raw(i64::MAX),
            half
        )
        .1
        .raw(),
        i64::MAX
    );
}
