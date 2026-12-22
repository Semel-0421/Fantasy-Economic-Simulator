//! A new facility's first seed (user rule 2026-12-22, "사서 채우기"): the required inputs it makes
//! itself, one run at level one, bought from the sellers in reach of each line as the week's
//! purchases buy them, into its store.
use super::{clamp, ProductionCost, ProductionJob};
use crate::agents::production::lines::{input_grades, INPUT_LINE};
use crate::economy::markets::LotFill;
use crate::stats::Account;
use fes_core::GoodId;

impl ProductionJob<'_> {
    /// Facility `f`'s seed lines and the units each still needs for one run at capacity: a
    /// required input whose base good is one of its outputs, less what its store holds of it.
    pub(crate) fn seed_needs(&self, f: usize) -> Vec<(usize, i64)> {
        let capacity = self.capacity_output(f);
        let outputs: Vec<i32> = self
            .range(f)
            .filter(|&k| self.lines.is_input[k] == 0)
            .map(|k| GoodId(self.lines.good[k]).base_index())
            .collect();
        self.input_range(f)
            .filter(|&k| self.lines.is_input[k] == INPUT_LINE)
            .filter(|&k| outputs.contains(&GoodId(self.lines.good[k]).base_index()))
            .map(|k| {
                let held: i64 = input_grades(self.lines.good[k])
                    .iter()
                    .map(|&g| self.store.held(f, g))
                    .sum();
                (k, (self.units(k, capacity) - held).max(0))
            })
            .collect()
    }

    /// What `times` such seeds cost in coins and road charges, or `None` when the reach of a
    /// line does not hold them: `spend_in_reach`, the week's own test.
    pub(crate) fn seed_cost(&self, f: usize, times: i64) -> Option<i64> {
        let mut cost = 0;
        for (k, need) in self.seed_needs(f) {
            if need > 0 {
                cost += self.spend_in_reach(f, k, need * times)?.total();
            }
        }
        Some(cost)
    }

    /// Buys facility `f`'s seed into its store as `use_input` buys a line: its own lots first,
    /// then the sellers in reach, nearest market first, paying each seller and the road. Returns
    /// the coins spent; the caller has checked `seed_cost`.
    pub(crate) fn buy_seed(
        &mut self,
        f: usize,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) -> i64 {
        self.set_store_caps(f);
        let owner = Account::Facility(f as i32);
        let before = self.facility_cash[f];
        for (k, need) in self.seed_needs(f) {
            let mut left = need;
            for (good, c, haul) in self.lines.inputs(k) {
                if left == 0 {
                    break;
                }
                let price = i64::from(self.markets.price[c]);
                let own = self
                    .markets
                    .withdraw_owned_with_basis(c, owner, clamp(left));
                let own_units: i64 = own.iter().map(|fill| i64::from(fill.units)).sum();
                let fills = self.owned_inputs(f, c, clamp(left - own_units));
                assert!(self.markets.consume_owned(c, &fills));
                let place = (k, good, c, haul);
                for fill in own {
                    left -= self.stock_seed(f, place, fill, None, in_company_tax);
                }
                for fill in fills {
                    self.buy_input(f, c, fill, good, price, in_company_tax);
                    let paid = i64::from(fill.units) * price;
                    left -= self.stock_seed(f, place, fill, Some(paid), in_company_tax);
                }
            }
            assert_eq!(left, 0, "the seed was in reach");
        }
        before - self.facility_cash[f]
    }

    /// Pays the road for one lot of line `k` from `cell` and stores it at its cost; its units.
    fn stock_seed(
        &mut self,
        f: usize,
        (k, good, cell, haul): (usize, i32, usize, i32),
        fill: LotFill,
        paid: Option<i64>,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) -> i64 {
        let owner = Account::Facility(f as i32);
        let group = self.group_of(owner);
        let tax_group = group.filter(|&g| in_company_tax(owner, g));
        let units = i64::from(fill.units);
        self.pay_haul(f, units * i64::from(haul), &mut |_| {});
        let local = self.local_market(f, cell);
        let mut cost = self.input_basis(f, fill, paid, local, in_company_tax);
        cost.add(ProductionCost::operating_expense(
            units * i64::from(haul.max(0)),
        ));
        let basis = cost.allocate(0, units, units, group, tax_group, 0);
        let line = self.lines.good[k];
        let rest = self.store.add_under(f, line, good, units, basis);
        assert_eq!(rest, 0, "one run's seed fits under the store's cap");
        units
    }
}
