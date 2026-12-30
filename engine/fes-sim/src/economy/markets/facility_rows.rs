use super::MarketStore;
use crate::agents::facilities::rows::mark_account;
use crate::stats::Account;

impl MarketStore {
    fn market_row_accounts(&self) -> impl Iterator<Item = Account> + '_ {
        let Self {
            market_cell_start: _,
            market_cell_count: _,
            cell_good: _,
            cell_specialty: _,
            good_base_price: _,
            good_base_demand: _,
            good_full_demand: _,
            good_in_trade: _,
            good_usual_price: _,
            good_category: _,
            good_weight: _,
            good_size: _,
            good_raw: _,
            commission_permille: _,
            storage_permille_per_week: _,
            price: _,
            prev_price: _,
            stock: _,
            supply: _,
            demand: _,
            lots,
            output_start: _,
            commission_carry: _, // An unpaid fraction of a coin does not hold up a row.
            storage,
            deposited_owned: _,
            sold_owned: _,
            input_bid: _,
            consigned: _,
            consigned_owed: _,
            weekly_demand: _,
            cleared_demand: _,
            basis_log: _,
        } = self;
        lots.lot_row_accounts()
            .chain(storage.storage_row_accounts())
    }

    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        self.market_row_accounts()
            .for_each(|account| mark_account(used, account));
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let account = Account::Facility(f as i32);
        debug_assert!(
            self.market_row_accounts().all(|a| a != account),
            "market still names facility {f}"
        );
        self.close_commission_account(account);
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        use std::fmt::Write;

        let account = Account::Facility(f as i32);
        let mut dump = String::new();
        self.lots.dump_row_accounts(account, &mut dump);
        self.storage.dump_row_accounts(account, &mut dump);
        for (&(market, seller), carry) in &self.commission_carry {
            if seller == account {
                writeln!(dump, "market {market} seller f carry: {carry}").unwrap();
            }
        }
        dump.replace(&format!("Facility({f})"), "Facility(f)")
            .replace(&format!("maker: {f} }}"), "maker: f }")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn market_keeps_title_storage_pledge_and_foreign_sale() {
        let mut market = MarketStore::new(1, 1, 1);
        market.market_cell_count[0] = 1;
        market.price[0] = 10;
        let pledged = Account::Facility(3);
        assert!(market.consign_owned(0, Account::Facility(1), 2));
        market.owe_storage(0, Account::Facility(2), 0, 1);
        assert!(market.consign_owned(0, pledged, 2));
        assert!(market.pledge(0, pledged, 2, 1));
        assert!(market.consume_pledge(1, 2));
        assert!(!market.has_title(pledged));
        market
            .lots
            .reserve_for_foreign_settlement(0, Account::Facility(4));

        let mut used = [false; 5];
        market.referred_facilities(&mut used);
        assert_eq!(used, [false, true, true, true, true]);
        for f in 1..5 {
            assert_ne!(market.facility_dump(f), market.facility_dump(0));
        }
    }

    #[test]
    fn seller_commission_carry_cannot_follow_a_reused_row() {
        let mut market = MarketStore::new(1, 1, 1);
        market.market_cell_count[0] = 1;
        market.commission_permille = 40;
        let seller = Account::Facility(1);
        let other = Account::Facility(2);
        assert_eq!(market.charge_commission(0, seller, 13), 0);
        assert_eq!(market.charge_commission(0, other, 13), 0);

        let mut used = [false; 3];
        market.referred_facilities(&mut used);
        assert_eq!(used, [false; 3]);
        assert_ne!(market.facility_dump(1), market.facility_dump(0));
        market.clear_facility(1);
        assert_eq!(market.facility_dump(1), market.facility_dump(0));
        assert_eq!(market.preview_commission(0, seller, 13), 0);
        assert_eq!(market.preview_commission(0, other, 13), 1);
    }
}
