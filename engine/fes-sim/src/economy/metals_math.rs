//! Plan 4m: the pure integer rules of mining quotas, shares and right fees (spec G3 to G5).
//! No world state; rates are whole permille.

/// Exact floor(a * b / d) for any u128 inputs with 0 < d < 2^127; None when the quotient exceeds u128.
pub(super) fn mul_div_floor(a: u128, b: u128, d: u128) -> Option<u128> {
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

/// G4. Dear when price_sum > par × weeks: + quota × step / 1000. Cheap when price_sum × 1000 < par × weeks × low: − the same. With weeks 0 there is no step. In every case the result is then kept within [capacity × min / 1000, capacity].
#[allow(clippy::too_many_arguments)] // the plan fixes this signature
pub fn step_quota(
    quota: i64,
    capacity: i64,
    price_sum: i64,
    weeks: i64,
    par: i64,
    step: i64,
    low: i64,
    min: i64,
) -> i64 {
    // Everything is exact in i128 and narrowed to i64 only after the final clamp.
    let delta = quota as i128 * step as i128 / 1000;
    let mut next = quota as i128;
    if weeks > 0 {
        let sum = price_sum as i128;
        let par_weeks = par as i128 * weeks as i128; // < 2^126
        let cheap = match par_weeks.checked_mul(low as i128) {
            Some(bound) => sum * 1000 < bound,
            // The product is beyond i128, far past any sum x 1000: it is cheap only when it is positive.
            None => (par_weeks < 0) == (low < 0),
        };
        if sum > par_weeks {
            next += delta;
        } else if cheap {
            next -= delta;
        }
    }
    let hi = capacity.max(0) as i128;
    let lo = hi * min as i128 / 1000;
    next.max(lo)
        .min(hi)
        .clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// G5. Shares in proportion to capacity; they sum to min(quota, Σ capacity); the remainder goes one by one to the largest capacity, lowest index on a tie.
pub fn mine_share(quota: i64, capacities: &[i64]) -> Vec<i64> {
    let caps: Vec<i64> = capacities.iter().map(|c| (*c).max(0)).collect();
    let sum: i128 = caps.iter().map(|c| *c as i128).sum();
    if sum == 0 {
        return vec![0; caps.len()];
    }
    let total = (quota.max(0) as i128).min(sum);
    let mut shares: Vec<i64> = caps
        .iter()
        .map(|c| (total * *c as i128 / sum) as i64)
        .collect();
    let mut remainder = total - shares.iter().map(|s| *s as i128).sum::<i128>();
    let mut order: Vec<usize> = (0..caps.len()).collect();
    order.sort_by(|a, b| caps[*b].cmp(&caps[*a]).then(a.cmp(b)));
    for index in order {
        if remainder == 0 {
            break;
        }
        shares[index] += 1;
        remainder -= 1;
    }
    shares
}

/// G5. share / weeks, plus 1 in the first share % weeks weeks; `week` counts from the share's first week; 0 outside 0..weeks.
pub fn weekly_cap(share: i64, weeks: i64, week: i64) -> i64 {
    if weeks <= 0 || week < 0 || week >= weeks || share <= 0 {
        return 0;
    }
    share / weeks + i64::from(week < share % weeks)
}

/// G5. The share of a right granted during a year: capacity × open_quota × weeks_left / (open_capacity × 52); capacity × weeks_left / 52 when open_capacity is 0. open_quota and open_capacity are the nation's figures fixed at the new year, so every grant of one year gets the same ratio, whatever their order.
pub fn part_year_share(capacity: i64, open_quota: i64, open_capacity: i64, weeks_left: i64) -> i64 {
    let weeks_left = weeks_left.max(0) as u128;
    let capacity = capacity.max(0) as u128;
    let value = if open_capacity <= 0 {
        capacity * weeks_left / 52
    } else {
        let product = capacity * open_quota.max(0) as u128; // < 2^126
        mul_div_floor(product, weeks_left, open_capacity as u128 * 52).unwrap_or(u128::MAX)
    };
    value.min(i64::MAX as u128) as i64
}

/// G3. share × par × preempt × fee / 1_000_000.
pub fn right_fee(share: i64, par: i64, preempt: i64, fee: i64) -> i64 {
    // Magnitudes in u128 (two products of two i64 each), the sign kept apart; rounds toward zero.
    let negative = [share, par, preempt, fee]
        .iter()
        .filter(|v| **v < 0)
        .count()
        % 2
        == 1;
    let left = share.unsigned_abs() as u128 * par.unsigned_abs() as u128;
    let right = preempt.unsigned_abs() as u128 * fee.unsigned_abs() as u128;
    let magnitude = mul_div_floor(left, right, 1_000_000).unwrap_or(u128::MAX);
    if negative {
        (-(magnitude.min(1u128 << 63) as i128)) as i64
    } else {
        magnitude.min(i64::MAX as u128) as i64
    }
}

/// a × b / 1000 for values of 0 and more, rounded down.
pub(crate) fn permille_of(a: i64, b: i64) -> i64 {
    let value = i128::from(a.max(0)) * i128::from(b.max(0)) / 1000;
    value.min(i128::from(i64::MAX)) as i64
}

/// U2a: par × grade / 1000.
pub fn unit_par(par: i64, grade: i64) -> i64 {
    permille_of(par, grade)
}

/// U2a: units × grade, in thousandths of a fine unit.
pub fn fine_mils(units: i64, grade: i64) -> i64 {
    units.saturating_mul(grade)
}

/// P1: par × grade × preempt / 1_000_000.
pub fn preempt_price(par: i64, grade: i64, preempt: i64) -> i64 {
    let product = par.max(0) as u128 * grade.max(0) as u128;
    let value = mul_div_floor(product, preempt.max(0) as u128, 1_000_000);
    value.map_or(i64::MAX, |v| v.min(i64::MAX as u128) as i64)
}

/// P1, P2. min(offered, gap_value / par, spendable / price), not below 0. `par` is the unit's par.
pub fn preempt_units(offered: i64, price: i64, gap_value: i64, par: i64, spendable: i64) -> i64 {
    if price <= 0 || par <= 0 {
        return 0;
    }
    offered
        .min(gap_value.max(0) / par)
        .min(spendable.max(0) / price)
        .max(0)
}

/// P3, P3a. 0 when price > cap; else min(available, gap_value / par, spendable / price). `par` is
/// the unit's par.
pub fn bid_units(
    available: i64,
    price: i64,
    cap: i64,
    gap_value: i64,
    par: i64,
    spendable: i64,
) -> i64 {
    if price > cap {
        return 0;
    }
    preempt_units(available, price, gap_value, par, spendable)
}

/// a × b / d for values of 0 and more, rounded up; 0 when d is 0.
fn share_up(a: i64, b: i128, d: i128) -> i128 {
    if d <= 0 {
        return 0;
    }
    (i128::from(a.max(0)) * b + d - 1) / d
}

/// A mine as `crown_shares_of` reads it: its weekly allowance, then a unit's par and pre-emption price.
pub type MineTerms = (i64, i64, i64);

/// G5a. What a nation wants of coin metal this week, split over its mines. It wants the units that fill `gap_value` at par, rounded up,
/// at most what `spendable` pays and what the mines may dig. Shares follow the allowances; the
/// remainder goes one by one from the first mine, and none is over its allowance.
pub fn crown_shares_of(gap_value: i64, spendable: i64, mines: &[MineTerms]) -> Vec<i64> {
    let sum = |of: fn(&MineTerms) -> i128| mines.iter().map(of).sum::<i128>();
    let allowed = sum(|m| i128::from(m.0));
    // A nation with both metals counts a unit as the mix its mines may dig.
    let at_par = sum(|m| i128::from(m.0) * i128::from(m.1));
    let at_price = sum(|m| i128::from(m.0) * i128::from(m.2));
    let units = share_up(gap_value, allowed, at_par)
        .min(share_up(spendable, allowed, at_price))
        .min(allowed);
    if units == 0 {
        return vec![0; mines.len()];
    }
    let mut shares: Vec<i64> = mines
        .iter()
        .map(|m| (units * i128::from(m.0) / allowed) as i64)
        .collect();
    let left = units - shares.iter().map(|&s| i128::from(s)).sum::<i128>();
    let open = (0..mines.len()).filter(|&i| mines[i].0 > shares[i]);
    for i in open.take(left as usize).collect::<Vec<_>>() {
        shares[i] += 1;
    }
    shares
}

/// W4. Fine thousandths in one unit of an item; raw metal is one unit in and one out.
pub fn content_mils(metal_in: i64, pieces_out: i64, grade: i64) -> i64 {
    i64::try_from(i128::from(metal_in) * i128::from(grade) / i128::from(pieces_out))
        .expect("piece content")
}

/// W4a. What a mint gets out of `pieces`, in thousandths, over the whole batch.
pub fn melt_yield(pieces: i64, content: i64, melt: i64) -> i64 {
    permille_of(fine_mils(pieces, content), melt)
}

/// W5. The most a mint pays for one piece: a part of the value of the metal it yields.
pub fn piece_bid(content: i64, par: i64, melt: i64, bid: i64) -> i64 {
    let value = i128::from(content) * i128::from(par) * i128::from(melt) * i128::from(bid);
    i64::try_from(value / 1_000_000_000).unwrap_or(i64::MAX)
}

/// W4. Takes pieces off the (content, pieces) lines until they hold no more than the `used`
/// thousandths: the richest line first, the last one on a tie.
pub fn cut_to_metal(used: i64, lines: &mut [(i64, i64)]) {
    let mut excess = lines
        .iter()
        .map(|&(c, n)| i128::from(c) * i128::from(n))
        .sum::<i128>()
        - i128::from(used);
    while excess > 0 {
        let (content, count) = lines
            .iter_mut()
            .filter(|(c, n)| *c > 0 && *n > 0)
            .max_by_key(|(c, _)| *c)
            .expect("positive excess");
        let c = i128::from(*content);
        let cut = ((excess + c - 1) / c).min(i128::from(*count));
        *count -= cut as i64;
        excess -= cut * c;
    }
}
