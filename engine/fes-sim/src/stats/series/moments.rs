//! Exponential moments of logarithms in Q32: a raw `Fx` step would swallow the variance of a
//! weekly move under a third of a percent.
use fes_core::Fx;

const Q32: u32 = 32;
const FB: u32 = Fx::ONE_RAW.trailing_zeros();

/// Q32: no logarithm of an `Fx` reaches 64, so no mean of them or of their changes does.
const MAX_LN: i64 = 64 << Q32;
/// Q32: the square of twice that.
const MAX_SQUARE: i64 = (128 * 128) << Q32;

/// Means, covariances and variances the steps below can have written, so that they never overflow.
pub(crate) fn valid_moments(means: &[i64], covariances: &[i64], variances: &[i64]) -> bool {
    means.iter().all(|m| (-MAX_LN..=MAX_LN).contains(m))
        && covariances
            .iter()
            .all(|c| (-MAX_SQUARE..=MAX_SQUARE).contains(c))
        && variances.iter().all(|v| (0..=MAX_SQUARE).contains(v))
}

fn round_shift(value: i128, bits: u32) -> i64 {
    let rounded = (value + (1 << (bits - 1))) >> bits;
    rounded.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

/// `lambda * old + (1 - lambda) * new`, rounded once and saturated.
pub(crate) fn step(old: i64, new: i64, lambda: Fx) -> i64 {
    let keep = i128::from(lambda.raw().clamp(0, Fx::ONE_RAW));
    let take = i128::from(Fx::ONE_RAW) - keep;
    round_shift(keep * i128::from(old) + take * i128::from(new), FB)
}

/// The product of two Q32 values, rounded and saturated.
pub(crate) fn product(a: i64, b: i64) -> i64 {
    round_shift(i128::from(a) * i128::from(b), Q32)
}

/// One step of two means and, from the new means as `ew_update` has them, of the covariance and
/// the variance of the second.
pub(crate) fn pair_step(
    means: (i64, i64),
    (cov, var): (i64, i64),
    new: (i64, i64),
    lambda: Fx,
) -> ((i64, i64), (i64, i64)) {
    let means = (step(means.0, new.0, lambda), step(means.1, new.1, lambda));
    let (a, b) = (new.0 - means.0, new.1 - means.1);
    let cov = step(cov, product(a, b), lambda);
    (means, (cov, step(var, product(b, b), lambda)))
}

/// The natural logarithm in Q32.
pub(crate) fn ln(value: Fx) -> i64 {
    value.ln().raw() << (Q32 - FB)
}
