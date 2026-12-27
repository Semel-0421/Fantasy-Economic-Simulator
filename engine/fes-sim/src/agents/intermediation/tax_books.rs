//! Plan 3 step 6 tax books: company-tax entries for the events that cause them (V37, V49),
//! the company-tax cost of lots (V48) and vehicle books (R7).
//!
//! Every function books only for an account whose group has an open company-tax period at
//! the current turn, so worlds without company taxpayers are unchanged.
mod postings;
mod stock;
mod taxpayers;
#[cfg(test)]
mod tests;
mod vehicles;

pub use postings::{accrue_week, mark_capitalized, CapitalizedPostings};
pub(crate) use postings::{accrue_week_on, append_capitalized};
pub use stock::{
    carry_replacement_cost, enter_company_tax, exit_inventory, record_lost_lot,
    settle_carrier_fault_damages,
};
pub(crate) use stock::{
    enter_merchant_tax, lot_basis, record_carrying_loss, take_exit_inventory_in,
    transfer_row_tax_bases,
};
pub use vehicles::{accrue_vehicle_depreciation, buy_vehicle, dispose_vehicle, vehicle_life_weeks};

use super::tax::{TaxAccrual, TaxAmount, TaxEntryKind, TaxPeriodKey};
use crate::agents::{AgentTable, ContractTable, FacilityTable, GroupTable};
use crate::clock::SimClock;
use crate::economy::currency::CurrencyState;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::Fx;

/// The group whose company tax covers an account's own operations, if it has one.
pub fn taxpayer_group(world: &WorldState, account: Account) -> Option<i32> {
    let group = match account {
        Account::Group(id) => id,
        Account::Merchant(id) => super::hiring::payroll_employer(world, id)
            .or_else(|| world.get::<AgentTable>().group.get(id as usize).copied())?,
        Account::Facility(id) => *world
            .try_get::<FacilityTable>()?
            .group
            .get(usize::try_from(id).ok()?)?,
        _ => return None,
    };
    (group >= 0).then_some(group)
}

/// The open company-tax period of the account's group at `turn`.
pub fn company_period(world: &WorldState, account: Account, turn: i32) -> Option<TaxPeriodKey> {
    let taxpayer = super::tax::quarterly_taxpayer(world, account, turn)?;
    world
        .get::<ContractTable>()
        .company_tax
        .period_at(taxpayer, turn)
}

/// The currency of an account's cash: the home node of a row, group or facility, or the
/// principal currency of a carriage escrow.
pub fn account_currency(world: &WorldState, nodes: &NodeTable, account: Account) -> Option<i32> {
    let at = |column: &[i32], id: i32| column.get(usize::try_from(id).ok()?).copied();
    let node = match account {
        Account::Merchant(id) => at(&world.get::<AgentTable>().home, id),
        Account::Group(id) => at(&world.get::<GroupTable>().node, id),
        Account::Facility(id) => at(&world.try_get::<FacilityTable>()?.node, id),
        Account::ContractEscrow(id) => {
            return world
                .get::<ContractTable>()
                .intermediation
                .escrows
                .get(&id)
                .map(|escrow| escrow.currency)
        }
        _ => None,
    }?;
    (0..nodes.count() as i32)
        .contains(&node)
        .then(|| node_currency(nodes, node))
}

/// `account_currency`, also for households and the player, who keep no books.
pub(crate) fn purse_currency(
    world: &WorldState,
    nodes: &NodeTable,
    account: Account,
) -> Option<i32> {
    match account {
        Account::Households(node) => Some(node_currency(nodes, node)),
        Account::Player(currency) => Some(currency),
        _ => account_currency(world, nodes, account),
    }
}

/// The actor's open period at `turn` and that period's jurisdiction currency.
fn jurisdiction(world: &WorldState, actor: Account, turn: i32) -> Option<(TaxPeriodKey, i32)> {
    let period = company_period(world, actor, turn)?;
    let ledger = &world.get::<ContractTable>().company_tax;
    Some((period, ledger.periods()[&period].currency))
}

/// The period an event of `actor` books to and the rate from `currency` into its jurisdiction.
fn booking(
    world: &WorldState,
    actor: Account,
    week: i32,
    currency: i32,
) -> Option<(TaxPeriodKey, i64)> {
    let (period, target) = jurisdiction(world, actor, week)?;
    Some((period, rate_raw(world, currency, target)?))
}

/// Book one taxable event of `actor`, an amount in `currency`, at this week's exchange rate.
/// Accounts outside company tax and zero amounts book nothing.
pub(crate) fn book(
    world: &mut WorldState,
    actor: Account,
    kind: TaxEntryKind,
    currency: i32,
    amount: TaxAmount,
    links: Vec<(i32, i32)>,
) -> bool {
    if amount.raw() <= 0 {
        return false;
    }
    let week = world.get::<SimClock>().turn;
    let Some((period, to_jurisdiction_raw)) = booking(world, actor, week, currency) else {
        return false;
    };
    world
        .get_mut::<ContractTable>()
        .company_tax
        .accrue(TaxAccrual {
            actor,
            week,
            period,
            currency,
            to_jurisdiction_raw,
            kind,
            amount,
            links,
        })
}

/// Jurisdiction coins per entry-currency coin on this turn.
fn rate_raw(world: &WorldState, from: i32, to: i32) -> Option<i64> {
    if from == to {
        return Some(Fx::ONE_RAW);
    }
    let currencies = world.try_get::<CurrencyState>()?;
    let count = currencies.continent_count();
    let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
    (from < count && to < count)
        .then(|| currencies.rate(from, to).raw())
        .filter(|&raw| raw > 0)
}

/// Whether any taxpayer has ever been placed under company tax.
fn has_company_tax(world: &WorldState) -> bool {
    world
        .try_get::<ContractTable>()
        .is_some_and(|table| !table.company_tax.periods().is_empty())
}
