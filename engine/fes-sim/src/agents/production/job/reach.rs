//! How much of an input line's need the cells in its reach offer, and what buying it costs.
use super::{ProductionJob, Spend};
#[cfg(feature = "testing")]
use crate::stats::Account;
use fes_core::GoodId;

impl ProductionJob<'_> {
    /// Units of line `k` on offer in its own cell and the markets above it, which a facility may
    /// buy from after its store (12.4).
    #[cfg(feature = "testing")]
    fn reach_stock(&self, f: usize, k: usize) -> i64 {
        self.lines
            .inputs(k)
            .map(|(_, c, _)| self.available(f, c))
            .sum::<i64>()
    }

    /// `reach_stock(f, k) < need`, reading cells only until they cover the need (a cell never
    /// offers fewer than zero units).
    pub(super) fn reach_short(&self, f: usize, k: usize, need: i64) -> bool {
        let mut reach = 0;
        let short = self.lines.inputs(k).all(|(_, c, _)| {
            reach += self.available(f, c);
            reach < need
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            short,
            self.reach_stock(f, k) < need,
            "the early stop must agree"
        );
        short
    }

    /// `spend_on` when `reach_stock` covers `need`, reading each cell's stock once and no cell
    /// after the need is met: no lot offers fewer than zero units (a hold never exceeds its lot),
    /// so the cells after it could not take the reach back under the need.
    pub(super) fn spend_in_reach(&self, f: usize, k: usize, need: i64) -> Option<Spend> {
        self.spend_in_reach_seen(f, k, need, |_| {})
    }

    /// `spend_in_reach`, telling `seen` every cell whose stock it reads, in reading order.
    pub(super) fn spend_in_reach_seen(
        &self,
        f: usize,
        k: usize,
        need: i64,
        mut seen: impl FnMut(usize),
    ) -> Option<Spend> {
        let (mut reach, mut left, mut spend) = (0, need, Spend::default());
        for (good, cell, haul) in self.lines.inputs(k) {
            if left == 0 {
                break;
            }
            seen(cell);
            let (others, owned) = self.on_offer(f, cell);
            reach += others + owned;
            let units = left.min(others + owned);
            if units > 0 {
                spend.pay += (units - owned.min(units)) * i64::from(self.markets.price[cell]);
                spend.haul += units * i64::from(haul);
                spend.lowest = spend.lowest.min(GoodId(good).grade());
                left -= units;
            }
        }
        let spend = (reach >= need).then_some(spend);
        #[cfg(feature = "testing")]
        assert_eq!(
            spend,
            (self.reach_stock(f, k) >= need).then(|| self.spend_on(f, k, need)),
            "the fused reading must match the reach test and the spend"
        );
        spend
    }

    /// What `need` units of line `k` cost: the own cell first, then each market above it, nearest
    /// first, each as far as it holds. The caller has checked `reach_stock(k) >= need`.
    #[cfg(feature = "testing")]
    fn spend_on(&self, f: usize, k: usize, need: i64) -> Spend {
        let mut spend = Spend::default();
        self.draw(f, k, need, |good, cell, units, haul| {
            let owned = i64::from(self.markets.owned_by(cell, Account::Facility(f as i32)));
            spend.pay += (units - owned.min(units)) * i64::from(self.markets.price[cell]);
            spend.haul += units * i64::from(haul);
            spend.lowest = spend.lowest.min(GoodId(good).grade());
        });
        spend
    }

    /// Splits `need` units over line `k`'s cells in buying order, calling
    /// `each(good, cell, units, haul)`.
    #[cfg(feature = "testing")]
    fn draw(&self, f: usize, k: usize, need: i64, mut each: impl FnMut(i32, usize, i64, i32)) {
        let mut left = need;
        for (good, c, haul) in self.lines.inputs(k) {
            if left == 0 {
                return;
            }
            let units = left.min(self.available(f, c));
            if units > 0 {
                each(good, c, units, haul);
                left -= units;
            }
        }
    }
}
