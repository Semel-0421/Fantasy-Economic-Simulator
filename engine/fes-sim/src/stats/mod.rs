//! The cash transfer journal and its account identities.
mod account;
pub mod aggregate;
mod journal;

pub use account::{Account, Sector};
pub use aggregate::fold_quarter;
mod save;
pub(crate) use journal::set_facility_group;
pub use journal::{
    record_goods, transfer, Accrual, ForeignFlow, GoodsRecord, Journal, Record, TransferKind,
};
pub(crate) use journal::{settle_international_payment, transfer_from_buffer, transfer_to_buffer};
pub(crate) use save::{load_section, save_section};

#[cfg(test)]
mod journal_tests;

#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod write_guard_tests;

#[cfg(test)]
mod aggregate_tests;
pub(crate) use aggregate::finish_turn;
