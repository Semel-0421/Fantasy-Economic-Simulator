//! H6: the moments of each good's sales and price by scope, what demand elasticities and safety
//! stocks are read from.
use super::moments::{ln, pair_step, valid_moments};
use crate::clock::WEEKS_PER_YEAR;
use crate::stats::aggregate::{QuarterStats, Scope};
use crate::stats::journal::Lane;
use crate::world::{NodeTable, WorldState};
use fes_core::fxmath::ew_update;
use fes_core::{Fx, GoodId, WorldLevel};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemandMoments {
    /// Quarterly moments of ln units and ln unit value, Q32.
    pub mean_ln_q: i64,
    pub mean_ln_p: i64,
    pub cov: i64,
    pub var_ln_p: i64,
    pub quarters: u8,
    /// Weekly moments of the units sold, raw `Fx`.
    pub mean_units: i64,
    pub var_units: i64,
    /// Weeks observed, at most 52.
    pub weeks: u8,
}

/// By scope of the seller and base good.
pub type DemandBook = BTreeMap<(Scope, i32), DemandMoments>;
type Units = BTreeMap<(Scope, i32), i64>;

/// The scopes the node stands in, the world last.
pub(in crate::stats) fn scopes(nodes: &NodeTable, node: i32) -> impl Iterator<Item = Scope> {
    let place = (node >= 0).then_some(node);
    let above = |level| {
        let node = nodes.ancestor_at(place?, level);
        (node >= 0).then_some(node)
    };
    [
        above(WorldLevel::Region).map(Scope::Region),
        above(WorldLevel::Nation).map(Scope::Nation),
        place.map(|node| Scope::Continent(nodes.continent[node as usize])),
        Some(Scope::World),
    ]
    .into_iter()
    .flatten()
}

/// Units sold in the week by scope of the seller and base good, from the journal's tail.
pub(crate) fn week_units(world: &WorldState, nodes: &NodeTable, week: i32) -> Units {
    let journal = &world.journal;
    let mut units = Units::new();
    let sales = journal.goods().iter().enumerate().rev();
    for (index, sale) in sales.take_while(|(_, sale)| sale.turn == week) {
        let node = journal
            .recorded_node(sale.seller, Lane::Goods, index)
            .unwrap_or_else(|| sale.seller.node(world));
        let good = GoodId(sale.good).base_index();
        for scope in scopes(nodes, node) {
            *units.entry((scope, good)).or_default() += sale.qty;
        }
    }
    units
}

/// A good that sold before and not this week observes zero.
pub(crate) fn observe_week(book: &mut DemandBook, units: &Units, lambda_week: Fx) {
    for &key in units.keys() {
        book.entry(key).or_default();
    }
    for (key, row) in book {
        let sold = units.get(key).copied().unwrap_or(0);
        let sold = Fx::from_raw(sold.saturating_mul(Fx::ONE_RAW));
        let (mean, var) = if row.weeks == 0 {
            (sold, Fx::ZERO)
        } else {
            let (mean, var) = (Fx::from_raw(row.mean_units), Fx::from_raw(row.var_units));
            ew_update(mean, var, sold, lambda_week)
        };
        (row.mean_units, row.var_units) = (mean.raw(), var.raw());
        row.weeks = (row.weeks + 1).min(WEEKS_PER_YEAR as u8);
    }
}

fn saturated(raw: i128) -> Fx {
    Fx::from_raw(i64::try_from(raw).unwrap_or(i64::MAX))
}

pub(crate) fn close_quarter(book: &mut DemandBook, stats: &QuarterStats, lambda_quarter: Fx) {
    let mut totals: BTreeMap<(Scope, i32), (i128, i128)> = BTreeMap::new();
    for (&(scope, good, _), sold) in &stats.seller_units {
        let total = totals.entry((scope, good)).or_default();
        total.0 += i128::from(sold.units);
        total.1 += i128::from(sold.value);
    }
    for (key, (units, value)) in totals {
        let one = i128::from(Fx::ONE_RAW);
        // Nothing sold, or given away: the logarithm of zero would read as a crash.
        if units <= 0 || value * one < units {
            continue;
        }
        let ln_q = ln(saturated(units * one));
        let ln_p = ln(saturated(value * one / units));
        book.entry(key)
            .or_default()
            .observe_quarter(ln_q, ln_p, lambda_quarter);
    }
}

impl DemandMoments {
    fn observe_quarter(&mut self, ln_q: i64, ln_p: i64, lambda: Fx) {
        if self.quarters == 0 {
            (self.mean_ln_q, self.mean_ln_p) = (ln_q, ln_p);
        } else {
            let means = (self.mean_ln_q, self.mean_ln_p);
            ((self.mean_ln_q, self.mean_ln_p), (self.cov, self.var_ln_p)) =
                pair_step(means, (self.cov, self.var_ln_p), (ln_q, ln_p), lambda);
        }
        self.quarters = self.quarters.saturating_add(1);
    }

    pub(crate) fn valid(&self) -> bool {
        let means = [self.mean_ln_q, self.mean_ln_p];
        let unseen = means == [0; 2] && (self.cov, self.var_ln_p) == (0, 0);
        valid_moments(&means, &[self.cov], &[self.var_ln_p])
            && (self.quarters > 0 || unseen)
            && (self.weeks > 0 || (self.mean_units, self.var_units) == (0, 0))
            && self.mean_units >= 0
            && self.var_units >= 0
            && self.weeks <= WEEKS_PER_YEAR as u8
    }
}
