//! The cash transfer journal and its account identities.
mod account;
pub mod aggregate;
pub(crate) mod bond_evidence;
mod cash_tables;
pub mod disclosure;
pub(crate) mod facility_basis;
mod journal;
pub mod losses;
pub mod office;
pub mod prices;
pub mod production_accounts;
pub mod regional;
pub mod statement_history;
pub mod visibility;
#[cfg(test)]
mod visibility_tests;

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
pub(crate) mod journal_tests;

#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod write_guard_tests;

#[cfg(test)]
mod aggregate_tests;
#[cfg(test)]
mod office_tests;
pub(crate) use aggregate::finish_turn;

pub(crate) use statement_history::record_company_founding;
#[cfg(test)]
mod founding_tests;
