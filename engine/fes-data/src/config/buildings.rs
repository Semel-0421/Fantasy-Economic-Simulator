//! What temples, walls and the other buildings do, and how a work is built (building race design
//! 8.9). Every value is [Draft] until the balancing pass.

use super::reader::whole_number_rules;

whole_number_rules! {
    BuildingRules;
    /// Taken off the discontent of its place by each level of a temple.
    temple_calm_permille: i64 = 100, 0..=1000, "temple.calm_permille";
    /// The most the top fifth puts into the chest in a week, of what it holds.
    temple_gift_permille: i64 = 5, 0..=1000, "temple.gift_permille";
    /// Weeks of the poor's necessities that the chest of one level holds.
    temple_chest_weeks: i64 = 4, 1.., "temple.chest_weeks";
    /// The most of its chest that goes into one order.
    temple_order_permille: i64 = 500, 0..=1000, "temple.order_permille";
    /// The part of the tax lost to discontent that a level of wall keeps.
    wall_keep_permille: i64 = 250, 0..=1000, "wall.keep_permille";
    wall_burden: i64 = 125, 0..=1000, "wall.burden";
    checkpoint_burden: i64 = 125, 0..=1000, "checkpoint.burden";
    /// Taken off the danger on the tiles it watches.
    checkpoint_safety_permille: i64 = 250, 0..=1000, "checkpoint.safety_permille";
    /// In one territory.
    checkpoint_max: i64 = 4, 0.., "checkpoint.max";
    /// How many times the size of a house's castle and villa a king's are.
    building_royal_scale: i64 = 4, 1.., "building.royal_scale";
    /// Of its price, a year.
    building_upkeep_permille: i64 = 20, 0..=1000, "building.upkeep_permille";
    /// The part of a price that is material; the rest is wages.
    site_material_permille: i64 = 500, 0..=1000, "site.material_permille";
    /// The dearest a site buys, haul with it, of the base price.
    site_price_cap_permille: i64 = 1500, 1000.., "site.price_cap_permille";
    /// Weeks without progress after which a work is given up.
    site_idle_weeks: i64 = 52, 1.., "site.idle_weeks";
}
