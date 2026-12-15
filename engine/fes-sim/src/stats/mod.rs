//! The cash transfer journal and its account identities.
mod account;
pub mod aggregate;
pub(crate) mod bond_evidence;
mod cash_tables;
pub mod disclosure;
pub(crate) mod facility_basis;
pub mod fraud;
pub mod inventory;
mod journal;
pub use journal::PlayerConsignmentSettled;
pub mod freight;
pub mod losses;
pub mod news;
pub mod news_access;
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
pub(crate) use journal::{
    distribute_sale_proceeds, hold_opening_buyer_cash, refund_opening_buyer_cash,
    refund_opening_cash, release_contract_cash, release_order_cash, relocation_transfer,
    reserve_contract_cash, reserve_opening_cash, reserve_order_cash, set_facility_group,
};
pub use journal::{
    record_goods, transfer, Accrual, ForeignFlow, GoodsRecord, Journal, PlayerSaleCost, Record,
    TransferKind,
};
pub(crate) use journal::{transfer_from_buffer, transfer_to_buffer};
#[cfg(feature = "testing")]
pub(crate) use save::{apply_journal_observations, JournalCursor};
pub(crate) use save::{load_section, save_section};
pub use save::{JournalArchive, JournalPeriod};

#[cfg(test)]
pub(crate) mod journal_tests;

#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod collateral_quarter_tests;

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

#[cfg(test)]
mod wholesale_consumption_tests;
