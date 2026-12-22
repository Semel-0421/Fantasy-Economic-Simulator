//! H8: what each group sold of each base good, by the scopes the seller stands in.
use super::{reference_value, Fold, Lane, QuarterStats, Scope};
use crate::stats::GoodsRecord;
use fes_core::GoodId;
use std::collections::BTreeMap;

/// Units sold and their value: in the scope's coins, for the world in reference coins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sold {
    pub units: i64,
    pub value: i64,
}

impl Sold {
    pub(crate) fn add(&mut self, other: Self) {
        self.units += other.units;
        self.value += other.value;
    }
}

/// By scope of the seller, base good and group row; -1 for a seller outside every group.
pub type SellerUnits = BTreeMap<(Scope, i32, i32), Sold>;

pub(super) fn merge(into: &mut SellerUnits, from: &SellerUnits) {
    for (&key, &sold) in from {
        into.entry(key).or_default().add(sold);
    }
}

/// The Herfindahl index of the sellers' units, a sole seller being 1,000,000.
pub fn hhi(sellers: impl Iterator<Item = i64>) -> Option<i64> {
    let units: Vec<i128> = sellers.map(i128::from).collect();
    let total: i128 = units.iter().sum();
    (total > 0).then(|| {
        let squares = units.iter().map(|u| (1000 * u / total).pow(2));
        squares.sum::<i128>() as i64
    })
}

impl Fold<'_> {
    pub(super) fn add_seller(&self, stats: &mut QuarterStats, index: usize, entry: &GoodsRecord) {
        let seller = self.party(entry.seller, Lane::Goods, index);
        let own = seller.place.continent;
        let booked = self.journal.goods_currencies.get(&index).copied();
        let currency = booked
            .or(own)
            .or_else(|| self.party(entry.buyer, Lane::Goods, index).place.continent);
        let rates = self.rates(Lane::Goods, index);
        let local = match (currency, own) {
            (Some(from), Some(to)) if from != to => {
                (rates[from as usize] / rates[to as usize]).mul_int(entry.value)
            }
            _ => entry.value,
        };
        let group = self.group_row(entry.seller, Lane::Goods, index);
        let group = group.map_or(-1, |row| row as i32);
        let good = GoodId(entry.good).base_index();
        let mut add = |scope, value| {
            let sold = stats.seller_units.entry((scope, good, group)).or_default();
            sold.add(Sold {
                units: entry.qty,
                value,
            });
        };
        seller.place.scopes().for_each(|scope| add(scope, local));
        add(Scope::World, reference_value(rates, currency, entry.value));
    }
}

#[cfg(test)]
#[path = "sellers_tests.rs"]
mod tests;
