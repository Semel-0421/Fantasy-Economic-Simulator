//! Accounts, title and obligations for transport and intermediation.
pub mod agency;
pub(crate) mod arrears;
pub mod carriage;
pub(crate) mod creditor_payment;
pub(crate) mod custody;
pub mod expected_profit;
pub(crate) mod hiring;
pub(crate) mod interest;
// Unused parts wait for the next tasks of the package.
#[allow(dead_code)]
pub mod partnership;
pub(crate) mod relocation;
pub(crate) mod state;
pub mod tax;
pub mod tax_books;

pub use arrears::write_off_operating_arrears;
pub use hiring::fund_group_cash;
pub use hiring::lifecycle::{
    opening_employment, queue_quarter_company_exit, queue_quarter_hire, queue_quarter_release,
    queue_quarter_role, DatedHireLoad, Formation, HireRequest, OpeningEmployment,
    QuarterlyCompanyExit, QuarterlyRoleCandidate,
};
pub use state::*;

use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::{SimError, WorldState};

/// Change the working account's owner before the first posting of the new quarter.
pub fn set_member_group(world: &mut WorldState, row: i32, group: i32) -> Result<(), SimError> {
    let turn = world.get::<SimClock>().turn;
    if world
        .journal
        .records()
        .last()
        .is_some_and(|record| record.turn >= turn)
        || world
            .journal
            .accruals()
            .last()
            .is_some_and(|record| record.week >= turn)
        || world
            .journal
            .goods()
            .last()
            .is_some_and(|record| record.turn >= turn)
    {
        return Err(SimError::Invalid(
            "membership changes precede quarterly postings".into(),
        ));
    }
    set_opening_member_group(world, row, group)
}

/// Why the opening transaction cannot move `row` to `group`, if it cannot.
pub(crate) fn check_opening_member_group(
    world: &WorldState,
    row: i32,
    group: i32,
) -> Result<(), SimError> {
    let turn = world.get::<SimClock>().turn;
    if turn < 0 || turn % WEEKS_PER_QUARTER != 0 {
        return Err(SimError::Invalid(
            "membership changes precede quarterly postings".into(),
        ));
    }
    if group < 0 || group as usize >= world.get::<GroupTable>().count() {
        return Err(SimError::Invalid("invalid receiving group".into()));
    }
    if world.get::<AgentTable>().group.get(row as usize).is_none() {
        return Err(SimError::Invalid("invalid member row".into()));
    }
    Ok(())
}

/// Change ownership after the old owner's settlement in the opening transaction.
pub(crate) fn set_opening_member_group(
    world: &mut WorldState,
    row: i32,
    group: i32,
) -> Result<(), SimError> {
    check_opening_member_group(world, row, group)?;
    let turn = world.get::<SimClock>().turn;
    let previous = &mut world.get_mut::<AgentTable>().group[row as usize];
    if *previous != group {
        let previous_group = std::mem::replace(previous, group);
        world
            .journal
            .note_merchant_owner(row, turn, previous_group, group);
        world
            .get_mut::<ContractTable>()
            .intermediation
            .membership
            .entry(row)
            .or_default()
            .push(MembershipChange {
                turn,
                previous_group,
            });
    }
    Ok(())
}
