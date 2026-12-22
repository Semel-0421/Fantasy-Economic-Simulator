//! Integer math for game-class formulas (statistics and forecast formulas design, section 5):
//! roots, logarithms, exponentials, the normal distribution and exponential moments on `Fx`.
//! Integers only, so every result has the same bits on every machine. Nothing here panics: a
//! `checked_` form returns `None` outside its domain or range, the plain form saturates.
use crate::Fx;

const FB: u32 = Fx::FRACTION_BITS;
const ONE: i128 = Fx::ONE_RAW as i128;
const Q32: u32 = 32;
const ONE_Q32: u128 = 1 << Q32;
const Q56: u32 = 56;
/// ln 2 and log2 e in Q32.
const LN2_Q32: i128 = 2_977_044_472;
const LOG2E_Q32: i128 = 6_196_328_019;
/// The exponent of two from which a result no longer fits Q47.16.
const EXP2_OVERFLOW: i128 = 47;
/// Below this exponent of two a result rounds to zero.
const EXP2_UNDERFLOW: i128 = -18;
const SLOT_BITS: u32 = 6;
/// The normal table's last argument, 4.0, and its step of 1/64 as a raw shift.
const CDF_END_RAW: u64 = 4 << FB;
const CDF_STEP_BITS: u32 = FB - SLOT_BITS;
/// A deviation from which its square cannot fit Q47.16 at any non-zero weight.
const DEVIATION_LIMIT: u128 = 1 << 55;

/// log2(1 + i/64) in Q56 for i = 0..=64: one entry per slot and one for the end of the last.
#[rustfmt::skip]
const LOG2_TABLE: [i128; 65] = [
    0, 1611770790720650, 3198933430402756, 4762228056301467, 6302361908220694,
    7820011249707962, 9315823151018951, 10790417145617460, 12244386770824463, 13678301002205030,
    15092705590368552, 16488124308042464, 17865060114550804, 19223996244176343, 20565397224299750,
    21889709828683699, 23197363970797100, 24488773541648926, 25764337196217209, 27024439092212049,
    28269449584598051, 29499725879017794, 30715612647000707, 31917442605608282, 33105537063954492,
    34280206438847304, 35441750741621563, 36590460038073338, 37726614883259699, 38850486732794397,
    39962338332147823, 41062424085347904, 42150990404376200, 43228276040459574, 44294512398371638,
    45349923834778955, 46394727941594200, 47429135815231431, 48453352312596894, 49467576294591862,
    50472000857851486, 51466813555395151, 52452196606818974, 53428327098619680, 54395377175200663,
    55353514221075546, 56302901034751592, 57243695994744751, 58176053218149787, 59100122712162551,
    60016050518927004, 60923978854056799, 61824046239160018, 62716387628675950, 63601134531314346,
    64478415126370482, 65348354375173300, 66211074127908984, 67066693226048355, 67915327600593409,
    68757090366346133, 69592091912391300, 70420439988974250, 71242239790944667, 72057594037927936,
];

/// The series of log2(1 + r): log2 e / n in Q63 for n = 6 down to 1, the signs left out.
const LOG2_SERIES: [u64; 6] = {
    const LOG2E_Q63: u64 = 13_306_513_097_844_322_492;
    [
        LOG2E_Q63 / 6,
        LOG2E_Q63 / 5,
        LOG2E_Q63 / 4,
        LOG2E_Q63 / 3,
        LOG2E_Q63 / 2,
        LOG2E_Q63,
    ]
};

/// 2^(i/64) in Q32 for i = 0..64.
#[rustfmt::skip]
const EXP2_TABLE: [u64; 64] = [
    4294967296, 4341736423, 4389014833, 4436808071, 4485121744, 4533961517,
    4583333121, 4633242347, 4683695048, 4734697143, 4786254615, 4838373510,
    4891059943, 4944320094, 4998160210, 5052586606, 5107605667, 5163223846,
    5219447668, 5276283726, 5333738689, 5391819295, 5450532358, 5509884764,
    5569883475, 5630535530, 5691848042, 5753828203, 5816483285, 5879820635,
    5943847684, 6008571941, 6074001000, 6140142534, 6207004303, 6274594148,
    6342919999, 6411989869, 6481811861, 6552394164, 6623745059, 6695872913,
    6768786189, 6842493438, 6917003306, 6992324534, 7068465956, 7145436504,
    7223245206, 7301901189, 7381413680, 7461792005, 7543045592, 7625183973,
    7708216783, 7792153760, 7877004752, 7962779710, 8049488696, 8137141881,
    8225749546, 8315322086, 8405870007, 8497403930,
];

