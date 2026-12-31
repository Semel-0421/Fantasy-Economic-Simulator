//! Fixed outlet/grade Laspeyres indices from end-of-week posted prices, including stockouts.
use super::{QuarterStats, Scope, TableView};
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::stats::prices::{price_cells, BasketYear, PricePeriod};
use crate::stats::series::demand_moments::scopes;
use crate::world::NodeTable;
use crate::SimContext;
use fes_core::WorldLevel;
use std::collections::BTreeMap;

/// The observed prices of a year (quarter 0) or a quarter in which every week was seen.
fn complete_period(ctx: &SimContext, year: i32, quarter: u8) -> Option<&PricePeriod> {
    let prices = &ctx.world.price_evidence;
    let (records, weeks) = if quarter == 0 {
        (&prices.yearly, WEEKS_PER_YEAR)
    } else {
        (&prices.quarters, WEEKS_PER_QUARTER)
    };
    let mut records = records.iter();
    let period = records.find(|p| p.year == year && p.quarter == quarter)?;
    (period.weeks == weeks as u32).then_some(period)
}

fn inside(nodes: &NodeTable, scope: Scope, node: i32) -> bool {
    match scope {
        Scope::World => true,
        Scope::Continent(id) => nodes.continent[node as usize] == id,
        Scope::Nation(id) => nodes.ancestor_at(node, WorldLevel::Nation) == id,
        Scope::Region(id) => nodes.ancestor_at(node, WorldLevel::Region) == id,
    }
}

/// A later basket prices only periods after the year in which the series join.
fn basket_at(ctx: &SimContext, year: i32) -> Option<&BasketYear> {
    ctx.world
        .price_evidence
        .baskets
        .iter()
        .rev()
        .find(|b| b.year < year || b.year == 2)
}

fn periods(
    ctx: &SimContext,
    (year, quarter): (i32, u8),
) -> Option<(&BasketYear, &PricePeriod, &MarketStore)> {
    let current = complete_period(ctx, year, quarter)?;
    if year < 2 || year == 2 && (1..4).contains(&quarter) {
        return None;
    }
    let base = basket_at(ctx, year)?;
    Some((base, current, ctx.world.try_get::<MarketStore>()?))
}

pub(in crate::stats) fn capture_basket(ctx: &mut SimContext, year: i32) {
    let prices = &ctx.world.price_evidence;
    let Some(period) = prices.yearly.back() else {
        return;
    };
    if period.year != year
        || !period.complete_basket()
        || prices.baskets.last().is_none_or(|b| b.year >= year)
    {
        return;
    }
    let nodes = ctx.services.get::<NodeTable>();
    let link = second_year_indices(ctx, nodes, (year, 0))
        .into_iter()
        .filter_map(|(scope, index)| Some((scope, i64::try_from(index).ok()?)))
        .collect();
    let basket = BasketYear {
        year,
        period: period.clone(),
        link,
    };
    ctx.world.price_evidence.baskets.push(basket);
}

impl BasketYear {
    fn linked(&self, scope: Scope, index: i128) -> Option<i128> {
        match self.link.get(&scope) {
            Some(&link) => Some(index.checked_mul(i128::from(link))? / 10_000),
            None => Some(index),
        }
    }
}

/// The units the cell's market asked for in the base period.
fn demand(base: &PricePeriod, cell: usize) -> Option<i128> {
    let demand = base
        .cells
        .get(cell)
        .and_then(|cell| cell.net_market_demand());
    demand.map(i128::from)
}

/// The index linked back to year 2, base 10000, of a year (quarter 0) or a quarter.
fn second_year_index(
    ctx: &SimContext,
    nodes: &NodeTable,
    scope: Scope,
    period: (i32, u8),
) -> Option<i128> {
    let (basis, current, markets) = periods(ctx, period)?;
    let base = &basis.period;
    let cells = price_cells(markets).enumerate();
    let cells = cells.filter(|&(_, (outlet, _))| inside(nodes, scope, outlet as i32));
    let weights = cells.map(|(i, _)| (i, demand(base, i)));
    basis.linked(
        scope,
        fixed_index(base, current, weights, scope == Scope::World)?,
    )
}

#[cfg(feature = "testing")]
pub(crate) fn world_index(ctx: &SimContext, nodes: &NodeTable, period: (i32, u8)) -> Option<i128> {
    second_year_index(ctx, nodes, Scope::World, period)
}

/// The same for every scope with an index, in one pass over the markets.
pub(in crate::stats) fn second_year_indices(
    ctx: &SimContext,
    nodes: &NodeTable,
    period: (i32, u8),
) -> BTreeMap<Scope, i128> {
    let Some((basis, current, markets)) = periods(ctx, period) else {
        return BTreeMap::new();
    };
    let base = &basis.period;
    // None once a cell of the scope has no quote or no known demand.
    let mut baskets = BTreeMap::<Scope, Option<Basket>>::new();
    for (i, (outlet, _)) in price_cells(markets).enumerate() {
        let weight = demand(base, i);
        for scope in scopes(nodes, outlet as i32) {
            let reference = scope == Scope::World;
            let basket = baskets
                .entry(scope)
                .or_insert_with(|| Some(Basket::default()));
            *basket = basket.and_then(|basket| basket.with((base, current), i, weight, reference));
        }
    }
    let index = |(scope, basket): (Scope, Option<Basket>)| {
        let index = basket?.index(base.weeks, current.weeks)?;
        Some((scope, basis.linked(scope, index)?))
    };
    baskets.into_iter().filter_map(index).collect()
}

