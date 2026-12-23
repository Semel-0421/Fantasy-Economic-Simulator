//! Storage liability accrues at weekly boundaries and is reduced only by collected coins or write-off.

use super::commissions::PERMILLE;
use super::lots::{decode_owner, owner_key};
use super::MarketStore;
use crate::agents::{groups::KIND_WHOLESALER, GroupTable};
use crate::clock::SimClock;
use crate::error::SimError;
use crate::stats::{Account, Accrual, TransferKind};
use crate::world::WorldState;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StorageBalance {
    operator: i32,
    scaled: i128,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct StorageBook {
    last_turn: Option<i32>,
    balances: BTreeMap<(i32, Account), StorageBalance>,
}

impl MarketStore {
    pub(crate) fn storage_enabled(&self) -> bool {
        self.storage_permille_per_week > 0
    }

    pub(crate) fn has_storage_charges(&self) -> bool {
        self.storage_enabled() || !self.storage.balances.is_empty()
    }

    /// All actions in a turn share its week number. Only goods still held at the end of the
    /// turn spend a full week in storage; removing goods during the week leaves prior debt intact.
    pub(crate) fn assess_storage_week(
        &mut self,
        turn: i32,
        operator_at: impl Fn(i32, Account) -> Option<Account>,
    ) -> Result<Vec<(i32, Account, i64)>, SimError> {
        if !self.storage_enabled() || self.storage.last_turn.is_some_and(|last| last >= turn) {
            return Ok(Vec::new());
        }
        let mut additions = BTreeMap::new();
        for (cell, lot) in self.titled_lots() {
            let market = self.market_for_cell(cell);
            let Some(Account::Group(operator)) = operator_at(market, lot.owner) else {
                continue;
            };
            if lot.owner == Account::Group(operator) || lot.intake_price == 0 {
                continue;
            }
            let charge = i128::from(lot.intake_price)
                * i128::from(lot.units)
                * i128::from(self.storage_permille_per_week);
            let balance = additions
                .entry((market, lot.owner))
                .or_insert(StorageBalance {
                    operator,
                    scaled: 0,
                });
            balance.scaled += charge;
        }

        let mut accrued = Vec::new();
        for (&(market, seller), balance) in &mut additions {
            let previous = self.storage.balances.get(&(market, seller));
            if previous.is_some_and(|previous| previous.operator != balance.operator) {
                return Err(SimError::Invalid("Storage creditor changed.".into()));
            }
            let old = previous.map_or(0, |previous| previous.scaled);
            balance.scaled += old;
            let whole = i64::try_from(balance.scaled / PERMILLE).map_err(|_| {
                SimError::Invalid("Storage liability exceeds the coin range.".into())
            })?;
            let added = whole - (old / PERMILLE) as i64;
            if added > 0 {
                accrued.push((market, seller, added));
            }
        }
        self.storage.balances.extend(additions);
        self.storage.last_turn = Some(turn);
        Ok(accrued)
    }

    pub(crate) fn storage_owed(&self, cell: usize, seller: Account) -> i64 {
        if self.storage.balances.is_empty() {
            return 0;
        }
        let market = self.market_for_cell(cell);
        self.storage
            .balances
            .get(&(market, seller))
            .map_or(0, |balance| (balance.scaled / PERMILLE) as i64)
    }

    pub(crate) fn record_storage_payment(&mut self, cell: usize, seller: Account, paid: i64) {
        if paid == 0 {
            return;
        }
        assert!(paid > 0 && paid <= self.storage_owed(cell, seller));
        let key = (self.market_for_cell(cell), seller);
        let balance = self
            .storage
            .balances
            .get_mut(&key)
            .expect("storage balance");
        balance.scaled -= i128::from(paid) * PERMILLE;
        if balance.scaled == 0 {
            self.storage.balances.remove(&key);
        }
    }

    pub(super) fn has_storage_debt(&self, seller: Account) -> bool {
        self.storage_claims()
            .any(|(_, owner, _, _)| owner == seller)
    }

    pub(crate) fn storage_claims(&self) -> impl Iterator<Item = (i32, Account, Account, i64)> + '_ {
        self.storage
            .balances
            .iter()
            .filter_map(|(&(market, seller), balance)| {
                let amount = (balance.scaled / PERMILLE) as i64;
                (amount > 0).then_some((market, seller, Account::Group(balance.operator), amount))
            })
    }

    pub(super) fn remove_market_fee_account(&mut self, seller: Account) -> Vec<(i32, i64)> {
        self.close_commission_account(seller);
        let mut debts = Vec::new();
        self.storage.balances.retain(|&(_, owner), balance| {
            if owner != seller {
                return true;
            }
            let debt = (balance.scaled / PERMILLE) as i64;
            if debt > 0 {
                debts.push((balance.operator, debt));
            }
            false
        });
        debts
    }

    /// Retire the old seller's account only once its estate is ready for slot reuse.
    pub(crate) fn close_market_fee_account(world: &mut WorldState, seller: Account) {
        let week = world.get::<SimClock>().turn;
        let debts = world.get_mut::<Self>().remove_market_fee_account(seller);
        for (operator, amount) in debts {
            world.journal.accrue(Accrual {
                week,
                payer: Account::Group(operator),
                payee: seller,
                amount,
                kind: TransferKind::WriteOff,
            });
        }
    }

    pub(super) fn validate_storage_owners(
        &self,
        turn: i32,
        groups: Option<&GroupTable>,
        currency_at: impl Fn(i32) -> i32,
        owner_currency: impl Fn(Account) -> Option<i32>,
    ) -> Result<(), SimError> {
        if self.storage.last_turn.is_some_and(|last| last > turn) {
            return Err(SimError::Invalid(
                "Storage assessed in a future week.".into(),
            ));
        }
        for (&(market, seller), balance) in &self.storage.balances {
            let operator = balance.operator as usize;
            if owner_currency(seller) != Some(currency_at(market))
                || groups.is_none_or(|groups| {
                    groups.kind.get(operator) != Some(&KIND_WHOLESALER)
                        || groups.node.get(operator) != Some(&market)
                })
            {
                return Err(SimError::Invalid(format!(
                    "Invalid storage counterparties for {seller:?} at market {market}."
                )));
            }
        }
        Ok(())
    }
}

