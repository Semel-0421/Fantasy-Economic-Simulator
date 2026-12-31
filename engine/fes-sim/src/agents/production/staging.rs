//! Test set-up (Plan 4m): finished outputs a test gives a facility in place of its recipe's.
use std::collections::BTreeMap;

/// Added to the services by a test; the production job reads it. (good, units) lists.
#[derive(Debug, Default)]
pub struct StagedOutputs {
    /// By (facility, turn).
    pub weeks: BTreeMap<(usize, i32), Vec<(i32, i64)>>,
    /// By facility, for every turn without a list of its own.
    pub every_week: BTreeMap<usize, Vec<(i32, i64)>>,
    /// By facility, other batches that could still fall when the room check runs.
    pub possible: BTreeMap<usize, Vec<Vec<(i32, i64)>>>,
}

impl StagedOutputs {
    pub(crate) fn of(&self, facility: usize, turn: i32) -> Option<&[(i32, i64)]> {
        let own = self.weeks.get(&(facility, turn));
        own.or_else(|| self.every_week.get(&facility))
            .map(Vec::as_slice)
    }
}
