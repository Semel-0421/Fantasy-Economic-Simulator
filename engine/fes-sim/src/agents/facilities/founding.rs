//! The one way a workshop comes into a world in play or turns to another type: whoever founds it,
//! its region has the craft guild of its trade from this step on (regional guilds design, CG1).
use super::{FacilityTable, NewFacility};
use crate::agents::regional_guilds::found_craft_guild;
use crate::context::Services;
use crate::world::WorldState;

/// Returns the new row.
pub fn found(world: &mut WorldState, services: &Services, new: NewFacility) -> usize {
    let f = world.get_mut::<FacilityTable>().push(new);
    found_craft_guild(world, services, f);
    f
}

/// Workshop `f` becomes a new one of another type, for this method.
pub fn change_use(world: &mut WorldState, services: &Services, f: usize, def: i32, method: u8) {
    world.get_mut::<FacilityTable>().turn_to(f, def, method);
    found_craft_guild(world, services, f);
}

#[cfg(test)]
#[path = "founding_tests.rs"]
mod tests;
