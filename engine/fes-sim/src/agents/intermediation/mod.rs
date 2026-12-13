//! Accounts, title and obligations for transport and intermediation.
pub mod agency;
pub(crate) mod arrears;
pub mod carriage;
pub(crate) mod custody;
pub mod expected_profit;
pub(crate) mod hiring;
mod state;
pub mod tax;
pub mod tax_books;

pub use hiring::fund_group_cash;
pub use state::*;

use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::{SimError, WorldState};

/// Change the working account's owner before the first posting of the new quarter.
pub fn set_member_group(world: &mut WorldState, row: i32, group: i32) -> Result<(), SimError> {
    let turn = world.get::<SimClock>().turn;
    if turn % WEEKS_PER_QUARTER != 0
        || world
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
    if group < 0 || group as usize >= world.get::<GroupTable>().count() {
        return Err(SimError::Invalid("invalid receiving group".into()));
    }
    let previous = world
        .get_mut::<AgentTable>()
        .group
        .get_mut(row as usize)
        .ok_or_else(|| SimError::Invalid("invalid member row".into()))?;
    if *previous != group {
        let previous_group = std::mem::replace(previous, group);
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
