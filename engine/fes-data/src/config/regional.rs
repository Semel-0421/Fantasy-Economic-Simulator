//! Guilds of the regions, their board, names, discontent and hedges (regional guilds design 8.11).
//! Every value is [Draft] until the balancing pass.

use super::reader::whole_number_rules;

whole_number_rules! {
    RegionalRules;
    /// The merchant guild's part of the coins a region's guilds start with.
    guild_merchant_start_permille: i64 = 300, 0..=1000, "guild.merchant_start_permille";
    /// What a craft guild takes of a member's sales of a year.
    guild_dues_permille: i64 = 2, 0..=1000, "guild.dues_permille";
    /// Weeks the members of a closed craft guild come first on an order.
    guild_first_right_weeks: i64 = 3, 0..=52, "guild.first_right_weeks";
    /// What part of a year's output of the better grades must leave its region to earn a name.
    name_export_permille: i64 = 200, 1..=1000, "name.export_permille";
    /// Names a region may hold at once.
    name_per_region: i64 = 2, 0..=100, "name.per_region";
    /// What a guild pays its nation for a new name.
    name_charter_fee: i64 = 0, 0..=1_000_000_000, "name.charter_fee";
    /// What the maker gets of the shelf price of its sealed goods when they leave the region.
    name_maker_permille: i64 = 100, 0..=1000, "name.maker_permille";
    /// What strangers to its region want of a name, on top of their ordinary wish for the good.
    name_want_permille: i64 = 100, 0..=1000, "name.want_permille";
    /// How many weeks of that wish on the shelf take the premium away.
    name_cover_weeks: i64 = 4, 1..=52, "name.cover_weeks";
    /// The highest premium on a name of an open guild and of a closed one.
    name_premium_open_permille: i64 = 150, 0..=1000, "name.premium_open_permille";
    name_premium_closed_permille: i64 = 300, 0..=1000, "name.premium_closed_permille";
    /// Weeks until an entry of the board is read across the sea.
    board_sea_weeks: i64 = 4, 1..=52, "board.sea_weeks";
    /// Orders a place may have open; the last one is kept for a necessity.
    order_max_open: i64 = 4, 1..=100, "order.max_open";
    /// What households lay into orders of the coins they hold beyond one week's wants.
    order_purse_permille: i64 = 500, 0..=1000, "order.purse_permille";
    /// How much of the figure of discontent is want, burden and lack of work.
    discontent_want_permille: i64 = 500, 0..=1000, "discontent.want_permille";
    discontent_burden_permille: i64 = 200, 0..=1000, "discontent.burden_permille";
    discontent_work_permille: i64 = 300, 0..=1000, "discontent.work_permille";
    /// The burden of a step of the lord's toll and of the nation's above the customary one.
    discontent_lord_step: i64 = 250, 0..=1000, "discontent.lord_step";
    discontent_nation_step: i64 = 100, 0..=1000, "discontent.nation_step";
    /// What a step of relief takes off the figure.
    discontent_relief_step: i64 = 100, 0..=1000, "discontent.relief_step";
    /// The part of the taxes that stays uncollected at a figure of 1,000.
    discontent_cut_permille: i64 = 500, 0..=1000, "discontent.cut_permille";
    /// The figure above which an improver answers.
    discontent_answer_permille: i64 = 300, 0..=1000, "discontent.answer_permille";
    /// How fast bound people become free where the figure is 0 and where it is 1,000.
    migration_pace_least_permille: i64 = 500, 0..=10_000, "migration.pace_least_permille";
    migration_pace_most_permille: i64 = 2000, 0..=10_000, "migration.pace_most_permille";
    /// How many times the swings of a trip's weeks a price is feared to fall, and the most.
    hedge_swing_factor: i64 = 2, 0..=1000, "merchants.hedge_swing_factor";
    hedge_chance_max_permille: i64 = 500, 0..=1000, "merchants.hedge_chance_max_permille";
}
