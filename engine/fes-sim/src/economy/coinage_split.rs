//! Pure integer rules of the coinage plan (4b): the split of a continent's yearly room among its
//! nations (C2a), the metal a nation strikes for its share (C3, C4) and the start bullion (M2).
//! No world state; every function is deterministic and uses `i128` for products.

/// C2a. Returns one share per entry; Σ shares <= room; share[i] <= caps[i]; weight 0 gets 0.
pub fn split_room(room: i64, weights: &[i64], caps: &[i64]) -> Vec<i64> {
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
        let part = |i: usize| (left as i128 * weights[i] as i128 / total) as i64;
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
            // The remainder of the division goes one coin each to the largest weights still
            // under their cap, lowest number on a tie. Every part is below its cap here, so
            // one more coin always fits.
            let mut order = active.clone();
            order.sort_by(|&a, &b| weights[b].cmp(&weights[a]).then(a.cmp(&b)));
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

/// Exact floor(a * b / d) for any u128 inputs with 0 < d < 2^127; None when the quotient exceeds u128.
fn mul_div_floor(a: u128, b: u128, d: u128) -> Option<u128> {
    let (q, r) = (a / d, a % d);
    let whole = q.checked_mul(b)?;
    // floor(r * b / d) with r < d, by binary long multiplication: the running remainder stays
    // below d, so doubling it never overflows, and the quotient stays below b.
    let (mut acc_q, mut acc_r) = (0u128, 0u128);
    for bit in (0..128).rev() {
        acc_q <<= 1;
        acc_r <<= 1;
        if acc_r >= d {
            acc_r -= d;
            acc_q += 1;
        }
        if (b >> bit) & 1 == 1 {
            acc_r += r;
            if acc_r >= d {
                acc_r -= d;
                acc_q += 1;
            }
        }
    }
    whole.checked_add(acc_q)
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
