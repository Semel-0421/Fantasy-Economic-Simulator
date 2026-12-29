//! The two types of a craft guild (regional guilds design 8.1, CG6): an open one leaves an order to
//! all at once, a closed one lets its members come first.
use super::books::GuildBooks;
use crate::agents::dispositions::Dispositions;
use crate::agents::groups::GroupTable;
use crate::context::Services;
use crate::world::WorldState;
use fes_core::QualityGrade;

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

/// `members_until` for an order of `good` that `guild` receives.
pub(crate) fn first_right(
    world: &WorldState,
    services: &Services,
    (guild, good): (i32, i32),
    posted: i32,
) -> i32 {
    let db = &services.database;
    let books = world.try_get::<GuildBooks>();
    let off = books.and_then(|books| books.right_off.get(guild as usize));
    members_until(
        craft_style(world, guild),
        off.copied().unwrap_or(false),
        db.goods[good as usize].traits.is_necessity,
        posted,
        db.config.regional.guild_first_right_weeks as i32,
    )
}

/// Whether a closed guild gives its first right up for a year: more than half of the orders that
/// ended ran out.
pub(super) fn gives_up(ended: i32, ran_out: i32) -> bool {
    i64::from(ran_out) * 2 > i64::from(ended)
}
