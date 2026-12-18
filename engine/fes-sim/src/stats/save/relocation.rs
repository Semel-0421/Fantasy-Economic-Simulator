use super::{
    in_range, invalid, Account, BTreeMap, Journal, JournalPeriod, Reader, SimError, Wire,
    WorldState,
};
use super::{io, Writer};
use crate::agents::ContractTable;
use crate::stats::journal::RelocationLocation;

wire_struct!(RelocationLocation {
    previous_node: i32,
    cash: usize,
    goods: usize,
    accruals: usize,
});

pub(super) fn read_relocation_links(
    r: &mut Reader<'_>,
    journal: &mut Journal,
) -> Result<(), SimError> {
    journal.relocation_locations = BTreeMap::read(r)?;
    journal.relocation_cash_posted = journal
        .records
        .iter()
        .any(|record| record.payer.is_relocation_cash() || record.payee.is_relocation_cash());
    Ok(())
}

pub(super) fn read_archived_relocation_links(
    r: &mut Reader<'_>,
    period: &mut JournalPeriod,
) -> Result<(), SimError> {
    read_relocation_links(r, &mut period.journal)?;
    if !period.journal.has_relocation_evidence() {
        return Err(invalid("missing archived relocation evidence"));
    }
    validate_relocation_locations(
        &period.journal,
        i32::MAX as usize,
        i32::MAX as usize,
        period.merchant_groups.len(),
    )
}

pub(in crate::stats) fn validate_relocation_locations(
    journal: &Journal,
    nodes: usize,
    groups: usize,
    merchants: usize,
) -> Result<(), SimError> {
    for (&account, changes) in &journal.relocation_locations {
        let valid_account = match account {
            Account::Group(id) => in_range(id, groups),
            Account::Merchant(id) => in_range(id, merchants),
            _ => false,
        };
        if !valid_account || changes.is_empty() {
            return Err(invalid("invalid relocation location account"));
        }
        let (mut cash, mut goods, mut accruals) = (0, 0, 0);
        for change in changes {
            if !in_range(change.previous_node, nodes)
                || !(cash..=journal.records.len()).contains(&change.cash)
                || !(goods..=journal.goods.len()).contains(&change.goods)
                || !(accruals..=journal.accruals.len()).contains(&change.accruals)
            {
                return Err(invalid("invalid relocation location cut"));
            }
            (cash, goods, accruals) = (change.cash, change.goods, change.accruals);
        }
    }
    Ok(())
}

pub(in crate::stats) fn validate_relocation_accounts(
    world: &WorldState,
    journal: &Journal,
    nodes: usize,
    groups: usize,
) -> Result<(), SimError> {
    if !journal.relocation_cash_posted {
        return Ok(());
    }
    let relocations = &world
        .try_get::<ContractTable>()
        .ok_or_else(|| invalid("missing relocation accounts"))?
        .relocations;
    for account in journal
        .records
        .iter()
        .flat_map(|record| [record.payer, record.payee])
    {
        let Account::RelocationCash(id) = account else {
            continue;
        };
        if !relocations
            .account_node(id)
            .is_some_and(|node| in_range(node, nodes))
            || !relocations
                .account_group(id)
                .is_some_and(|group| in_range(group, groups))
        {
            return Err(invalid("invalid relocation cash account"));
        }
    }
    Ok(())
}
