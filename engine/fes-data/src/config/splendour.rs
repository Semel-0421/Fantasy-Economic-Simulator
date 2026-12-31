//! How fine goods and treasure add up to splendour, and how far rivals and voice follow it
//! (splendour design 8.8). Every value is [Draft] until the balancing pass.

use super::reader::whole_number_rules;

whole_number_rules! {
    SplendourRules, "splendour";
    /// Of what is used up, one part in so many fades a week.
    used_weeks: i64 = 52, 1..;
    /// Of what lasts, one part in so many wears a week.
    lasting_weeks: i64 = 208, 1..;
    /// The part of its worth for which treasure counts.
    treasure_permille: i64 = 250, 0..=1000;
    /// What a good with a protected name counts, of the same good without one.
    named_permille: i64 = 1500, 1000..;
    /// How far a rival's figure speeds up spending, at full zeal and equal figures.
    race_permille: i64 = 1000, 0..=1000;
    /// The weeks of its costs that a firm's owner leaves in it.
    owner_keep_weeks: i64 = 52, 1..;
    /// The part of the coins beyond them that an owner spends in a quarter.
    owner_permille: i64 = 50, 0..=1000;
    /// What the holders of splendour have to say, of all other influence in the nation.
    voice_permille: i64 = 300, 0..=1000;
}
