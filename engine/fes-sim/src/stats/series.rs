//! History the statistics office keeps beside its other evidence: saved in the statistics section,
//! outside the world hash, and read by no agent (the published figures are the way out).
use crate::world::WorldState;

pub mod period;
pub use period::{PeriodRows, PeriodSeries};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsSeries {}

impl StatsSeries {
    pub(crate) fn valid_for(&self, _world: &WorldState) -> bool {
        true
    }
}
