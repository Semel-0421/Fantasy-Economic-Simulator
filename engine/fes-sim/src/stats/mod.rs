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
pub mod macro_accounts;
#[cfg(test)]
mod macro_accounts_tests;
pub mod merchant_exits;
#[cfg(test)]
mod moments_tests;
pub mod news;
pub mod news_access;
pub mod office;
pub mod prices;
pub mod production_accounts;
#[cfg(test)]
mod rates_tests;
pub mod regional;
pub mod series;
#[cfg(test)]
mod series_tests;
pub mod statement_history;
pub mod visibility;
#[cfg(test)]
mod visibility_tests;

pub use account::{Account, MoneyClass, Sector};
pub use aggregate::fold_quarter;
mod save;
pub(crate) use journal::{
    distribute_proceeds_as, distribute_sale_proceeds, hold_opening_buyer_cash, pay_from_proceeds,
    refund_opening_buyer_cash, refund_opening_cash, release_contract_cash, release_order_cash,
    relocation_transfer, reserve_contract_cash, reserve_opening_cash, reserve_order_cash,
    set_facility_group, set_facility_title,
};
pub use journal::{
    record_goods, transfer, Accrual, ForeignFlow, GoodsRecord, Journal, PlayerSaleCost, Record,
    TransferKind,
};
pub(crate) use journal::{transfer_from_buffer, transfer_to_buffer, Lane, TitleChange, WeekStart};
#[cfg(feature = "testing")]
pub(crate) use save::{apply_journal_observations, JournalCursor};
#[cfg(feature = "probe")]
pub(crate) use save::{census, probe_section_parts};
pub(crate) use save::{load_section, save_section, StatsRollback};
pub(crate) use save::{read_account_code, read_kind_code, write_account_code, write_kind_code};
pub use save::{transfer_kinds, JournalArchive, JournalPeriod};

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
pub(crate) use cash_tables::is_financing;

pub(crate) use statement_history::record_company_founding;
#[cfg(test)]
mod founding_tests;

#[cfg(test)]
mod wholesale_consumption_tests;

/// Journal lane lengths for the turn probe (feature `probe`).
#[cfg(feature = "probe")]
pub(crate) fn probe_lanes(journal: &Journal) -> [(crate::probe::Counter, usize); 6] {
    use crate::probe::Counter;
    [
        (Counter::JournalRecords, journal.records.len()),
        (Counter::JournalGoods, journal.goods.len()),
        (Counter::JournalAccruals, journal.accruals.len()),
        (Counter::JournalForeign, journal.foreign.len()),
        (Counter::JournalRateSpans, journal.rate_spans.len()),
        (Counter::JournalOwnership, journal.ownership.len()),
    ]
}
