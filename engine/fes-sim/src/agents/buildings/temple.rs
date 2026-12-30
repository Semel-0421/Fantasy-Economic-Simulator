//! What a temple does for its place (building race design BK2).

/// The figure the causes push to, with so much of it taken off by each whole level.
pub fn calmed(target: i32, strength: i64, calm_permille: i64) -> i32 {
    const WHOLE: i64 = 1_000_000;
    let left = (WHOLE - calm_permille * strength).max(0);
    (i64::from(target) * left / WHOLE) as i32
}
