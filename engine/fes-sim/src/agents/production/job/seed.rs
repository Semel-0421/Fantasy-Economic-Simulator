//! A new facility's first seed (user rule 2026-12-22, "사서 채우기"): the required inputs it makes
//! itself, one run at level one, bought from the sellers in reach of each line as the week's
//! purchases buy them, into its store.
use super::{clamp, ProductionCost, ProductionJob};
use crate::agents::input_store::InputLot;
use crate::agents::production::lines::{input_grades, INPUT_LINE};
use crate::economy::markets::LotFill;
use crate::stats::Account;
use fes_core::GoodId;

/// Where an input is bought: `(good, cell, haul)`.
type Source = (i32, usize, i32);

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

    /// Buys facility `f`'s seed into its store as `use_input` buys a line: its own lots first,
    /// then the sellers in reach, nearest market first, paying each seller and the road. Returns
    /// the coins spent; the caller has checked `seed::seed_cost` and the facility's cash.
    pub(crate) fn buy_seed(
        &mut self,
        f: usize,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) -> i64 {
        self.set_store_caps(f);
        let before = self.facility_cash[f];
        for (k, need) in self.seed_needs(f) {
            self.buy_seed_line(f, k, need, in_company_tax);
        }
        before - self.facility_cash[f]
    }

    /// Buys `need` units of seed line `k` into facility `f`'s store, nearest market first.
    fn buy_seed_line(
        &mut self,
        f: usize,
        k: usize,
        need: i64,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) {
        let lines = self.lines;
        let sources = lines.inputs(k);
        self.buy_from(
            f,
            sources,
            need,
            in_company_tax,
            |job, source, fill, paid| {
                job.stock_seed(f, k, source, fill, paid, in_company_tax);
            },
        );
    }

    /// Takes `need` units from `sources`, `(good, cell, haul)` nearest first: the facility's own
    /// lots, then those of the sellers, each paid. The road is paid for every lot, which then
    /// goes to `keep` with its source and its price. The caller has checked that all is there.
    pub(crate) fn buy_from(
        &mut self,
        f: usize,
        sources: impl IntoIterator<Item = Source>,
        need: i64,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        mut keep: impl FnMut(&mut Self, Source, LotFill, Option<i64>),
    ) {
        let owner = Account::Facility(f as i32);
        let mut left = need;
        for source in sources {
            if left == 0 {
                break;
            }
            let (good, c, haul) = source;
            let price = i64::from(self.markets.price[c]);
            let own = self
                .markets
                .withdraw_owned_with_basis(c, owner, clamp(left));
            left -= own.iter().map(|fill| i64::from(fill.units)).sum::<i64>();
            let fills = self.owned_inputs(f, c, clamp(left));
            left -= fills.iter().map(|fill| i64::from(fill.units)).sum::<i64>();
            assert!(self.markets.consume_owned(c, &fills));
            for fill in own {
                self.pay_road(f, fill, haul);
                keep(self, source, fill, None);
            }
            for fill in fills {
                self.buy_input(f, c, fill, good, price, in_company_tax);
                self.pay_road(f, fill, haul);
                keep(self, source, fill, Some(i64::from(fill.units) * price));
            }
        }
        assert_eq!(left, 0, "all of it was in reach");
    }

    fn pay_road(&mut self, f: usize, fill: LotFill, haul: i32) {
        let toll = i64::from(fill.units) * i64::from(haul);
        self.pay_haul(f, toll, &mut |_| {});
    }

    /// Stores one lot of seed line `k` from its source at its cost.
    fn stock_seed(
        &mut self,
        f: usize,
        k: usize,
        (good, cell, haul): Source,
        fill: LotFill,
        paid: Option<i64>,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
    ) {
        let owner = Account::Facility(f as i32);
        let group = self.group_of(owner);
        let tax_group = group.filter(|&g| in_company_tax(owner, g));
        let units = i64::from(fill.units);
        let local = self.local_market(f, cell);
        let mut cost = self.input_basis(f, fill, paid, local, in_company_tax);
        cost.add(ProductionCost::operating_expense(
            units * i64::from(haul.max(0)),
        ));
        let basis = cost.allocate(0, units, units, group, tax_group, 0);
        let line = self.lines.good[k];
        let lot = InputLot {
            regional: paid.is_none() || self.names.proves_origin(fill.owner, f),
            mark: fill.mark,
            ..InputLot::new(units, basis)
        };
        let rest = self.store.add_lot_under(f, (line, good), lot);
        assert_eq!(rest, 0, "one run's seed fits under the store's cap");
    }
}
