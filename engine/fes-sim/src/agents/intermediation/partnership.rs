//! The partners of a trading company or a carrier: stakes, working accounts and their figures
//! (merchant exits, part E).
pub(crate) mod assets;
pub(crate) mod call;
pub(crate) mod entry;
pub(crate) mod figures;
pub(crate) mod purse;
mod records;
#[cfg(test)]
pub(crate) mod rig;
pub(crate) mod split;

pub use records::*;

#[cfg(test)]
mod tests;
