//! Founded companies for tests: nothing in play founds one yet.
use crate::agents::companies::{Companies, Company, CompanyKind, CompanyState, Member};
use crate::agents::groups::{KIND_COMPANY, KIND_STOPPED_COMPANY};
use crate::agents::intermediation::partnership::StakeForm;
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

/// How a founded company can stand: its state, and whether it owes something late.
pub type Standing = (CompanyState, bool);

/// Makes `group` a founded company, without owners if it was none, that stands so.
pub fn stand(world: &mut WorldState, group: i32, (state, behind): Standing) {
    if world.get::<Companies>().get(group).is_none() {
        enter(world, group, open(CompanyKind::General, Vec::new()));
    }
    set_state(world, group, state, 0);
    entry_mut(world, group).behind = behind;
}

pub fn open(kind: CompanyKind, members: Vec<Member>) -> Company {
    Company {
        kind,
        form: StakeForm::Closed,
        state: CompanyState::Open,
        since: -1,
        behind: false,
        shares: 0,
        members,
    }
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
