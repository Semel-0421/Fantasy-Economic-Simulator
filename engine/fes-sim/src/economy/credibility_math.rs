//! Pure rules of coin credibility and fiscal credit (Plan 4c, spec V2-V5). Integer math only; no world state.
use fes_data::money::LEAST_CUSTODY_FLIGHT;

/// Fiscal score in permille. 0 when the nation is behind on a state bond payment (V2a);
/// else 1000 - min(debt_ratio, 1000) / 2 - min(deficit_years, 4) x 125, the halving rounded down on its own (901 -> 450).
pub fn fiscal_score(debt_ratio: i64, deficit_years: i32, behind: bool) -> i64 {
    if behind {
        return 0;
    }
    let debt = debt_ratio.clamp(0, 1000) / 2;
    let deficits = i64::from(deficit_years.clamp(0, 4)) * 125;
    1000 - debt - deficits
}

/// Narrows an exact i128 result to the i64 range.
fn to_i64(value: i128) -> i64 {
    value.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Coin credibility base after a year (spec V2): minus `fall` after a debasement (not below `floor`),
/// else plus `rise` (not above 1000). A base already under the floor is never raised by a debasement.
pub fn step_coin_base(base: i64, debased: bool, rise: i64, fall: i64, floor: i64) -> i64 {
    let (base, rise, fall, floor) = (base as i128, rise as i128, fall as i128, floor as i128);
    to_i64(if debased {
        (base - fall).max(floor.min(base))
    } else {
        (base + rise).min(1000)
    })
}

/// Fiscal credit only (V3): moves toward the target, capped by `rise` going up and `fall` going down.
pub fn step_base(base: i64, target: i64, rise: i64, fall: i64) -> i64 {
    let (base, target, rise, fall) = (base as i128, target as i128, rise as i128, fall as i128);
    to_i64(if target > base {
        (base + rise).min(target)
    } else {
        (base - fall).max(target)
    })
}

/// Spread in permille of the yearly rate: (1000 - fiscal).max(0) x spread / 1000.
pub fn bond_spread(fiscal: i64, spread: i64) -> i64 {
    to_i64((1000 - fiscal as i128).max(0) * spread as i128 / 1000)
}

/// V5: the weekly spread on a bond's face, face x spread / 52_000, multiplied in i128 and rounded down once.
pub fn weekly_spread(face: i64, spread: i64) -> i64 {
    to_i64(i128::from(face) * i128::from(spread) / 52_000)
}

/// E3: principal written off over the average principal held, permille; 0 when none was held.
pub fn loss_rate(written_off: i64, average_principal: i64) -> i64 {
    if average_principal <= 0 {
        return 0;
    }
    to_i64(i128::from(written_off) * 1000 / i128::from(average_principal))
}

/// E3: net = (best_rate − loss_rate) clamped to 0..=full_yield; (full_yield − net) × 1000 / full_yield.
pub fn custody_share(best_rate: i64, loss_rate: i64, full_yield: i64) -> i64 {
    let full = i128::from(full_yield.max(1));
    let net = (i128::from(best_rate) - i128::from(loss_rate)).clamp(0, full);
    to_i64((full - net) * 1000 / full)
}

/// E4: share × placeable / 1000.
pub fn custody_target(share: i64, placeable: i64) -> i64 {
    to_i64(i128::from(share) * i128::from(placeable) / 1000)
}

/// E4: what a group moves this week; > 0 pays in, < 0 takes out.
pub fn custody_move(
    custody: i64,
    target: i64,
    placing: i64,
    short: i64,
    behind: bool,
    flight: i64,
) -> i64 {
    let mut out = if behind {
        let share = to_i64(i128::from(custody) * i128::from(flight) / 1000);
        share.max(LEAST_CUSTODY_FLIGHT.min(custody.max(0)))
    } else {
        (custody - target).max(0)
    };
    if short > 0 {
        out = out.max(short.min(custody));
    }
    if out > 0 {
        -out
    } else if short > 0 || behind {
        0
    } else {
        (target - custody).max(0).min(placing.max(0))
    }
}

/// E5: the custody counted net of debt to the national bank, and the placeable money in full.
pub fn counted(custody: i64, placeable: i64, debt: i64) -> (i64, i64) {
    ((custody - debt).max(0), placeable)
}

/// E6: the player's custody net of debt, at most the cap.
pub fn player_part(custody: i64, debt: i64, cap: i64) -> i64 {
    (custody - debt).max(0).min(cap.max(0))
}

/// E5: custody × 1000 / placeable, at most 1000; 0 when placeable <= 0.
pub fn entrusted_share(custody: i64, placeable: i64) -> i64 {
    if placeable <= 0 {
        return 0;
    }
    to_i64(i128::from(custody.max(0)) * 1000 / i128::from(placeable)).min(1000)
}

/// sum / weeks; 0 when weeks <= 0.
pub fn yearly_average(sum: i64, weeks: i32) -> i64 {
    if weeks <= 0 {
        return 0;
    }
    sum / i64::from(weeks)
}

/// E7: spread × (1_000_000 − national × relief) / 1_000_000.
pub fn relieved_spread(spread: i64, national: i64, relief: i64) -> i64 {
    let keep = 1_000_000 - i128::from(national) * i128::from(relief);
    to_i64(i128::from(spread) * keep.max(0) / 1_000_000)
}

/// Σ weight × figure / Σ weight over rows with weight > 0; `empty` when nothing is weighted.
fn weighted(rows: &[(i64, i64)], empty: i64) -> i64 {
    let (sum, weight) = rows
        .iter()
        .filter(|&&(w, _)| w > 0)
        .fold((0i128, 0i128), |(s, t), &(w, f)| {
            (s + i128::from(w) * i128::from(f), t + i128::from(w))
        });
    if weight == 0 {
        return empty;
    }
    to_i64(sum / weight)
}

/// S3: the coin-weighted fineness ratio (bonus left out) of the circulating coins; 1000 with none.
pub fn quality(rows: &[(i64, i64)]) -> i64 {
    weighted(rows, 1000)
}

/// H5: a row's value over the continent's quality, never under 1000.
pub fn premium(value: i64, quality: i64) -> i64 {
    to_i64(i128::from(value) * 1000 / i128::from(quality.max(1))).max(1000)
}

/// H5: the price of `coins` at the money changer, whole coins and always in the bank's favour: what
/// a buyer pays is rounded up. `markup` is what the bank adds, permille.
pub fn hoard_cost(coins: i64, premium: i64, markup: i64) -> i64 {
    let price = i128::from(coins) * i128::from(premium) * i128::from(1000 + markup);
    to_i64((price + 999_999) / 1_000_000)
}

/// H5: what a seller is offered before the fee, rounded down.
pub fn hoard_offer(coins: i64, premium: i64) -> i64 {
    to_i64(i128::from(coins) * i128::from(premium) / 1000)
}

/// H5: the fee on a price, rounded up.
pub fn hoard_fee(price: i64, fee_permille: i64) -> i64 {
    to_i64((i128::from(price) * i128::from(fee_permille) + 999) / 1000)
}

/// S3b: the coin-weighted coin credibility of the issuers, at most 1000; 1000 with no coins.
pub fn trust(rows: &[(i64, i64)]) -> i64 {
    weighted(rows, 1000).min(1000)
}

/// D1: enough deficit years in a row, and debt at nine tenths of its limit or, where the state
/// cannot borrow whatever its debt, a deep deficit last year.
pub fn should_debase(
    deficit_years: i32,
    debt_ratio: i64,
    cannot_borrow: bool,
    last_year_deep: bool,
    need_years: i32,
) -> bool {
    deficit_years >= need_years && (debt_ratio >= 900 || (cannot_borrow && last_year_deep))
}

/// D1a: in an emergency one deficit year is enough, but only without the metal for a week's bill;
/// `cannot_borrow` stands in for the debt.
pub fn should_debase_in_emergency(
    deficit_years: i32,
    debt_ratio: i64,
    cannot_borrow: bool,
    bullion_value: i64,
    weekly_bill: i64,
    need_debt: i64,
) -> bool {
    deficit_years >= 1 && (debt_ratio >= need_debt || cannot_borrow) && bullion_value < weekly_bill
}

/// D3: the pieces that calling `coins` in at the old fineness and striking them at the new adds.
pub fn extra_pieces(coins: i64, old_fineness: i32, new_fineness: i32) -> i64 {
    to_i64(rescale(coins, old_fineness, new_fineness) - i128::from(coins))
}

/// D2: the worth of metal at par that a share of the room may spend.
pub fn metal_budget(share: i64, fineness: i32, standard: i32) -> i64 {
    to_i64(rescale(share, fineness, standard))
}

/// D2: the coins of `fineness` that metal worth `metal_value` at par backs.
pub fn coins_for_metal(metal_value: i64, fineness: i32, standard: i32) -> i64 {
    to_i64(rescale(metal_value, standard, fineness))
}

/// R2: the metal, in coin value at par, that lifts `coins` of `fineness` to the standard.
pub fn metal_needed(coins: i64, fineness: i32, standard: i32) -> i64 {
    let (lacking, standard) = (i128::from(standard - fineness), i128::from(standard.max(1)));
    to_i64((i128::from(coins) * lacking + standard - 1) / standard)
}

/// R3: the coins of `fineness` that metal worth `metal_value` at par lifts to the standard.
pub fn coins_covered(metal_value: i64, fineness: i32, standard: i32) -> i64 {
    to_i64(rescale(metal_value, standard, standard - fineness))
}

/// coins × times ÷ by, rounded down once.
fn rescale(coins: i64, times: i32, by: i32) -> i128 {
    i128::from(coins) * i128::from(times) / i128::from(by.max(1))
}
