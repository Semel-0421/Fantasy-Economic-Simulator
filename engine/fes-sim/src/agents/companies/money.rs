//! The money between a founded company and its owners (founding design NC9).
use super::{entry, keeps_out};
use crate::agents::credit_system::due_this_week;
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::intermediation::partnership::split::split;
use crate::agents::intermediation::DebtKind;
use crate::agents::merchants::exits::own_debts::credit_capital;
use crate::agents::{ContractTable, GroupTable, IncomeTaxState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_data::SimulationConfig;

/// Of the `received` coins that reached the company its members get a part by their stakes, as far
/// as its bonds do not need the coins this week; nothing while it owes tax or something late.
/// Without a member the households of its place get it.
pub(crate) fn pay_owners(
    world: &mut WorldState,
    config: &SimulationConfig,
    group: i32,
    received: i64,
) {
    if keeps_out(world, group) || owes_tax(world, group) {
        return;
    }
    let row = Account::Group(group);
    let spare = row.spendable(world).unwrap_or(0) - due_this_week(world, config, group);
    let coins = config.group_payout_share.mul_int(received).min(spare);
    if coins <= 0 {
        return;
    }
    let members = entry(world, group).map_or(&[][..], |company| &company.members);
    let (owners, stakes): (Vec<_>, Vec<_>) =
        members.iter().map(|own| (own.holder, own.stake)).unzip();
    if owners.is_empty() {
        let homes = Account::Households(world.get::<GroupTable>().node[group as usize]);
        transfer(world, row, homes, coins, TransferKind::Dividend);
    }
    for (owner, part) in owners.into_iter().zip(split(coins, &stakes)) {
        pay_owner(world, config, group, owner, part, TransferKind::Dividend);
    }
}

fn owes_tax(world: &WorldState, group: i32) -> bool {
    let table = world.try_get::<ContractTable>();
    let debts = table
        .into_iter()
        .flat_map(|table| &table.intermediation.debts);
    let mut own = debts.filter(|debt| debt.debtor == Account::Group(group));
    own.any(|debt| debt.kind == DebtKind::Tax && debt.outstanding > 0)
}

/// Pays an owner its `part` from the coins of company `from`. It is no profit of a merchant, whose
/// workshop has paid the tax, and a family passes on what it does of every dividend.
pub(crate) fn pay_owner(
    world: &mut WorldState,
    config: &SimulationConfig,
    from: i32,
    owner: Account,
    part: i64,
    kind: TransferKind,
) {
    let paid = transfer(world, Account::Group(from), owner, part, kind);
    match owner {
        Account::Merchant(row) => {
            let books = world.get_mut::<IncomeTaxState>();
            books.move_merchant_capital(row as usize, paid);
            credit_capital(world, owner, paid);
        }
        Account::Group(group) => {
            let groups = world.get::<GroupTable>();
            let row = group as usize;
            if groups.kind[row] == KIND_PRIVATE_ENTERPRISE {
                let homes = Account::Households(groups.node[row]);
                let coins = config.group_payout_share.mul_int(paid);
                transfer(world, owner, homes, coins, TransferKind::Dividend);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "money_tests.rs"]
mod tests;
