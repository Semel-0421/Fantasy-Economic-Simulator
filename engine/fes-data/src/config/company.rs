//! Companies founded by merchants, houses and families (design of 2026-12-30, section 12).
//! Every value is [Draft] until the balancing pass.

use super::reader::whole_number_rules;

whole_number_rules! {
    CompanyRules, "company";
    /// The most who found together.
    members_max: i64 = 5, 2..;
    /// The least a purse may put in.
    least_stake: i64 = 50_000, 1..;
    /// What a merchant keeps back of its own capital, of the capital it would start with.
    merchant_keep_permille: i64 = 1000, 0..;
    /// How long the estate of a bankrupt merchant holds a stake.
    estate_years: i64 = 10, 1..=1000;
    /// The part of the shares that the founders of a joint-stock company take.
    founders_part_permille: i64 = 300, 1..=1000;
    /// The shares a joint-stock company starts with.
    shares: i64 = 1000, 1..;
    /// How long a stopped company waits for buyers.
    sale_years: i64 = 3, 1..=1000;
    /// The part of the stakes with unlimited liability from which on a company borrows as if all
    /// answered.
    unlimited_part_permille: i64 = 250, 0..=1000;
}
