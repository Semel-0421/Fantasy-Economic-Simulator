//! Seller commission is rounded cumulatively across all goods in the same market currency.

use super::lots::{decode_owner, owner_key};
use super::MarketStore;
use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

pub(super) const PERMILLE: i128 = 1000;

impl MarketStore {
    pub(crate) fn commission_enabled(&self) -> bool {
        self.commission_permille > 0
    }

    pub(crate) fn preview_commission(&self, cell: usize, seller: Account, gross: i64) -> i64 {
        self.commission_total(cell, seller, gross)
            .map_or(0, |(_, total)| (total / PERMILLE) as i64)
    }

    pub(crate) fn charge_commission(&mut self, cell: usize, seller: Account, gross: i64) -> i64 {
        let Some((key, total)) = self.commission_total(cell, seller, gross) else {
            return 0;
        };
        let remainder = (total % PERMILLE) as u32;
        if remainder > 0 {
            self.commission_carry.insert(key, remainder);
        } else {
            self.commission_carry.remove(&key);
        }
        (total / PERMILLE) as i64
    }

    /// Retire unpaid fractions smaller than one coin when the seller's account is replaced.
    pub(crate) fn close_commission_account(&mut self, seller: Account) {
        self.commission_carry
            .retain(|&(_, owner), _| owner != seller);
    }

    fn commission_total(
        &self,
        cell: usize,
        seller: Account,
        gross: i64,
    ) -> Option<((i32, Account), i128)> {
        if !self.commission_enabled() || gross <= 0 {
            return None;
        }
        let key = (self.market_for_cell(cell), seller);
        let carry = self.commission_carry.get(&key).copied().unwrap_or(0);
        Some((
            key,
            i128::from(gross) * i128::from(self.commission_permille) + i128::from(carry),
        ))
    }

    pub(super) fn write_commissions(&self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u32(self.commission_carry.len() as u32).unwrap();
        for (&(market, seller), &carry) in &self.commission_carry {
            let (tag, id) = owner_key(seller).expect("a real goods owner");
            w.write_i32(market).unwrap();
            w.write_u8(tag).unwrap();
            w.write_i32(id).unwrap();
            w.write_u32(carry).unwrap();
        }
    }

    pub(super) fn read_commissions(
        &self,
        r: &mut DotNetReader,
    ) -> Result<BTreeMap<(i32, Account), u32>, IoError> {
        let count = r.read_u32()? as usize;
        if count > r.remaining() / 13 || (count > 0 && !self.commission_enabled()) {
            return Err(IoError::InvalidLength);
        }
        let mut commissions = BTreeMap::new();
        for _ in 0..count {
            let market = r.read_i32()?;
            let seller = decode_owner(r.read_u8()?, r.read_i32()?)?;
            let carry = r.read_u32()?;
            if self
                .market_cell_count
                .get(market as usize)
                .copied()
                .unwrap_or(0)
                <= 0
                || !(1..PERMILLE as u32).contains(&carry)
                || commissions.insert((market, seller), carry).is_some()
            {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(commissions)
    }
}

#[cfg(test)]
mod tests {
    use crate::economy::MarketStore;
    use crate::stats::Account;
    use crate::world::Component;
    use fes_core::io::{DotNetReader, DotNetWriter};

    #[test]
    fn commission_carries_across_cells_and_reload() {
        let mut markets = MarketStore::new(2, 3, 2);
        markets.market_cell_start = vec![0, 2];
        markets.market_cell_count = vec![2, 1];
        markets.commission_permille = 40;
        let seller = Account::Facility(0);
        assert_eq!(markets.charge_commission(0, seller, 13), 0);
        assert_eq!(markets.preview_commission(1, seller, 13), 1);
        assert_eq!(markets.preview_commission(1, seller, 13), 1);
        assert_eq!(markets.charge_commission(2, seller, 13), 0);
        assert_eq!(markets.charge_commission(1, Account::Facility(1), 13), 0);

        let mut writer = DotNetWriter::new(Vec::new());
        markets.write(&mut writer);
        let mut loaded = markets.clone();
        loaded.commission_carry.clear();
        loaded
            .read(
                &mut DotNetReader::new(&writer.into_inner()),
                markets.version(),
            )
            .unwrap();
        assert_eq!(loaded.charge_commission(1, seller, 13), 1);
        assert_eq!(loaded.charge_commission(0, seller, 24), 1);
        loaded.close_commission_account(seller);
        assert_eq!(loaded.charge_commission(2, seller, 13), 0);
        assert_eq!(loaded.charge_commission(1, Account::Facility(1), 13), 1);
    }
}
