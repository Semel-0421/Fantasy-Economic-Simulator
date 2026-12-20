//! What the player sees of the private banks (Plan 4a Task 11 fills it). Rates are `Fx`; every
//! amount is in coins.
use crate::agents::private_banks::BankPolicy;
use fes_core::Fx;

/// The banks of the node the player is at, then every private bank, by nation, postal before trade.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PrivateBanksView {
    pub here: BankHere,
    pub banks: Vec<BankView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankHere {
    pub node: i32,
    /// -1 where the node belongs to no nation; then every field below is false, 0, -1 or empty.
    pub nation: i32,
    pub national_branch: bool,
    /// The player has a company.
    pub national_open: bool,
    /// The player's custody deposit in this nation.
    pub custody: i64,
    pub policy_rate: Fx,
    /// The most the player's company can borrow as a policy loan now.
    pub policy_room: i64,
    /// Group ids of this nation's two banks.
    pub postal: i32,
    pub trade: i32,
    pub postal_branch: bool,
    pub trade_branch: bool,
    pub post_office: bool,
    pub main_bank: i32,
    /// The bank whose deposit can pay for goods here, -1 when none.
    pub pay_bank: i32,
    pub order_fee_permille: i32,
    /// Nodes a money order can be sent to from here; empty without a post office.
    pub order_destinations: Vec<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankView {
    /// Group id.
    pub bank: i32,
    pub kind: u8,
    pub nation: i32,
    /// A `LenderId`.
    pub lender: i32,
    pub capital: i64,
    pub book_capital: i64,
    pub share_price: Fx,
    pub shares_outstanding: i64,
    /// The latest `ShareChange` this year, 0 for none.
    pub share_event: u8,
    /// (holder, shares).
    pub holders: Vec<(i32, i64)>,
    /// The last quarter's dividend, all holders together.
    pub last_dividend: i64,
    /// The most shares the player may hold.
    pub share_cap: i64,
    pub loan_rate: Fx,
    pub lendable: i64,
    pub loans_out: i64,
    /// 0 lending, 1 stopped by a credit crunch, 2 stopped under its capital floor.
    pub lending: u8,
    pub under_floor_weeks: i32,
    /// The most the player can borrow here now.
    pub loan_room: i64,
    pub demand_deposits: i64,
    /// (weeks, advertised rate) of each time deposit on offer.
    pub terms: Vec<(i32, Fx)>,
    /// Of all its time deposits, the share now out on loan.
    pub term_lent_permille: i32,
    /// (matures, idle, lent).
    pub buckets: Vec<(i32, i64, i64)>,
    pub fund_value: i64,
    pub fund_units: i64,
    pub unit_value: Fx,
    pub fund_fee_permille: i32,
    pub guarantee_reserve: i64,
    pub guaranteed_face: i64,
    pub policy: BankPolicy,
    pub policy_min: BankPolicy,
    pub policy_max: BankPolicy,
    pub player: PlayerAtBank,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerAtBank {
    pub deposit: i64,
    /// (matures, principal).
    pub term_deposits: Vec<(i32, i64)>,
    pub units: i64,
    pub units_value: i64,
    pub shares: i64,
    /// New shares the player may still take up, and their price; 0 when none.
    pub right: i64,
    pub right_price: Fx,
    /// The player's part of the last quarter's dividend.
    pub last_dividend: i64,
    /// (to_node, amount) of the money orders waiting to be collected; postal bank only.
    pub orders: Vec<(i32, i64)>,
}
