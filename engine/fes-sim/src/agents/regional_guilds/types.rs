//! The two types of a craft guild (regional guilds design 8.1, CG6): an open one leaves an order to
//! all at once, a closed one lets its members come first.
use super::books::GuildBooks;
use crate::agents::dispositions::Dispositions;
use crate::agents::groups::GroupTable;
use crate::agents::requests::{NewRequest, Poster};
use crate::agents::FacilityTable;
use crate::context::Services;
use crate::world::WorldState;
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;

/// Styles of a craft guild.
pub const OPEN: u8 = 0;
pub const CLOSED: u8 = 1;

/// The last week in which only members take an order made in the week `posted`; 0: open to all.
pub fn members_until(
    style: Option<u8>,
    right_off: bool,
    necessity: bool,
    posted: i32,
    weeks: i32,
) -> i32 {
    let first = style == Some(CLOSED) && !right_off && !necessity && weeks > 0;
    if first {
        posted.saturating_add(weeks)
    } else {
        0
    }
}

/// The lowest grade a guild puts its seal on.
pub fn seals_from(style: Option<u8>) -> QualityGrade {
    if style == Some(CLOSED) {
        QualityGrade::Best
    } else {
        QualityGrade::High
    }
}

/// The style of a craft guild; `None` for any other group and for one without a style.
pub fn craft_style(world: &WorldState, guild: i32) -> Option<u8> {
    let groups = world.try_get::<GroupTable>()?;
    let craft = guild >= 0 && groups.is_craft_guild(guild as usize);
    let types = world.try_get::<Dispositions>().filter(|_| craft)?;
    types.style(guild)
}

/// Whether an order serves a necessity: its good is one, or its poster is a workshop whose present
/// recipe makes one. The chain is not followed further down.
fn serves_necessity(world: &WorldState, db: &GameDatabase, new: &NewRequest) -> bool {
    let is_necessity = |good: i32| db.goods[good as usize].traits.is_necessity;
    let makes_one = |f: i32| {
        let recipe = world.get::<FacilityTable>().recipe_of(db, f as usize);
        recipe.outputs.iter().any(|line| is_necessity(line.good.0))
    };
    is_necessity(new.good) || matches!(new.poster, Poster::Facility(f) if makes_one(f))
}

/// `members_until` for a new order that `guild` receives.
pub(crate) fn first_right(
    world: &WorldState,
    services: &Services,
    guild: i32,
    new: &NewRequest,
) -> i32 {
    let db = &services.database;
    let books = world.try_get::<GuildBooks>();
    let off = books.and_then(|books| books.right_off.get(guild as usize));
    members_until(
        craft_style(world, guild),
        off.copied().unwrap_or(false),
        serves_necessity(world, db, new),
        new.posted,
        db.config.regional.guild_first_right_weeks as i32,
    )
}

/// Whether a closed guild gives its first right up for a year: more than half of the orders that
/// ended ran out.
pub(super) fn gives_up(ended: i32, ran_out: i32) -> bool {
    i64::from(ran_out) * 2 > i64::from(ended)
}
