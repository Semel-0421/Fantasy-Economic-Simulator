//! The figures of a closed period, from the evidence of the same period, for every scope at once.
use super::gdp::{income, memo, production, Boundary};
use super::money::{money, published_inflation, quantity_check, real_rates, RealRates};
use super::real::{real, ReferencePrices};
use super::{MacroFigures, MacroPeriod};
use crate::agents::FinanceState;
use crate::economy::CurrencyState;
use crate::stats::aggregate::Scope;
use crate::stats::office::price_index::second_year_indices;
use crate::stats::production_accounts::ProductionPeriod;
use crate::stats::regional::RegionalPeriod;
use crate::stats::series::demand_moments::scopes;
use crate::stats::series::StatsSeries;
use crate::world::NodeTable;
use crate::SimContext;
use fes_core::{Fx, WorldLevel};
use std::collections::BTreeMap;

/// The rows of one scope alone, so that a scope is summed without reading the others'.
#[derive(Default)]
struct ScopeRows {
    made: ProductionPeriod,
    paid: Boundary,
}

fn rows_by_scope(
    nodes: &NodeTable,
    made: &ProductionPeriod,
    paid: &Boundary,
) -> BTreeMap<Scope, ScopeRows> {
    let mut result: BTreeMap<Scope, ScopeRows> = BTreeMap::new();
    for (&key, &row) in &made.totals {
        for scope in scopes(nodes, key.0) {
            let rows = result.entry(scope).or_default();
            rows.made.totals.insert(key, row);
        }
    }
    for (&key, &row) in &paid.rows {
        for scope in scopes(nodes, key.0) {
            result.entry(scope).or_default().paid.rows.insert(key, row);
        }
    }
    result
}

impl ReferencePrices {
    /// Compare both bases on the same annual accounts. The older GDP already includes prior joins.
    pub(crate) fn linked(
        year: &ProductionPeriod,
        paid: &Boundary,
        nodes: &NodeTable,
        old: &Self,
    ) -> Self {
        let mut next = Self::from_reference_year(year, nodes);
        for (scope, ScopeRows { made, paid }) in rows_by_scope(nodes, year, paid) {
            let output = production(&made, &paid, nodes, scope);
            let gdp = |base| real(&made, &output, base, nodes, scope).map(|r| r.gdp);
            if let Some((before, after)) = gdp(old).zip(gdp(&next)) {
                next.link.insert(scope, link_ratio(before, after));
            }
        }
        next
    }
}

/// Preserve Q16 amounts when they fit, otherwise cancel common factors first.
fn link_ratio(mut old: i128, mut new: i128) -> (i64, i64) {
    if old.max(new) > i128::from(i64::MAX) {
        let (mut a, mut b) = (old, new);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        old /= a;
        new /= a;
        // shortcut: a larger irreducible pair loses low bits, widen the save fields for exact ratios.
        let shift = old.max(new).ilog2().saturating_sub(62);
        old = (old >> shift).max(1);
        new = (new >> shift).max(1);
    }
    (old as i64, new as i64)
}

/// None when a part of the period was not observed, as after a save of an older version.
pub(super) fn figures(
    ctx: &SimContext,
    series: &StatsSeries,
    (year, quarter): (i32, u8),
) -> Option<MacroPeriod> {
    let world = &ctx.world;
    let nodes = ctx.services.get::<NodeTable>();
    let (production_rows, regional) = (&world.production_evidence, &world.regional_evidence);
    let made = production_rows
        .quarters
        .iter()
        .chain(&production_rows.yearly);
    let held = regional.quarters.iter().chain(&regional.yearly);
    let made = { made }.find(|p| (p.year, p.quarter) == (year, quarter))?;
    let held = { held }.find(|p| (p.year, p.quarter) == (year, quarter))?;
    let paid = series.boundary.period(year, quarter)?;
    if !made.complete() || !held.complete() || paid.weeks != made.weeks {
        return None;
    }
    let mut rows = rows_by_scope(nodes, made, paid);
    let base = series.reference_for(year);
    let prices = second_year_indices(ctx, nodes, (year, quarter));
    let interest = Interest {
        ctx,
        nodes,
        series,
        held,
    };
    let before = before((year, quarter));
    let old_prices = second_year_indices(ctx, nodes, before);
    let before = series.figures.period(before.0, before.1);
    let check = |scope, now: &MacroFigures| {
        let then = before?.by_scope.get(&scope)?;
        let of = |f| -> Option<_> {
            let f: &MacroFigures = f;
            Some((f.money, f.real?, f.production.gdp()))
        };
        let (now, then) = (of(now)?, of(then)?);
        let cpi = prices
            .get(&scope)
            .copied()
            .zip(old_prices.get(&scope).copied());
        quantity_check((&now.0, &now.1, now.2), (&then.0, &then.1, then.2), cpi)
    };
    let scope_figures = |(&scope, totals)| {
        let ScopeRows { made, paid } = rows.remove(&scope).unwrap_or_default();
        let output = production(&made, &paid, nodes, scope);
        let issuer = scope.has_issuer();
        let cpi = prices.get(&scope).copied();
        let mut figures = MacroFigures {
            production: output,
            income: income(&output, &paid, nodes, scope),
            memo: memo(&made, &paid, nodes, scope),
            real: base.and_then(|base| real(&made, &output, base, nodes, scope)),
            money: money(totals, held.weeks, output.gdp(), cpi, issuer),
            rates: interest.rates(scope),
        };
        figures.money.check = check(scope, &figures);
        (scope, figures)
    };
    Some(MacroPeriod {
        year,
        quarter,
        by_scope: held.by_scope.iter().map(scope_figures).collect(),
    })
}

