//! Pure rules of state bonds as tax receipts drawn forward (Plan 4c package C1b, spec A1, A3, A4,
//! A7, A10): whole coins and whole permille, multiplied in `i128` and divided once, rounded down.

/// A1: the weeks of receipts the first estimate is made from.
pub const FIRST_ESTIMATE_WEEKS: i32 = 13;
pub const YEAR_WEEKS: i64 = 52;

fn narrow(value: i128) -> i64 {
    value.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

/// A1: the first year's expected receipts, the first 13 weeks times four.
pub fn first_estimate(received_13_weeks: i64) -> i64 {
    received_13_weeks.max(0).saturating_mul(4)
}

/// A1: `E = keep·E_prev + (1 − keep)·R`, receipts not below 0.
pub fn expected_receipts(prev: i64, received: i64, keep: i64) -> i64 {
    let mixed =
        i128::from(prev) * i128::from(keep) + i128::from(received.max(0)) * i128::from(1000 - keep);
    narrow(mixed / 1000)
}

/// A3: the part of expected receipts that may be pledged to debt service.
pub fn pledge_cap(expected: i64, pledge: i64) -> i64 {
    narrow(i128::from(expected) * i128::from(pledge) / 1000)
}

/// One year of a declining holding: each week `accrual(face)` interest and `max(face / weeks,
/// LEAST_STATE_PRINCIPAL)` principal (what is left at most). Returns (service of the 52 weeks, face left).
pub fn service_year(face: i64, weeks: i64, accrual: impl Fn(i64) -> i64) -> (i64, i64) {
    let mut face = face.max(0);
    let mut service = 0i64;
    for _ in 0..YEAR_WEEKS {
        if face == 0 {
            break;
        }
        let part = (face / weeks.max(1))
            .max(fes_data::money::LEAST_STATE_PRINCIPAL)
            .min(face);
        service = service.saturating_add(accrual(face)).saturating_add(part);
        face -= part;
    }
    (service, face)
}

/// The largest extra face in `0..=upper` with `service(extra) <= cap`; `service` must not fall as
/// its argument grows. 0 when `service(0) > cap`.
pub fn largest_face(cap: i64, upper: i64, service: impl Fn(i64) -> i64) -> i64 {
    let (mut low, mut high) = (0i64, upper.max(0));
    if service(0) > cap {
        return 0;
    }
    while low < high {
        let mid = high - (high - low) / 2;
        if service(mid) <= cap {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

/// A7: yearly service over the pledged part of `E`, permille, at most 1000; 0 without debt and
/// 1000 with debt and nothing pledged.
pub fn debt_ratio(service_due: i64, expected: i64, pledge: i64) -> i64 {
    if service_due <= 0 {
        return 0;
    }
    let cap = pledge_cap(expected, pledge);
    if cap <= 0 {
        return 1000;
    }
    (i128::from(service_due) * 1000 / i128::from(cap)).min(1000) as i64
}

/// A10: the pledged part of `E` over the service due, permille; `None` without debt.
pub fn tax_cover(service_due: i64, expected: i64, pledge: i64) -> Option<i64> {
    (service_due > 0).then(|| {
        let cap = i128::from(pledge_cap(expected, pledge).max(0));
        narrow(cap * 1000 / i128::from(service_due))
    })
}

/// A4: the week's pledge. `pending` is the unpledged net tax carried so far (it may be negative),
/// `net` the week's. Returns (coins for the fund, pending carried on, permille remainder carried
/// on).
pub fn pledge_part(
    pending: i64,
    net: i64,
    pledge: i64,
    remainder: i64,
    fund_need: i64,
) -> (i64, i64, i64) {
    let pool = pending.saturating_add(net);
    if pool <= 0 {
        return (0, pool, remainder);
    }
    let raw = i128::from(pool) * i128::from(pledge) + i128::from(remainder);
    let want = narrow(raw / 1000);
    let coins = want.min(fund_need.max(0));
    let carried = if coins == want {
        (raw % 1000) as i64
    } else {
        0
    };
    (coins, 0, carried)
}

/// The pledge of `unpaid` coins the wallet could not pay, as `pledge_part` takes it up next week:
/// (pending, remainder), exact to the permille.
pub fn pledge_again(unpaid: i64, pledge: i64, remainder: i64) -> (i64, i64) {
    if unpaid <= 0 || pledge <= 0 {
        return (0, remainder);
    }
    let owed = i128::from(unpaid) * 1000 + i128::from(remainder);
    let pledge = i128::from(pledge);
    (narrow(owed / pledge), (owed % pledge) as i64)
}

/// What each holding gets when `available` coins meet `owed`: everything when there is enough;
/// else `available × owed[i] / Σ owed` rounded down, and the coins left over go one each to the
/// holdings with the largest remainder of that division, ties to the lower index.
pub fn share_shortfall(owed: &[i64], available: i64) -> Vec<i64> {
    let total: i128 = owed.iter().map(|&o| i128::from(o.max(0))).sum();
    let available = i128::from(available.max(0));
    if total == 0 || available >= total {
        return owed.iter().map(|&o| o.max(0)).collect();
    }
    let mut parts = Vec::with_capacity(owed.len());
    let mut remainders = Vec::with_capacity(owed.len());
    let mut given = 0i128;
    for (i, &o) in owed.iter().enumerate() {
        let product = available * i128::from(o.max(0));
        parts.push((product / total) as i64);
        remainders.push((std::cmp::Reverse(product % total), i));
        given += product / total;
    }
    remainders.sort();
    let left = (available - given) as usize;
    for &(_, i) in remainders.iter().take(left) {
        parts[i] += 1;
    }
    parts
}
