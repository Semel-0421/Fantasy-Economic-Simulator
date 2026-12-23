//! The partners of a trading company or a carrier: stakes, working accounts and their figures
//! (merchant exits, part E).
pub(crate) mod assets;
pub(crate) mod call;
pub(crate) mod closing;
pub(crate) mod desk;
pub(crate) mod entry;
pub(crate) mod figures;
pub(crate) mod leaving;
pub(crate) mod marks;
#[cfg(test)]
mod property_tests;
pub(crate) mod purse;
pub(crate) mod quarter;
mod records;
#[cfg(test)]
pub(crate) mod rig;
pub(crate) mod split;
pub(crate) mod week;

pub use records::*;

#[cfg(test)]
mod tests;