/// The standard normal distribution at i/64 in Q32 for i = 0..=256, that is on [0, 4].
#[rustfmt::skip]
const CDF_TABLE: [u32; 257] = [
    2147483648, 2174255122, 2201020061, 2227771934, 2254504222, 2281210416, 2307884032, 2334518603,
    2361107697, 2387644910, 2414123880, 2440538283, 2466881847, 2493148346, 2519331613, 2545425542,
    2571424089, 2597321279, 2623111210, 2648788058, 2674346077, 2699779608, 2725083079, 2750251010,
    2775278016, 2800158810, 2824888211, 2849461137, 2873872620, 2898117800, 2922191932, 2946090388,
    2969808658, 2993342354, 3016687214, 3039839098, 3062793999, 3085548036, 3108097460, 3130438658,
    3152568148, 3174482585, 3196178763, 3217653612, 3238904200, 3259927737, 3280721571, 3301283192,
    3321610229, 3341700454, 3361551779, 3381162255, 3400530078, 3419653578, 3438531230, 3457161645,
    3475543573, 3493675901, 3511557651, 3529187983, 3546566187, 3563691689, 3580564042, 3597182931,
    3613548169, 3629659692, 3645517563, 3661121963, 3676473198, 3691571687, 3706417966, 3721012686,
    3735356606, 3749450595, 3763295628, 3776892781, 3790243234, 3803348262, 3816209237, 3828827623,
    3841204973, 3853342929, 3865243215, 3876907636, 3888338076, 3899536495, 3910504924, 3921245465,
    3931760284, 3942051613, 3952121743, 3961973023, 3971607857, 3981028700, 3990238056, 3999238475,
    4008032551, 4016622917, 4025012243, 4033203233, 4041198625, 4049001185, 4056613704, 4064038998,
    4071279904, 4078339277, 4085219988, 4091924921, 4098456973, 4104819047, 4111014054, 4117044909,
    4122914527, 4128625826, 4134181719, 4139585115, 4144838918, 4149946021, 4154909309, 4159731655,
    4164415916, 4168964937, 4173381544, 4177668543, 4181828723, 4185864850, 4189779667, 4193575894,
    4197256223, 4200823323, 4204279833, 4207628364, 4210871498, 4214011785, 4217051744, 4219993862,
    4222840594, 4225594359, 4228257544, 4230832498, 4233321538, 4235726942, 4238050953, 4240295778,
    4242463586, 4244556507, 4246576635, 4248526026, 4250406698, 4252220631, 4253969765, 4255656004,
    4257281212, 4258847217, 4260355806, 4261808730, 4263207700, 4264554393, 4265850444, 4267097455,
    4268296987, 4269450566, 4270559682, 4271625790, 4272650305, 4273634611, 4274580055, 4275487949,
    4276359572, 4277196169, 4277998951, 4278769097, 4279507754, 4280216036, 4280895026, 4281545777,
    4282169310, 4282766620, 4283338668, 4283886389, 4284410691, 4284912451, 4285392522, 4285851729,
    4286290872, 4286710724, 4287112036, 4287495531, 4287861913, 4288211859, 4288546024, 4288865043,
    4289169528, 4289460070, 4289737239, 4290001587, 4290253645, 4290493926, 4290722924, 4290941116,
    4291148961, 4291346902, 4291535363, 4291714756, 4291885475, 4292047900, 4292202396, 4292349314,
    4292488992, 4292621755, 4292747913, 4292867766, 4292981601, 4293089695, 4293192311, 4293289704,
    4293382116, 4293469782, 4293552924, 4293631757, 4293706485, 4293777306, 4293844407, 4293907968,
    4293968162, 4294025152, 4294079095, 4294130144, 4294178440, 4294224121, 4294267318, 4294308157,
    4294346756, 4294383230, 4294417687, 4294450230, 4294480959, 4294509968, 4294537346, 4294563178,
    4294587547, 4294610528, 4294632196, 4294652622, 4294671870, 4294690006, 4294707089, 4294723176,
    4294738321, 4294752577, 4294765992, 4294778613, 4294790483, 4294801645, 4294812139, 4294822002,
    4294831269,
];

/// `value / 2^shift`, rounded half away from zero (the rounding of `Fx::mul_int`).
fn round_shift(value: i128, shift: u32) -> i128 {
    let half = 1i128 << (shift - 1);
    if value >= 0 {
        (value + half) >> shift
    } else {
        -((half - value) >> shift)
    }
}

