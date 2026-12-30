//! Founded companies for tests: nothing in play founds one yet.
use crate::agents::companies::{Companies, Company, CompanyState};
use crate::agents::groups::{KIND_COMPANY, KIND_STOPPED_COMPANY};
use crate::agents::GroupTable;
use crate::world::WorldState;

pub fn enter(world: &mut WorldState, group: i32, company: Company) {
    world.get_mut::<Companies>().insert(group, company);
}

/// Its entry, to be changed at will.
pub fn entry_mut(world: &mut WorldState, group: i32) -> &mut Company {
    let entry = world.get_mut::<Companies>().get_mut(group);
    entry.expect("a founded company")
}

/// The book and the row say the same; nothing else happens as at a true stop.
pub fn set_state(world: &mut WorldState, group: i32, state: CompanyState, since: i32) {
    let entry = entry_mut(world, group);
    (entry.state, entry.since) = (state, since);
    world.get_mut::<GroupTable>().kind[group as usize] = match state {
        CompanyState::Open => KIND_COMPANY,
        CompanyState::WindingUp | CompanyState::Bankrupt => KIND_STOPPED_COMPANY,
    };
}
