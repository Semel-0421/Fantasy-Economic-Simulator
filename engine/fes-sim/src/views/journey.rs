//! The ways of a planned journey (tile territory, spec 7.4 and 7.11).
use crate::commands::journey::{PlannedWay, Planner};
use crate::commands::RejectReason;
use crate::world::Criterion;
use crate::SimContext;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct JourneyQuote {
    /// The cheapest, the fastest and the safest way; two of them can have the same tiles.
    pub ways: [PlannedWay; 3],
    pub recommended: Criterion,
}

/// What `PlannedJourney` with the same `order`, guards and insurance pays for each way. A way
/// that needs a missing licence is not among them; one that is not `insurable` is quoted without
/// insurance, and the order for it with insurance is refused.
pub fn journey_quote(
    ctx: &SimContext,
    destination: i32,
    order: [Criterion; 3],
    guards: bool,
    insurance: bool,
) -> Result<JourneyQuote, RejectReason> {
    let planner = Planner::new(ctx, destination, order, guards, insurance)?;
    let ways = [
        planner.way(Criterion::Cost)?,
        planner.way(Criterion::Time)?,
        planner.way(Criterion::Safety)?,
    ];
    let recommended = planner.recommended(&ways);
    Ok(JourneyQuote { ways, recommended })
}