/// The period before in the same ring.
fn before((year, quarter): (i32, u8)) -> (i32, u8) {
    match quarter {
        0 => (year - 1, 0),
        1 => (year - 1, 4),
        _ => (year, quarter - 1),
    }
}

/// The rates as they stand at the close.
struct Interest<'a> {
    ctx: &'a SimContext,
    nodes: &'a NodeTable,
    series: &'a StatsSeries,
    held: &'a RegionalPeriod,
}

/// The mean by weight of the parts that have a figure; none when a sum does not fit.
fn mean(parts: impl Iterator<Item = (Option<Fx>, Option<i128>)>) -> Option<Fx> {
    let (mut sum, mut weights) = (0_i128, 0_i128);
    for (figure, weight) in parts {
        if let Some(figure) = figure {
            let weight = weight?;
            sum = sum.checked_add(i128::from(figure.raw()).checked_mul(weight)?)?;
            weights = weights.checked_add(weight)?;
        }
    }
    let mean = sum.checked_div(weights)?;
    i64::try_from(mean).ok().map(Fx::from_raw)
}

impl Interest<'_> {
    /// Mean M1 of the scope in Q32 reference coins, the weight of its rates.
    fn weight(&self, scope: Scope) -> Option<i128> {
        let Some(totals) = self.held.by_scope.get(&scope) else {
            return Some(0);
        };
        let rates = &self.ctx.world.get::<CurrencyState>().exchange_rate;
        let rate = scope.continent(self.nodes).map(|c| rates[c as usize]);
        let rate = i128::from(rate.unwrap_or(Fx::ONE).raw());
        totals.m1_mean_q16(self.held.weeks).checked_mul(rate)
    }

    fn continents(&self, figure: impl Fn(i32) -> Option<Fx>) -> Option<Fx> {
        let continents = 0..self.nodes.continent_count();
        mean(continents.map(|c| (figure(c), self.weight(Scope::Continent(c)))))
    }

    fn loan(&self, finance: &FinanceState, scope: Scope) -> Option<Fx> {
        let first = self.nodes.level_start(WorldLevel::Nation);
        let nations = finance.loan_rate.iter().enumerate();
        let nations = nations.map(|(n, &rate)| (first + n as i32, Fx::from_raw(rate)));
        let inside = nations.filter(|&(node, _)| scope.holds(self.nodes, node));
        mean(inside.map(|(node, rate)| (Some(rate), self.weight(Scope::Nation(node)))))
    }

    /// For the nations, the continents and the world.
    fn rates(&self, scope: Scope) -> Option<RealRates> {
        let world = &self.ctx.world;
        let finance = world.try_get::<FinanceState>()?;
        let lowest = |c| self.series.rates.lowest(c, self.nodes, world);
        let inflation = |c| published_inflation(finance, c);
        let first = self.nodes.level_start(WorldLevel::Nation);
        let (inflation, loan, bond) = match scope {
            Scope::World => (
                self.continents(inflation),
                self.loan(finance, scope)?,
                self.continents(lowest),
            ),
            Scope::Continent(c) => (inflation(c), self.loan(finance, scope)?, lowest(c)),
            Scope::Nation(node) => {
                let c = self.nodes.continent[node as usize];
                let own = finance.loan_rate.get((node - first) as usize)?;
                (inflation(c), Fx::from_raw(*own), lowest(c))
            }
            Scope::Region(_) => return None,
        };
        real_rates(inflation, loan, bond)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_real_links_keep_positive_weights() {
        let scale = 1_i128 << 95;
        assert_eq!(link_ratio(3 * scale, 5 * scale), (3, 5));
        let (old, new) = link_ratio(scale + 1, scale - 1);
        assert!(old >= new && new > 0);
    }

    /// Ten coins in one week of the quarter are a mean below one coin.
    #[test]
    fn money_under_one_coin_still_weighs() {
        let mut sim = crate::stats::journal_tests::fixture();
        for _ in 0..13 {
            sim.step().unwrap();
        }
        let ctx = sim.context_mut();
        let mut series = std::mem::take(&mut ctx.world.stats_series);
        ctx.world.get_mut::<FinanceState>().published_year = 0;
        series.rates = Default::default();
        let mut held = ctx.world.regional_evidence.quarters.back().unwrap().clone();
        for totals in held.by_scope.values_mut() {
            (totals.outside_sum_q16, totals.demand_sum_q16) = (10 << 16, 0);
        }
        assert_eq!(held.by_scope[&Scope::World].m1_mean_q16(held.weeks), 50_412);
        let interest = Interest {
            ctx,
            nodes: ctx.services.get::<NodeTable>(),
            series: &series,
            held: &held,
        };
        assert!(interest.weight(Scope::Continent(0)) > Some(0));
        assert!(interest.rates(Scope::Continent(0)).is_some());
        assert!(interest.rates(Scope::World).is_some());
    }

    #[test]
    fn a_mean_past_the_range_is_absent() {
        let part = (Some(Fx::from_raw(i64::MAX)), Some(i128::MAX / 2));
        assert_eq!(mean([part, part].into_iter()), None);
    }
}