fn saturate(raw: i128) -> Fx {
    Fx::from_raw(raw.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
}

/// The largest integer whose square does not exceed `n` (Newton from above).
pub fn isqrt(n: u128) -> u64 {
    if n == 0 {
        return 0;
    }
    let bits = u128::BITS - n.leading_zeros();
    let mut root = 1u128 << bits.div_ceil(2);
    loop {
        let next = (root + n / root) >> 1;
        if next >= root {
            return root as u64;
        }
        root = next;
    }
}

/// log2 of a positive raw Fx in Q56, within 2^-44: the whole part from the top bit, the table
/// at the slot's start `c`, and six terms of the series in `r = x/c - 1 < 1/64`. It never falls
/// as the argument rises: one step of `r` moves the result far more than the series' rounding
/// does, and a slot is held to the start of the next one. Powers of two are exact.
fn log2_q56(raw: i64) -> i128 {
    debug_assert!(raw > 0);
    const REST_BITS: u32 = 63 - SLOT_BITS;
    let zeros = raw.leading_zeros();
    let top = i128::from(63 - zeros) - i128::from(FB);
    let mantissa = (raw as u64) << zeros;
    let slot = (mantissa >> REST_BITS) & ((1 << SLOT_BITS) - 1);
    let rest = mantissa & ((1 << REST_BITS) - 1);
    let r = u128::from(rest / (2 * ((1 << SLOT_BITS) + slot)));
    let series = LOG2_SERIES
        .iter()
        .fold(0, |tail, &term| u128::from(term) - ((r * tail) >> Q56));
    let step = ((r * series) >> 63) as i128;
    let slot = slot as usize;
    (top << Q56) + (LOG2_TABLE[slot] + step).min(LOG2_TABLE[slot + 1])
}

/// 2 to a Q48 power as a raw Fx, rounded to nearest; `None` when it does not fit. The whole
/// part is a shift, the fraction's top six bits read the table and the rest is a cubic in
/// `rest * ln 2`.
fn exp2_q48(power: i128) -> Option<i64> {
    const REST_BITS: u32 = 48 - SLOT_BITS;
    let whole = power >> 48;
    if whole >= EXP2_OVERFLOW {
        return None;
    }
    if whole < EXP2_UNDERFLOW {
        return Some(0);
    }
    let fraction = (power - (whole << 48)) as u128;
    let rest = fraction & ((1 << REST_BITS) - 1);
    let d = (rest * LN2_Q32 as u128) >> 48;
    let d2 = (d * d) >> Q32;
    let d3 = (d2 * d) >> Q32;
    let series = ONE_Q32 + d + d2 / 2 + d3 / 6;
    let mantissa = (u128::from(EXP2_TABLE[(fraction >> REST_BITS) as usize]) * series) >> Q32;
    let shift = (Q32 - FB) as i32 - whole as i32;
    let raw = if shift > 0 {
        (mantissa + (1 << (shift - 1))) >> shift
    } else {
        mantissa << -shift
    };
    i64::try_from(raw).ok()
}

/// A positive number as `mantissa * 2^exponent` with the mantissa's top bit set, so a long
/// product keeps 64 bits at every step.
#[derive(Clone, Copy)]
struct Scaled {
    mantissa: u64,
    exponent: i64,
}

impl Scaled {
    const ONE: Scaled = Scaled {
        mantissa: 1 << 63,
        exponent: -63,
    };

    fn from_raw(magnitude: u64) -> Scaled {
        let zeros = magnitude.leading_zeros();
        Scaled {
            mantissa: magnitude << zeros,
            exponent: -i64::from(zeros) - i64::from(FB),
        }
    }

    fn times(self, other: Scaled) -> Scaled {
        let product = u128::from(self.mantissa) * u128::from(other.mantissa);
        let zeros = product.leading_zeros();
        Scaled {
            mantissa: ((product << zeros) >> 64) as u64,
            exponent: self.exponent + other.exponent + 64 - i64::from(zeros),
        }
    }

    fn reciprocal(self) -> Scaled {
        let quotient = (1u128 << 127) / u128::from(self.mantissa);
        match u64::try_from(quotient) {
            Ok(mantissa) => Scaled {
                mantissa,
                exponent: -127 - self.exponent,
            },
            Err(_) => Scaled {
                mantissa: 1 << 63,
                exponent: -126 - self.exponent,
            },
        }
    }

    fn powi(self, n: u32) -> Scaled {
        let (mut result, mut square, mut left) = (Scaled::ONE, self, n);
        while left != 0 {
            if left & 1 != 0 {
                result = result.times(square);
            }
            square = square.times(square);
            left >>= 1;
        }
        result
    }

    /// The number with its sign as an Fx, rounded to nearest; `None` when it does not fit. The
    /// sign comes in here because the lowest Fx has no positive twin.
    fn to_fx(self, negative: bool) -> Option<Fx> {
        let shift = -(self.exponent + i64::from(FB));
        if shift < 0 {
            return None;
        }
        if shift > 64 {
            return Some(Fx::ZERO);
        }
        let half = (1u128 << shift) >> 1;
        let magnitude = ((u128::from(self.mantissa) + half) >> shift) as i128;
        let signed = if negative { -magnitude } else { magnitude };
        i64::try_from(signed).ok().map(Fx::from_raw)
    }
}

impl Fx {
    const MAX: Fx = Fx::from_raw(i64::MAX);
    const MIN: Fx = Fx::from_raw(i64::MIN);

    /// The square root rounded down to the raw step; zero for a negative value.
    pub fn sqrt(self) -> Fx {
        Fx::from_raw(isqrt((self.raw().max(0) as u128) << FB) as i64)
    }

    /// log2, within 2^-12; `None` for zero or a negative value.
    pub fn checked_log2(self) -> Option<Fx> {
        (self.raw() > 0).then(|| self.log2())
    }

    /// log2, within 2^-12. Zero or a negative value reads as the smallest positive one.
    pub fn log2(self) -> Fx {
        Fx::from_raw(round_shift(log2_q56(self.raw().max(1)), Q56 - FB) as i64)
    }

    /// The natural logarithm, within 2^-12; `None` for zero or a negative value.
    pub fn checked_ln(self) -> Option<Fx> {
        (self.raw() > 0).then(|| self.ln())
    }

    /// The natural logarithm, within 2^-12. Zero or a negative value reads as the smallest
    /// positive one.
    pub fn ln(self) -> Fx {
        let product = log2_q56(self.raw().max(1)) * LN2_Q32;
        Fx::from_raw(round_shift(product, Q56 + Q32 - FB) as i64)
    }

    /// e to this power, within 2^-12 of the result and half a raw step; `None` when it does
    /// not fit.
    pub fn checked_exp(self) -> Option<Fx> {
        exp2_q48(i128::from(self.raw()) * LOG2E_Q32).map(Fx::from_raw)
    }

    /// `checked_exp`, the largest value in place of `None`.
    pub fn exp(self) -> Fx {
        self.checked_exp().unwrap_or(Fx::MAX)
    }

    /// `self^y = exp(y ln self)`. `None` for a negative base, for zero to a negative power and
    /// when the result does not fit; zero to the power zero is one. Within 2^-12 of the result
    /// and half a raw step for every base and exponent: an exponent whose result neither
    /// overflows nor rounds to zero is below 2^21.1, and the logarithm is that much finer.
    /// `None` is no exact overflow test: within about 2^-23 of 2^47, relative, either answer
    /// can come out.
    pub fn checked_pow(self, y: Fx) -> Option<Fx> {
        match (self.raw().signum(), y.raw().signum()) {
            (-1, _) | (0, -1) => None,
            (0, 0) => Some(Fx::ONE),
            (0, _) => Some(Fx::ZERO),
            _ => {
                let power = i128::from(y.raw()) * log2_q56(self.raw());
                exp2_q48(power >> (FB + Q56 - 48)).map(Fx::from_raw)
            }
        }
    }

    /// `checked_pow`; zero for a negative base and the largest value where the result does
    /// not fit.
    pub fn pow(self, y: Fx) -> Fx {
        let fallback = if self.raw() < 0 { Fx::ZERO } else { Fx::MAX };
        self.checked_pow(y).unwrap_or(fallback)
    }

    /// A whole power by squaring; `None` for zero to a negative power and when the result does
    /// not fit. Every product is cut to 64 bits and the last step rounds to nearest, so the
    /// result is within `(|n| + 1) * 2^-63` of its value and half a raw step, not always the
    /// nearest raw: a large result can be a few steps off, more under a long exponent.
    pub fn checked_powi(self, n: i32) -> Option<Fx> {
        if n == 0 {
            return Some(Fx::ONE);
        }
        if self.raw() == 0 {
            return (n > 0).then_some(Fx::ZERO);
        }
        let power = Scaled::from_raw(self.raw().unsigned_abs()).powi(n.unsigned_abs());
        let negative = self.raw() < 0 && n % 2 != 0;
        if n < 0 { power.reciprocal() } else { power }.to_fx(negative)
    }

    /// `checked_powi`, the largest value of the result's sign in place of `None`.
    pub fn powi(self, n: i32) -> Fx {
        let fallback = if self.raw() < 0 && n % 2 != 0 {
            Fx::MIN
        } else {
            Fx::MAX
        };
        self.checked_powi(n).unwrap_or(fallback)
    }
}

/// The standard normal distribution, within 10^-4: the table read linearly on [0, 4], the far
/// end held beyond it, and `1 - cdf(-z)` below zero, so `cdf(z) + cdf(-z)` is exactly one.
pub fn normal_cdf(z: Fx) -> Fx {
    let distance = z.raw().unsigned_abs().min(CDF_END_RAW);
    let slot = (distance >> CDF_STEP_BITS) as usize;
    let part = distance & ((1 << CDF_STEP_BITS) - 1);
    let low = u64::from(CDF_TABLE[slot]);
    let high = u64::from(CDF_TABLE[(slot + 1).min(CDF_TABLE.len() - 1)]);
    let wide = (low << CDF_STEP_BITS) + (high - low) * part;
    let shift = Q32 + CDF_STEP_BITS - FB;
    let upper = ((wide + (1 << (shift - 1))) >> shift) as i64;
    Fx::from_raw(if z.raw() < 0 {
        Fx::ONE_RAW - upper
    } else {
        upper
    })
}

/// One step of an exponential mean and variance, `lambda` being the weight of the old value
/// (held to [0, 1]): `m = lambda*mean + (1 - lambda)*x`, then
/// `v = lambda*var + (1 - lambda)*(x - m)^2` around the new mean. Each is the exact sum rounded
/// once to the raw step; a variance too large for Fx becomes the largest value.
pub fn ew_update(mean: Fx, var: Fx, x: Fx, lambda: Fx) -> (Fx, Fx) {
    let keep = i128::from(lambda.raw()).clamp(0, ONE);
    let take = ONE - keep;
    let old = var.raw().max(0);
    let sum = keep * i128::from(mean.raw()) + take * i128::from(x.raw());
    let m = round_shift(sum, FB);
    if take == 0 {
        return (mean, Fx::from_raw(old));
    }
    let deviation = (i128::from(x.raw()) - m).unsigned_abs();
    if deviation >= DEVIATION_LIMIT {
        return (saturate(m), Fx::MAX);
    }
    let kept = (keep as u128 * old as u128) << FB;
    let wide = kept + take as u128 * deviation * deviation;
    let v = (wide + (1 << (2 * FB - 1))) >> (2 * FB);
    (saturate(m), saturate(v.min(i64::MAX as u128) as i128))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DetRandom;

    fn assert_rises(raw: i64) {
        let (low, high) = (log2_q56(raw), log2_q56(raw + 1));
        assert!(low <= high, "log2 falls after raw {raw}: {low} {high}");
    }

    #[test]
    fn log2_never_falls_between_neighbours_across_every_slot() {
        for start in (0..63 * 64u128).map(|i| (((64 + i % 64) << (i / 64)) >> 6) as i64) {
            (-3..=3)
                .map(|d| start.saturating_add(d).clamp(1, i64::MAX - 1))
                .for_each(assert_rises);
        }
        let mut rng = DetRandom::new(17);
        for _ in 0..200_000 {
            let v = rng.next_u64();
            assert_rises(((v >> (1 + v % 63)) as i64).clamp(1, i64::MAX - 1));
        }
        (1..1 << 19).for_each(assert_rises);
        assert_rises(i64::MAX - 1);
    }

    /// The true values in Q56, held to the stated 2^-44. The series' last terms only show at the
    /// end of the first slot, its first terms next to one.
    #[test]
    fn log2_near_one_keeps_every_term_of_its_series() {
        for (raw, want) in [(65_537, 1_586_247_870_712), (66_559, 1_610_208_923_014_630)] {
            let off = log2_q56(raw) - want;
            assert!(
                off.abs() <= 1 << (Q56 - 44),
                "log2 of raw {raw} is off by {off}"
            );
        }
    }

    /// The end of each slot stays just under the start of the next, or `exp` would fall there.
    #[test]
    fn exp2_slots_end_a_few_units_below_the_next_start() {
        // From 2^45 up a raw is the Q32 mantissa shifted left, so no rounding hides a unit.
        const SHIFT: u32 = 45 + FB - Q32;
        for slot in 1..=64 {
            let start = (45 << 48) + (slot << (48 - SLOT_BITS));
            let [end, next] = [start - 1, start].map(|p| exp2_q48(p).unwrap() >> SHIFT);
            let margin = next - end;
            assert!((4..=9).contains(&margin), "slot {slot}: margin {margin}");
        }
    }

    #[test]
    fn log2_is_exact_on_every_power_of_two() {
        for bit in 0..63 {
            assert_eq!(log2_q56(1 << bit), (i128::from(bit) - 16) << Q56);
        }
    }
}
