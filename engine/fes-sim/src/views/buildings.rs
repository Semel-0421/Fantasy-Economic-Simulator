//! What is built, and what a house builds next (building race design 8.7).
use super::trails::{holder, MapWorkHolder};
use crate::agents::buildings::temple::chest_and_room;
use crate::agents::buildings::BuildingState;
use crate::agents::local_rule::lists::Choice;
use crate::agents::sites::{bill, rests};
use crate::context::SimContext;

pub use crate::agents::local_rule::lists::Why;
pub use crate::agents::sites::Rest;

/// A work under way that is paid week by week.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SiteView {
    /// As `MapWorkView.kind`.
    pub kind: u8,
    pub place: i32,
    pub holder: MapWorkHolder,
    /// Weeks of work done, and of the whole.
    pub steps: i32,
    pub weeks: i32,
    /// Base good and units still to come, on order or not.
    pub lacks: Vec<(i32, i32)>,
    pub rest: Rest,
}

/// The chest for the poor that a place has or shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChestView {
    pub coins: i64,
    /// What it holds at most.
    pub room: i64,
    /// Given to it, and paid by it, in this year.
    pub given: i64,
    pub paid: i64,
}

/// What a house begins once it has saved the price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NextWork {
    /// As `MapWorkView.kind`.
    pub kind: u8,
    pub saved: i64,
    pub price: i64,
    pub why: Why,
}

impl NextWork {
    pub(super) fn of(choice: &Choice, saved: i64) -> Self {
        Self {
            kind: choice.work.kind() as u8,
            saved,
            price: choice.price,
            why: choice.why,
        }
    }
}

/// Every open site, the oldest first.
pub fn sites(ctx: &SimContext) -> Vec<SiteView> {
    let rows = rests(ctx).into_iter().map(|(work, site, rest)| {
        let goods = bill(&ctx.services, work).goods.into_iter();
        let left = goods
            .zip(&site.got)
            .map(|((good, units), got)| (good, units - got));
        SiteView {
            kind: work.kind as u8,
            place: work.from,
            holder: holder(&ctx.services, work.holder),
            steps: site.steps,
            weeks: site.weeks,
            lacks: left.filter(|&(_, units)| units > 0).collect(),
            rest,
        }
    });
    rows.collect()
}

pub(super) fn chest(ctx: &SimContext, node: i32) -> Option<ChestView> {
    let world = &ctx.world;
    let (coins, room) = chest_and_room(world, &ctx.services.database.config, node)?;
    let (books, purse) = (
        world.get::<BuildingState>(),
        world.household_account_node(node),
    );
    Some(ChestView {
        coins,
        room,
        given: books.chest_given[purse as usize],
        paid: books.chest_paid[purse as usize],
    })
}