impl StorageBook {
    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_i32(self.last_turn.unwrap_or(-1)).unwrap();
        w.write_u32(self.balances.len() as u32).unwrap();
        for (&(market, seller), balance) in &self.balances {
            let (tag, id) = owner_key(seller).expect("a real goods owner");
            w.write_i32(market).unwrap();
            w.write_u8(tag).unwrap();
            w.write_i32(id).unwrap();
            w.write_i32(balance.operator).unwrap();
            w.write_u64(balance.scaled as u128 as u64).unwrap();
            w.write_u64((balance.scaled >> 64) as u64).unwrap();
        }
    }

    pub(super) fn read(r: &mut DotNetReader, markets: &MarketStore) -> Result<Self, IoError> {
        let turn = r.read_i32()?;
        let count = r.read_u32()? as usize;
        if turn < -1 || count > r.remaining() / 29 || (count > 0 && turn == -1) {
            return Err(IoError::InvalidLength);
        }
        let mut balances = BTreeMap::new();
        for _ in 0..count {
            let market = r.read_i32()?;
            let seller = decode_owner(r.read_u8()?, r.read_i32()?)?;
            let operator = r.read_i32()?;
            let low = i128::from(r.read_u64()?);
            let scaled = (i128::from(r.read_u64()?) << 64) | low;
            if markets
                .market_cell_count
                .get(market as usize)
                .is_none_or(|&n| n <= 0)
                || operator < 0
                || seller == Account::Group(operator)
                || scaled <= 0
                || scaled / PERMILLE > i128::from(i64::MAX)
                || balances
                    .insert((market, seller), StorageBalance { operator, scaled })
                    .is_some()
            {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(Self {
            last_turn: (turn >= 0).then_some(turn),
            balances,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::MarketStore;
    use crate::stats::Account;
    use crate::world::Component;
    use fes_core::io::{DotNetReader, DotNetWriter};

    #[test]
    fn storage_accrues_at_week_boundary_and_preserves_unpaid_balance() {
        let seller = Account::Facility(1);
        let operator = Account::Group(1);
        let appointed = |_, _| Some(operator);
        let mut market = MarketStore::new(1, 1, 1);
        market.market_cell_count[0] = 1;
        market.price[0] = 500;
        market.storage_permille_per_week = 1;
        assert!(market.consign_owned(0, seller, 5));
        assert!(market.consign_owned(0, operator, 10));
        assert_eq!(market.withdraw_owned(0, seller, 2), 2);
        assert_eq!(market.storage_owed(0, seller), 0);
        assert_eq!(
            market.assess_storage_week(0, appointed).unwrap(),
            [(0, seller, 1)]
        );
        assert_eq!(market.storage_owed(0, operator), 0);
        assert!(market.assess_storage_week(0, appointed).unwrap().is_empty());
        assert_eq!(market.withdraw_owned(0, seller, 3), 3);

        check_saved_storage_balance(&market, seller, operator);
    }

    fn check_saved_storage_balance(market: &MarketStore, seller: Account, operator: Account) {
        let appointed = |_, _| Some(operator);
        let mut writer = DotNetWriter::new(Vec::new());
        market.write(&mut writer);
        let mut loaded = MarketStore::new(1, 1, 1);
        loaded.market_cell_count[0] = 1;
        loaded.storage_permille_per_week = 1;
        loaded
            .read(
                &mut DotNetReader::new(&writer.into_inner()),
                market.version(),
            )
            .unwrap();
        assert!(loaded.has_storage_debt(seller));
        loaded.storage_permille_per_week = 0;
        assert_eq!(loaded.storage_owed(0, seller), 1);
        assert_eq!(
            loaded.storage_claims().collect::<Vec<_>>(),
            [(0, seller, operator, 1)]
        );
        loaded.record_storage_payment(0, seller, 1);
        assert_eq!(loaded.storage_owed(0, seller), 0);
        loaded.storage_permille_per_week = 1;
        assert!(loaded.consign_owned(0, seller, 1));
        assert_eq!(
            loaded.assess_storage_week(1, appointed).unwrap(),
            [(0, seller, 1)]
        );
        assert_eq!(loaded.storage_owed(0, seller), 1);
    }
}
