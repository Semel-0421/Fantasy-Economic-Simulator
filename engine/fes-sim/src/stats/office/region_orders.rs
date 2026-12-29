//! What became of a year's orders, published once a year for each region (regional guilds design
//! 8.3, RB8).
use crate::agents::groups::{GroupTable, KIND_GUILD};
use crate::agents::requests::tally::{GuildOrders, FILLED, LEFT, ORDERED};
use std::collections::BTreeMap;

/// Units the guilds of a region received orders for in a year, and what of these was filled and
/// what was left open. An order still open at the year's end counts as filled or left in the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionOrders {
    pub region: i32,
    pub ordered: i64,
    pub filled: i64,
    pub left: i64,
}

/// One row for each region that has a guild, by region; `year` names the guilds of its rows.
pub(crate) fn by_region(
    groups: &GroupTable,
    year: impl Iterator<Item = (usize, GuildOrders)>,
) -> Vec<RegionOrders> {
    let guilds = (0..groups.count()).filter(|&g| groups.kind[g] == KIND_GUILD);
    let mut regions: BTreeMap<i32, GuildOrders> = guilds
        .map(|g| (groups.node[g], GuildOrders::default()))
        .collect();
    for (guild, orders) in year {
        regions.entry(groups.node[guild]).or_default().add(&orders);
    }
    let row = |(region, orders): (i32, GuildOrders)| RegionOrders {
        region,
        ordered: orders.units[ORDERED],
        filled: orders.units[FILLED],
        left: orders.units[LEFT],
    };
    regions.into_iter().map(row).collect()
}
