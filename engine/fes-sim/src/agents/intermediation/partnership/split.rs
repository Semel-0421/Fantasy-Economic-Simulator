//! The one way an amount is divided by weights.

/// Floors each part, then gives the coins left to the largest remainders, in order for ties.
/// Equal weights when all are 0.
pub(crate) fn split(amount: i64, weights: &[i64]) -> Vec<i64> {
    debug_assert!(amount >= 0 && weights.iter().all(|&weight| weight >= 0));
    if weights.is_empty() {
        return Vec::new();
    }
    let equal = weights.iter().all(|&weight| weight == 0);
    let weight = |at: usize| if equal { 1 } else { i128::from(weights[at]) };
    let total: i128 = (0..weights.len()).map(weight).sum();
    let scaled = |at| i128::from(amount) * weight(at);
    let mut parts: Vec<i64> = (0..weights.len())
        .map(|at| (scaled(at) / total) as i64)
        .collect();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&at| std::cmp::Reverse(scaled(at) % total));
    let left = amount - parts.iter().sum::<i64>();
    for &at in &order[..left as usize] {
        parts[at] += 1;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_split_adds_up_and_favours_the_largest_remainder() {
        assert_eq!(split(60, &[300, 100]), [45, 15]);
        assert_eq!(split(100, &[1, 1, 1]), [34, 33, 33]);
        assert_eq!(split(100, &[1, 5, 1]), [14, 72, 14]);
        assert_eq!(split(5, &[0, 0]), [3, 2]);
        assert!(split(5, &[]).is_empty());
    }

    #[test]
    fn the_split_is_exact_for_the_largest_amounts() {
        let parts = split(i64::MAX, &[i64::MAX, i64::MAX - 1, 1]);
        let total: i128 = parts.iter().map(|&part| i128::from(part)).sum();
        assert_eq!(total, i128::from(i64::MAX));
    }
}
