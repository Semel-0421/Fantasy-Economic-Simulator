//! What a city's walls keep of its tax, and how they and the checkpoints around it press on its
//! people (building race design BK1 and BK3).
use super::{strength, BuildingState};
use crate::world::{NodeTable, TileWorks, WorkKind, WorldState};
use fes_core::WorldLevel;
use fes_data::config::BuildingRules;

/// The part of the tax lost to discontent that walls of this strength keep.
pub fn kept_permille(strength: i64, rules: &BuildingRules) -> i64 {
    (rules.wall_keep_permille * strength / 1000).min(1000)
}

pub(crate) fn kept_at(world: &WorldState, rules: &BuildingRules, place: i32) -> i64 {
    let works = world.try_get::<TileWorks>();
    works.map_or(0, |works| {
        kept_permille(strength(works, place, WorkKind::Wall), rules)
    })
}

/// Counts what a tax raised at a place brought the treasury and the house there: what the next wall
/// is weighed by.
pub(crate) fn count_tax(world: &mut WorldState, place: i32, to_state: i64, to_house: i64) {
    if let Some(state) = world.try_get_mut::<BuildingState>() {
        state.state_tax_year[place as usize] += to_state;
        state.house_tax_year[place as usize] += to_house;
    }
}

/// A checkpoint presses on every city of its territory as long as it stands, half a wall half as
/// much as a whole one.
pub(crate) fn burden(
    world: &WorldState,
    nodes: &NodeTable,
    rules: &BuildingRules,
    place: i32,
) -> i64 {
    let works = world.try_get::<TileWorks>();
    let Some(works) = works.filter(|_| nodes.level_of(place) == WorldLevel::City) else {
        return 0;
    };
    let territory = |place| nodes.ancestor_at(place, WorldLevel::Region);
    let own = territory(place);
    let posts = works.iter().filter(|work| {
        work.finished && work.kind == WorkKind::Checkpoint && territory(work.from) == own
    });
    rules.wall_burden * strength(works, place, WorkKind::Wall) / 1000
        + rules.checkpoint_burden * posts.count() as i64
}