pub(super) fn table(
    ctx: &SimContext,
    nodes: &NodeTable,
    scope: Scope,
    observation: &QuarterStats,
) -> Option<TableView> {
    let prices = &ctx.world.price_evidence;
    let markets = ctx.world.try_get::<MarketStore>()?;
    let current = complete_period(ctx, observation.year, observation.quarter)?;
    let inside = |node| inside(nodes, scope, node);
    let mut rows = Vec::new();
    let cells: Vec<_> = price_cells(markets).collect();
    if let Some(base) = &prices.first_quarter {
        let mut deliveries = BTreeMap::<(usize, i32), i128>::new();
        let mut comparable = true;
        for (&(resident, outlet, good), &qty) in &base.deliveries {
            if !inside(resident) {
                continue;
            }
            if qty > 0
                && scope != Scope::World
                && nodes.continent[resident as usize] != nodes.continent[outlet as usize]
            {
                comparable = false;
                break;
            }
            *deliveries.entry((outlet as usize, good)).or_default() += i128::from(qty);
        }
        let weights = cells.iter().enumerate().filter_map(|(i, &(outlet, cell))| {
            deliveries
                .remove(&(outlet, markets.cell_good[cell]))
                .map(|qty| (i, Some(qty)))
        });
        let index = fixed_index(base, current, weights, scope == Scope::World);
        if let Some(index) = index.filter(|_| comparable && deliveries.is_empty()) {
            rows.push(("첫 분기 가계 구매 바구니".into(), vec![index]));
        }
    }
    let year = (observation.year, observation.quarter);
    if let Some(index) = second_year_index(ctx, nodes, scope, year) {
        let base_year = basket_at(ctx, observation.year)?.year;
        rows.push((format!("{base_year}년 차 시장 수요 바구니"), vec![index]));
    }
    (!rows.is_empty()).then_some(TableView {
        columns: vec!["게시가격 지수(기준 10000)"],
        rows,
    })
}

/// What a basket costs in the base period and in the current one, summed over their weeks.
#[derive(Clone, Copy, Default)]
struct Basket {
    opening: i128,
    closing: i128,
}

impl Basket {
    /// The basket with `weight` units of a cell; none without their quotes in both periods.
    fn with(
        self,
        (base, current): (&PricePeriod, &PricePeriod),
        cell: usize,
        weight: Option<i128>,
        reference: bool,
    ) -> Option<Self> {
        let qty = weight.filter(|&qty| qty >= 0)?;
        if qty == 0 {
            return Some(self);
        }
        let cost = |period: &PricePeriod| {
            let cell = period.cells.get(cell)?;
            if cell.quoted_weeks != period.weeks {
                return None;
            }
            let sum = if reference {
                cell.reference_quote_sum_q16
            } else {
                i128::from(cell.quote_sum)
            };
            (sum > 0).then_some(sum)?.checked_mul(qty)
        };
        Some(Self {
            opening: self.opening.checked_add(cost(base)?)?,
            closing: self.closing.checked_add(cost(current)?)?,
        })
    }

    fn index(self, base_weeks: u32, weeks: u32) -> Option<i128> {
        self.closing
            .checked_mul(i128::from(base_weeks))?
            .checked_mul(10_000)?
            .checked_div(self.opening.checked_mul(i128::from(weeks))?)
    }
}

