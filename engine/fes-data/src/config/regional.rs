//! Guilds of the regions, their board, names, discontent and hedges (regional guilds design 8.11).
//! Every value is [Draft] until the balancing pass.

use super::reader::whole_number_rules;

whole_number_rules! {
    RegionalRules;
    /// The merchant guild's part of the coins a region's guilds start with.
    guild_merchant_start_permille: i64 = 300, 0..=1000, "guild.merchant_start_permille";
    /// Weeks until an entry of the board is read across the sea.
    board_sea_weeks: i64 = 4, 1..=52, "board.sea_weeks";
}
