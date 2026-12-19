//! The shares of a private bank and the policy its controlling owner sets (Plan 4a Task 10).
use crate::context::SimContext;

/// What the holder of more than half of a bank's shares decides, in permille.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankPolicy {
    pub term_margin_permille: i32,
    pub loan_rate_offset_permille: i32,
    pub dividend_permille: i32,
    pub invest_share_permille: i32,
}

/// Pays dividends and changes the number of shares. Task 10 writes it.
pub(super) fn step(_ctx: &mut SimContext) {}
