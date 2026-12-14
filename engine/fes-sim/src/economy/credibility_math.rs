//! Pure rules of coin credibility and fiscal credit (Plan 4c, spec V2-V5). Integer math only; no world state.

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

/// Coin credibility base after a year (spec V2): minus `fall` after a debasement (not below `floor`),
/// else plus `rise` (not above 1000). A base already under the floor is never raised by a debasement.
pub fn step_coin_base(base: i64, debased: bool, rise: i64, fall: i64, floor: i64) -> i64 {
    if debased {
        (base - fall).max(floor.min(base))
    } else {
        (base + rise).min(1000)
    }
}

/// Fiscal credit only (V3): moves toward the target, capped by `rise` going up and `fall` going down.
pub fn step_base(base: i64, target: i64, rise: i64, fall: i64) -> i64 {
    if target > base {
        (base + rise).min(target)
    } else {
        (base - fall).max(target)
    }
}

/// Spread in permille of the yearly rate: (1000 - fiscal).max(0) x spread / 1000.
pub fn bond_spread(fiscal: i64, spread: i64) -> i64 {
    (1000 - fiscal).max(0) * spread / 1000
}

/// V5: the weekly spread on a bond's face, face x spread / 52_000, multiplied in i128 and rounded down once.
pub fn weekly_spread(face: i64, spread: i64) -> i64 {
    (i128::from(face) * i128::from(spread) / 52_000) as i64
}
