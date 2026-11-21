//! Storage loss of unsold raw stock (stock-decay plan): the share of a cell's stock above its
//! cover that is gone after a price step. Integer math, no RNG, no coins.

/// Units lost: `min(excess, excess * permille * elapsed_turns / 1000)`, where `excess` is the stock
/// above `weekly_demand * cover_weeks`. Stock at or below cover, or a rate of 0, loses nothing.
pub fn decay_loss(
    stock: i64,
    weekly_demand: i64,
    cover_weeks: i64,
    permille: i64,
    elapsed_turns: i64,
) -> i64 {
    if permille <= 0 {
        return 0;
    }
    let excess = (stock - weekly_demand * cover_weeks).max(0);
    excess.min(excess * permille * elapsed_turns.max(0) / 1000)
}
