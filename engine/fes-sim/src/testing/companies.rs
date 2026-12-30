//! Founded companies for tests: nothing in play founds one yet.
use crate::agents::companies::{
    freeze, week, Companies, Company, CompanyKind, CompanyState, Member,
};
use crate::agents::groups::{KIND_COMPANY, KIND_STOPPED_COMPANY};
use crate::agents::intermediation::partnership::StakeForm;
use crate::agents::GroupTable;
use crate::stats::{Journal, Record};
use crate::world::WorldState;
use crate::SimContext;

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

/// A true stop, with all that it does at once.
pub fn stop(ctx: &mut SimContext, group: i32, state: CompanyState) {
    week::stop(ctx, group, state);
}

/// Whether the last closed quarter of bonds, deposits and loans shows what stands now and adds up.
pub fn bond_evidence_agrees(world: &WorldState) -> bool {
    crate::stats::bond_evidence::last_quarter_agrees(world)
}

/// Looks for payments of this turn that a bankrupt company may not make; panics at one.
pub fn check_freeze(world: &WorldState, from: usize) -> usize {
    freeze::check(world, from)
}

/// Pays by the buffer of a job that has no world, as production and trade do.
pub fn pay_by_job(world: &mut WorldState, entry: Record) {
    let mut job = Journal::default();
    let (mut payer, mut payee) = (entry.amount, 0);
    let paid = job.transfer_buffered(entry, &mut payer, &mut payee);
    assert_eq!(paid, entry.amount);
    world.journal.append(job);
}
