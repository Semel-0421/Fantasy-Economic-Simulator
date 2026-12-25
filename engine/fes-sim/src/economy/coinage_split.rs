//! Pure integer rules of the coinage plan (4b): the split of a continent's yearly room among its
//! nations (C2a), the metal a nation strikes for its share (C3, C4) and the start bullion (M2).
//! No world state; every function is deterministic and uses `i128` for products.

use super::metals_math::mul_div_floor;
use std::cmp::Reverse;

/// C2a. Returns one share per entry; Σ shares <= room; share[i] <= caps[i]; weight 0 gets 0.
pub fn split_room(room: i64, weights: &[i64], caps: &[i64]) -> Vec<i64> {
    // Coins the division leaves over go to the largest weights.
    fill(room, weights, caps, |weight, _| i128::from(weight))
}

/// `amount` over `weights` by largest remainder, lowest index on a tie; what an entry cannot
/// take above its cap goes to the others. The parts sum to `amount`, or to the caps of the
/// entries with weight if that is less. One part can fall by a unit as `amount` grows.
pub fn split_by_remainder(amount: i64, weights: &[i64], caps: &[i64]) -> Vec<i64> {
    fill(amount, weights, caps, |_, remainder| remainder)
}

/// The split of both: `rank` of an entry's weight and the remainder of its division says who is
/// first for a unit left over.
fn fill(room: i64, weights: &[i64], caps: &[i64], rank: impl Fn(i64, i128) -> i128) -> Vec<i64> {
    debug_assert_eq!(weights.len(), caps.len());
    let n = weights.len();
    let cap_of = |i: usize| caps.get(i).copied().unwrap_or(0).max(0);
    let mut shares = vec![0i64; n];
    let mut left = room.max(0);
    let mut active: Vec<usize> = (0..n)
        .filter(|&i| weights[i] > 0 && cap_of(i) > 0)
        .collect();
    // Water-fill: nations whose proportional part reaches their cap take the cap; the room this
    // frees is split again among the rest.
    loop {
        if left == 0 || active.is_empty() {
            return shares;
        }
        let total: i128 = active.iter().map(|&i| weights[i] as i128).sum();
        let product = |i: usize| left as i128 * weights[i] as i128;
        let part = |i: usize| (product(i) / total) as i64;
        let capped: Vec<usize> = active
            .iter()
            .copied()
            .filter(|&i| part(i) >= cap_of(i))
            .collect();
        if capped.is_empty() {
            let mut used = 0i64;
            for &i in &active {
                shares[i] = part(i);
                used += shares[i];
            }
            // Every part is below its cap here, so one more unit always fits.
            let mut order = active.clone();
            order.sort_by_key(|&i| (Reverse(rank(weights[i], product(i) % total)), i));
            let remainder = (left - used) as usize;
            for &i in order.iter().take(remainder) {
                shares[i] += 1;
            }
            return shares;
        }
        for &i in &capped {
            shares[i] = cap_of(i);
            left -= shares[i];
        }
        active.retain(|i| !capped.contains(i));
    }
}

/// C3, C4. Returns (solith units, argen units) with solith*par_s + argen*par_a <= share, never more than held.
pub fn metal_for(share: i64, solith: i64, argen: i64, par_s: i64, par_a: i64) -> (i64, i64) {
    let (solith, argen) = (solith.max(0), argen.max(0));
    if share <= 0 || par_s <= 0 || par_a <= 0 {
        return (0, 0);
    }
    let value_s = solith as i128 * par_s as i128;
    let value_total = value_s + argen as i128 * par_a as i128;
    if value_total == 0 {
        return (0, 0);
    }
    let share = share as i128;
    let (par_s, par_a) = (par_s as i128, par_a as i128);
    // Exact floor(share * value_s / value_total); the quotient is at most share.
    let by_value = mul_div_floor(share as u128, value_s as u128, value_total as u128)
        .map_or(i128::MAX, |v| v as i128);
    let mut s = (by_value / par_s).min(solith as i128);
    let mut rest = share - s * par_s;
    let a = (rest / par_a).min(argen as i128);
    rest -= a * par_a;
    let extra = (rest / par_s).min(solith as i128 - s);
    s += extra;
    (s as i64, a as i64)
}

/// M2. path_target × k × years ÷ (1_000_000 × nations), in i128, rounded down once; k and years in permille; 0 when nations is 0.
pub fn bullion_target(path_target: i64, k: i64, nations: i64, years: i64) -> i64 {
    if nations <= 0 {
        return 0;
    }
    let product = (path_target.max(0) as u128) * (k.max(0) as u128); // < 2^126
    let divisor = 1_000_000u128 * nations as u128; // < 2^84
    let value = mul_div_floor(product, years.max(0) as u128, divisor).unwrap_or(u128::MAX);
    value.min(i64::MAX as u128) as i64 // saturate only when the exact result exceeds i64
}

/// M2. (solith units, argen units): half the target's value in each metal, rounded down to whole units.
pub fn start_bullion(target: i64, par_s: i64, par_a: i64) -> (i64, i64) {
    if target <= 0 || par_s <= 0 || par_a <= 0 {
        return (0, 0);
    }
    let half = target / 2;
    (half / par_s, half / par_a)
}
