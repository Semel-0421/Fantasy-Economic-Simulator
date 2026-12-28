//! Research houses, rights and quality (era change R4 to R16).
//! Every value is [Draft] until the balancing pass; the user set `right_years` for now.

use super::reader::whole_number_rules;

whole_number_rules! {
    ResearchRules, "research";
    /// What a house gives a week and level, and the coins it costs. 0 points: no research.
    points_a_week: i64 = 100, 0..=COINS;
    pay_a_week: i64 = 20_000, 1..=COINS;
    /// Points on top for a project carried to its end, by the years chosen for it.
    extra_1y_permille: i64 = 0, 0..=10_000;
    extra_2y_permille: i64 = 50, 0..=10_000;
    extra_4y_permille: i64 = 150, 0..=10_000;
    extra_8y_permille: i64 = 300, 0..=10_000;
    /// Unpaid weeks in a row that end a project.
    break_off_weeks: i32 = 13, 1..;
    /// Years without a project after which an owner closes its house.
    idle_years: i32 = 2, 0..=1000;
    houses_an_owner: i32 = 2, 0..;
    /// Years in which an owner expects a whole trade to take up a method.
    adoption_years: i32 = 15, 1..=1000;
    /// What a project must bring for its cost.
    least_return_permille: i64 = 2000, 0..=1_000_000;
    right_years: i32 = 5, 1..=1000;
    royalty_permille: i64 = 50, 0..=1000;
    /// The part of the points that makes a giver free of the royalty.
    free_share_permille: i64 = 100, 0..=1000;
    /// What a nation that is behind gets of a node's points each year once a right has ended.
    gift_permille: i64 = 100, 0..=1000;
    /// The fee for a use abroad, of what the node costs.
    entry_fee_permille: i64 = 100, 0..=1000;
    /// Points for one step of quality, and the output a step makes one grade higher.
    quality_points: i64 = 25_000, 1..=COINS;
    quality_step_permille: i64 = 100, 0..=1000;
    /// The part of its reserve above target that a state gives in a year.
    state_share_permille: i64 = 100, 0..=1000;
    /// The most work a state pays for, in houses.
    state_houses: i32 = 3, 0..;
}

/// The most points or coins a key may hold: products stay far inside i128.
const COINS: i64 = 1 << 40;