fn fixed_index(
    base: &PricePeriod,
    current: &PricePeriod,
    mut weights: impl Iterator<Item = (usize, Option<i128>)>,
    reference: bool,
) -> Option<i128> {
    let basket = weights.try_fold(Basket::default(), |basket, (cell, weight)| {
        basket.with((base, current), cell, weight, reference)
    });
    basket?.index(base.weeks, current.weeks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::prices::PriceCellTotals;

    fn period(year: i32, quarter: u8, prices: [i64; 2], rate: i64) -> PricePeriod {
        let weeks = if quarter == 0 { 52 } else { 13 };
        let cell = |price| PriceCellTotals {
            quote_sum: price * weeks,
            reference_quote_sum_q16: i128::from(price * weeks * rate) << 16,
            quoted_weeks: if price == 0 { 0 } else { weeks as u32 },
            settled_demand: i64::from(price != 0),
            ..Default::default()
        };
        PricePeriod {
            year,
            quarter,
            weeks: weeks as u32,
            cells: prices.map(cell).into(),
            ..Default::default()
        }
    }

    fn bread_and_soap() -> crate::Simulation {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        let mut markets = MarketStore::new(1, 2, 2);
        markets.market_cell_count[0] = 2;
        markets.cell_good = vec![0, 1];
        markets.good_full_demand.fill(1);
        *world.get_mut::<MarketStore>() = markets;
        let prices = &mut world.price_evidence;
        prices.yearly = [period(2, 0, [100, 0], 1), period(4, 0, [200, 200], 2)].into();
        prices.baskets.push(BasketYear {
            year: 2,
            period: prices.yearly[0].clone(),
            link: BTreeMap::new(),
        });
        sim
    }

    #[test]
    fn a_new_basket_joins_without_a_step() {
        let mut sim = bread_and_soap();
        let ctx = sim.context_mut();
        capture_basket(ctx, 4);
        // The new basket still costs 400, even though bread alone is dearer.
        ctx.world
            .price_evidence
            .yearly
            .push_back(period(5, 0, [300, 100], 2));
        let nodes = ctx.services.get::<NodeTable>();
        let local = Scope::Continent(nodes.continent[0]);
        for year in [4, 5] {
            let all = second_year_indices(ctx, nodes, (year, 0));
            for (scope, index) in [(Scope::World, 40_000), (local, 20_000)] {
                assert_eq!(all[&scope], index);
                assert_eq!(second_year_index(ctx, nodes, scope, (year, 0)), Some(index));
            }
        }
    }

    #[test]
    fn a_new_good_counts_after_the_link() {
        let mut sim = bread_and_soap();
        let ctx = sim.context_mut();
        capture_basket(ctx, 4);
        let prices = &mut ctx.world.price_evidence;
        prices.quarters.push_back(period(4, 4, [200, 100], 2));
        let mut fifth = period(5, 0, [200, 100], 2);
        fifth.cells[1].settled_demand = 2;
        prices.yearly.push_back(fifth);
        capture_basket(ctx, 5);
        // One bread and two soaps still cost 400 after the second join.
        ctx.world
            .price_evidence
            .yearly
            .push_back(period(6, 0, [100, 150], 2));
        let nodes = ctx.services.get::<NodeTable>();
        let index = |p| second_year_index(ctx, nodes, Scope::World, p);
        assert_eq!(index((4, 4)), Some(40_000));
        assert_eq!(index((5, 0)), Some(30_000));
        assert_eq!(index((6, 0)), Some(30_000));
    }

    #[test]
    fn a_scope_without_an_old_index_starts_at_par() {
        let mut sim = bread_and_soap();
        let ctx = sim.context_mut();
        ctx.world.price_evidence.baskets[0].period.cells[0].reference_quote_sum_q16 = 0;
        capture_basket(ctx, 4);
        ctx.world
            .price_evidence
            .yearly
            .push_back(period(5, 0, [200, 200], 2));
        let nodes = ctx.services.get::<NodeTable>();
        assert_eq!(second_year_index(ctx, nodes, Scope::World, (4, 0)), None);
        let all = second_year_indices(ctx, nodes, (5, 0));
        assert_eq!(all[&Scope::World], 10_000);
        assert_eq!(all[&Scope::Continent(nodes.continent[0])], 20_000);
    }

    #[test]
    fn without_an_era_entered_year_two_stays() {
        let mut sim = bread_and_soap();
        let ctx = sim.context_mut();
        ctx.world
            .price_evidence
            .yearly
            .push_back(period(5, 0, [200, 100], 2));
        let nodes = ctx.services.get::<NodeTable>();
        assert_eq!(
            second_year_index(ctx, nodes, Scope::World, (5, 0)),
            Some(40_000)
        );
    }

    #[test]
    fn fixed_basket_requires_all_weighted_quotes_and_normalizes_period_length() {
        let period = |weeks: u32, prices: [i64; 2]| PricePeriod {
            weeks,
            cells: prices
                .map(|p| PriceCellTotals {
                    quote_sum: p * i64::from(weeks),
                    quoted_weeks: weeks,
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        };
        let base = period(52, [10, 20]);
        let mut current = period(13, [20, 10]);
        let weights = [(0, Some(3)), (1, Some(1))];
        assert_eq!(
            fixed_index(&base, &current, weights.into_iter(), false),
            Some(14_000)
        );
        current.cells[1].quoted_weeks -= 1;
        assert_eq!(
            fixed_index(&base, &current, weights.into_iter(), false),
            None
        );
    }

    #[test]
    fn the_indices_of_one_pass_are_those_of_each_scope() {
        let mut sim = crate::stats::journal_tests::fixture();
        for _ in 0..117 {
            sim.step().unwrap();
        }
        let ctx = sim.context();
        let nodes = ctx.services.get::<NodeTable>();
        for period in [(2, 4), (2, 0), (3, 1)] {
            let all = second_year_indices(ctx, nodes, period);
            assert!(all.len() > 4 && all.contains_key(&Scope::World));
            let held = &ctx
                .world
                .regional_evidence
                .quarters
                .back()
                .unwrap()
                .by_scope;
            for &scope in held.keys() {
                let alone = second_year_index(ctx, nodes, scope, period);
                assert_eq!(all.get(&scope).copied(), alone, "{scope:?} {period:?}");
            }
        }
    }
}
