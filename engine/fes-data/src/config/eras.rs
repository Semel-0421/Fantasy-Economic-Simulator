//! How workshops take up the methods of a new era (era change M5 to M7, P1, T1, X1 to X5).
//! Every value is [Draft] until the balancing pass.

use super::reader::whole_number_rules;

whole_number_rules! {
    EraRules, "era";
    /// Workshops of one place that may take up a newer method in 52 weeks.
    changes_per_place: i32 = 2, 0..;
    /// Years between two changes of one workshop.
    change_rest_years: i32 = 3, 0..=1000;
    /// The part of a trade that must have changed before a customary owner follows.
    customary_share_permille: i64 = 250, 0..=1000;
    /// Years in which a change must repay a thrifty owner.
    thrifty_payback_years: i32 = 2, 0..=1000;
    /// How far a good's cost figure moves each year toward the cost of the methods in use.
    figure_step_permille: i64 = 300, 0..=1000;
    figure_floor_permille: i64 = 100, 1..=1000;
    /// Years from the first nation in an era to the new basket of the price index.
    basket_years: i32 = 2, 0..=1000;
    /// Losing years in a row before a workshop may be left behind.
    left_loss_years: i32 = 3, 1..=1000;
    /// A market that can use less of what its makers can make leaves them behind.
    left_use_permille: i64 = 300, 0..=1000;
    /// Workshops left behind that close at one place in 52 weeks.
    closures_per_place: i32 = 1, 0..;
    /// Years a closed row rests before another workshop takes it.
    row_rest_years: i32 = 2, 2..=1000;
}
