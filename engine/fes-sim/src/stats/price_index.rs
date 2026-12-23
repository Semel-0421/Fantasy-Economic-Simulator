//! Fixed outlet/grade Laspeyres indices from end-of-week posted prices, including stockouts.
use super::{QuarterStats, Scope, TableView};
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::stats::prices::{price_cells, PricePeriod};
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

/// The year-2 basket and the period to price it in. The basket first exists at the close of that
/// year.
fn second_year(
    ctx: &SimContext,
    (year, quarter): (i32, u8),
) -> Option<(&PricePeriod, &PricePeriod, &MarketStore)> {
    let current = complete_period(ctx, year, quarter)?;
    if year < 2 || year == 2 && (1..4).contains(&quarter) {
        return None;
    }
    let base = ctx.world.price_evidence.second_year.as_ref()?;
    Some((base, current, ctx.world.try_get::<MarketStore>()?))
}

/// The units the cell's market asked for in the base period.
fn demand(base: &PricePeriod, cell: usize) -> Option<i128> {
    let demand = base
        .cells
        .get(cell)
        .and_then(|cell| cell.net_market_demand());
    demand.map(i128::from)
}

/// The index of the year-2 market basket, base 10000, of a year (quarter 0) or a quarter.
fn second_year_index(
    ctx: &SimContext,
    nodes: &NodeTable,
    scope: Scope,
    period: (i32, u8),
) -> Option<i128> {
    let (base, current, markets) = second_year(ctx, period)?;
    let cells = price_cells(markets).enumerate();
    let cells = cells.filter(|&(_, (outlet, _))| inside(nodes, scope, outlet as i32));
    let weights = cells.map(|(i, _)| (i, demand(base, i)));
    fixed_index(base, current, weights, scope == Scope::World)
}

/// The same for every scope with an index, in one pass over the markets.
pub(in crate::stats) fn second_year_indices(
    ctx: &SimContext,
    nodes: &NodeTable,
    period: (i32, u8),
) -> BTreeMap<Scope, i128> {
    let Some((base, current, markets)) = second_year(ctx, period) else {
        return BTreeMap::new();
    };
    let mut weights = BTreeMap::<Scope, Vec<_>>::new();
    for (i, (outlet, _)) in price_cells(markets).enumerate() {
        for scope in scopes(nodes, outlet as i32) {
            weights.entry(scope).or_default().push((i, demand(base, i)));
        }
    }
    let index = |(scope, weights): (Scope, Vec<_>)| {
        let index = fixed_index(base, current, weights.into_iter(), scope == Scope::World);
        Some((scope, index?))
    };
    weights.into_iter().filter_map(index).collect()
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
        rows.push(("2년 차 시장 수요 바구니".into(), vec![index]));
    }
    (!rows.is_empty()).then_some(TableView {
        columns: vec!["게시가격 지수(기준 10000)"],
        rows,
    })
}

fn fixed_index(
    base: &PricePeriod,
    current: &PricePeriod,
    weights: impl Iterator<Item = (usize, Option<i128>)>,
    reference: bool,
) -> Option<i128> {
    let cost = |period: &PricePeriod, i: usize, qty: i128| {
        let cell = period.cells.get(i)?;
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
    let (mut opening, mut closing) = (0_i128, 0_i128);
    for (i, weight) in weights {
        let qty = weight?;
        if qty < 0 {
            return None;
        }
        if qty == 0 {
            continue;
        }
        opening = opening.checked_add(cost(base, i, qty)?)?;
        closing = closing.checked_add(cost(current, i, qty)?)?;
    }
    closing
        .checked_mul(i128::from(base.weeks))?
        .checked_mul(10_000)?
        .checked_div(opening.checked_mul(i128::from(current.weeks))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::prices::PriceCellTotals;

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
}
