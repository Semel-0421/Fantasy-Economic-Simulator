//! Exponential moments of logarithms in Q32: a raw `Fx` step would swallow the variance of a
//! weekly move under a third of a percent.
use fes_core::Fx;

const Q32: u32 = 32;
const FB: u32 = Fx::ONE_RAW.trailing_zeros();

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

/// The natural logarithm in Q32.
pub(crate) fn ln(value: Fx) -> i64 {
    value.ln().raw() << (Q32 - FB)
}
