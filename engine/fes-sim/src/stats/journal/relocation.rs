use super::{
    balance_mut, post_transfer, Account, ContractTable, Journal, TransferKind, WorldState,
};

#[derive(Clone, Copy, Debug)]
pub(in crate::stats) struct RelocationLocation {
    pub previous_node: i32,
    pub cash: usize,
    pub goods: usize,
    pub accruals: usize,
}

impl Journal {
    /// Capture the old seat up to the last old-currency posting, including any pending sweep.
    pub(crate) fn record_relocation_location(
        &mut self,
        account: Account,
        previous_node: i32,
        old_cash_postings: usize,
    ) {
        assert!(matches!(account, Account::Group(_) | Account::Merchant(_)));
        self.relocation_locations
            .entry(account)
            .or_default()
            .push(RelocationLocation {
                previous_node,
                cash: self
                    .records
                    .len()
                    .checked_add(old_cash_postings)
                    .expect("relocation cash posting index"),
                goods: self.goods.len(),
                accruals: self.accruals.len(),
            });
    }

    pub(in crate::stats) fn has_relocation_evidence(&self) -> bool {
        self.relocation_cash_posted || !self.relocation_locations.is_empty()
    }
}

/// Relocation alone can lock, release, or settle cash in its restricted slots.
pub(crate) fn relocation_transfer(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    assert!(payer.is_relocation_cash() || payee.is_relocation_cash());
    assert!([payer, payee].into_iter().all(|account| matches!(
        account,
        Account::Group(_)
            | Account::Merchant(_)
            | Account::InternationalReserve(_)
            | Account::RelocationCash(_)
    )));
    let paid = post_transfer(world, payer, payee, amount, kind, relocation_balance_mut);
    world.journal.relocation_cash_posted |= paid > 0;
    paid
}

fn relocation_balance_mut(world: &mut WorldState, account: Account) -> &mut i64 {
    match account {
        Account::RelocationCash(id) => world
            .get_mut::<ContractTable>()
            .relocations
            .account_cash_mut(id),
        _ => balance_mut(world, account),
    }
}
