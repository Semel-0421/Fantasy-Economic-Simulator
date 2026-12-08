//! The cash transfer journal and its account identities.
mod account;
mod journal;

pub use account::{Account, Sector};
pub use journal::{
    record_goods, transfer, Accrual, ForeignFlow, GoodsRecord, Journal, Record, TransferKind,
};
pub(crate) use journal::{settle_international_payment, transfer_from_buffer, transfer_to_buffer};

#[cfg(test)]
mod journal_tests;

#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod write_guard_tests;
