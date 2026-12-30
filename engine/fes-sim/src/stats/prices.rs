//! Weekly price evidence. Outlet/grade pairs follow the immutable market layout in the save.
use super::aggregate::{Scope, QUARTER_HISTORY};
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::MarketStore;
use crate::parallel::ForkJoin;
use crate::probe::{Counter, Probe};
use crate::world::NodeTable;
use fes_core::{Fx, WorldLevel};
use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;

/// Raw annual basket indices for measurement reports. A missing base has no index.
pub fn annual_indices(ctx: &crate::SimContext, year: i32) -> BTreeMap<Scope, i128> {
    super::office::price_index::second_year_indices(ctx, ctx.services.get::<NodeTable>(), (year, 0))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceCellTotals {
    /// Sum of positive end-of-week quotes, in the outlet's local coins.
    pub quote_sum: i64,
    /// Same quotes in Q16 reference coins, converted before aggregation at each weekly rate.
    pub reference_quote_sum_q16: i128,
    pub available_quote_sum: i64,
    pub available_reference_quote_sum_q16: i128,
    pub quoted_weeks: u32,
    pub available_weeks: u32,
    /// Exact accumulated demand removed by repricing (includes non-household demand).
    pub settled_demand: i64,
    /// Pending units just before/after the period. -1 denotes an unknown legacy opening.
    pub opening_pending: i32,
    pub closing_pending: i32,
}

impl PriceCellTotals {
    /// Includes pending orders across period boundaries. Redirected purchases can
    /// remove earlier demand from the original outlet.
    pub fn net_market_demand(&self) -> Option<i64> {
        (self.opening_pending >= 0).then(|| {
            self.settled_demand + i64::from(self.closing_pending) - i64::from(self.opening_pending)
        })
    }

    fn add_later(&mut self, later: &Self) {
        self.quote_sum += later.quote_sum;
        self.reference_quote_sum_q16 += later.reference_quote_sum_q16;
        self.available_quote_sum += later.available_quote_sum;
        self.available_reference_quote_sum_q16 += later.available_reference_quote_sum_q16;
        self.quoted_weeks += later.quoted_weeks;
        self.available_weeks += later.available_weeks;
        self.settled_demand += later.settled_demand;
        self.closing_pending = later.closing_pending;
    }
}

/// Outlet and exact grade cell for each retained observation, in storage order.
pub fn price_cells(markets: &MarketStore) -> impl Iterator<Item = (usize, usize)> + '_ {
    (0..markets.market_count())
        .flat_map(move |market| market_cells(markets, market).map(move |cell| (market, cell)))
}

/// The retained cells of one market, in storage order: those of every consumer good, in trade or
/// not, so that their number never changes (era change T3).
fn market_cells(markets: &MarketStore, market: usize) -> impl Iterator<Item = usize> + '_ {
    let first = markets.market_cell_start[market] as usize;
    let stop = first + markets.market_cell_count[market] as usize;
    (first..stop)
        .filter(move |&cell| markets.good_full_demand[markets.cell_good[cell] as usize] > 0)
}

/// Markets per chunk of the weekly price reading.
const MARKET_CHUNK: usize = 64;

/// One cell's end-of-week reading; `quote` holds the quote, its reference value and whether
/// the cell had units for its demand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WeekRead {
    settled: i64,
    closing_pending: i32,
    quote: Option<(i64, i128, bool)>,
}

fn read_cell(
    nodes: &NodeTable,
    markets: &MarketStore,
    rates: &[Fx],
    due: &[bool; WorldLevel::COUNT],
    market: usize,
    cell: usize,
) -> WeekRead {
    let settled = if due[nodes.level[market] as usize] {
        i64::from(markets.cleared_demand[cell])
    } else {
        0
    };
    let closing_pending = markets.demand[cell].saturating_add(markets.sold_owned[cell]);
    let quote = i64::from(markets.price[cell]);
    let quote = (quote > 0).then(|| {
        let rate = rates[nodes.continent[market] as usize];
        let available = i64::from(markets.stock[cell])
            + i64::from(markets.supply[cell])
            + i64::from(markets.owned_units(cell))
            > i64::from(markets.demand[cell]);
        (quote, i128::from(quote) * i128::from(rate.raw()), available)
    });
    WeekRead {
        settled,
        closing_pending,
        quote,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PricePeriod {
    pub year: i32,
    pub quarter: u8,
    pub weeks: u32,
    pub cells: Vec<PriceCellTotals>,
    /// Delivered quantities by (resident node, selling market, good/grade).
    /// These are physical units. Household cash and pooled luxury tax settle separately.
    pub deliveries: BTreeMap<(i32, i32, i32), i64>,
}

impl PricePeriod {
    pub(super) fn complete_basket(&self) -> bool {
        self.weeks == WEEKS_PER_YEAR as u32
            && self.cells.iter().all(|cell| cell.opening_pending >= 0)
    }

    fn add_later(&mut self, later: &Self) {
        self.weeks += later.weeks;
        for (total, next) in self.cells.iter_mut().zip(&later.cells) {
            total.add_later(next);
        }
        for (&key, &quantity) in &later.deliveries {
            *self.deliveries.entry(key).or_default() += quantity;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasketYear {
    pub year: i32,
    pub period: PricePeriod,
    /// Index in the previous basket at the join. Missing scopes start at 10,000.
    pub link: BTreeMap<Scope, i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceEvidence {
    pub current: PricePeriod,
    pub quarters: VecDeque<PricePeriod>,
    pub yearly: VecDeque<PricePeriod>,
    pub first_quarter: Option<PricePeriod>,
    pub baskets: Vec<BasketYear>,
}

fn opening_demand(previous: Option<&PricePeriod>, index: usize, turn: i32) -> i32 {
    match previous {
        Some(previous) => previous.cells[index].closing_pending,
        None if turn == 0 => 0,
        None => -1,
    }
}

impl PriceEvidence {
    pub(crate) fn record_delivery(&mut self, resident: i32, market: i32, good: i32, qty: i64) {
        if qty > 0 {
            *self
                .current
                .deliveries
                .entry((resident, market, good))
                .or_default() += qty;
        }
    }

    pub(crate) fn observe_week(
        &mut self,
        clock: &SimClock,
        nodes: &NodeTable,
        markets: &MarketStore,
        rates: &[Fx],
        due: [bool; WorldLevel::COUNT],
        (fork, probe): (ForkJoin, &Probe),
    ) {
        let period = &mut self.current;
        let first_week = period.weeks == 0;
        period.year = clock.year() + 1;
        period.quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
        period.weeks += 1;
        if first_week {
            period
                .cells
                .reserve_exact(self.quarters.back().map_or(0, |p| p.cells.len()));
        }
        let read = |range: Range<usize>| {
            (range.start..range.end)
                .flat_map(|market| market_cells(markets, market).map(move |cell| (market, cell)))
                .map(|(market, cell)| read_cell(nodes, markets, rates, &due, market, cell))
                .collect::<Vec<_>>()
        };
        // Markets are read on several threads and joined in market order: the serial cell order.
        let week = fork.flat_map_ranges(probe, 0..markets.market_count(), MARKET_CHUNK, read);
        #[cfg(feature = "testing")]
        assert_eq!(
            week,
            price_cells(markets)
                .map(|(market, cell)| read_cell(nodes, markets, rates, &due, market, cell))
                .collect::<Vec<_>>(),
            "the parallel price reading is the serial one"
        );
        probe.count(Counter::PriceCellsObserved, week.len() as u64);
        for (index, read) in week.into_iter().enumerate() {
            if first_week {
                let opening = opening_demand(self.quarters.back(), index, clock.turn);
                period.cells.push(PriceCellTotals {
                    opening_pending: opening,
                    ..Default::default()
                });
            }
            let obs = &mut period.cells[index];
            obs.settled_demand += read.settled;
            obs.closing_pending = read.closing_pending;
            let Some((quote, reference, available)) = read.quote else {
                continue;
            };
            obs.quoted_weeks += 1;
            obs.quote_sum += quote;
            obs.reference_quote_sum_q16 += reference;
            if available {
                obs.available_weeks += 1;
                obs.available_quote_sum += quote;
                obs.available_reference_quote_sum_q16 += reference;
            }
        }
        if clock.is_quarter_end() {
            self.close_quarter();
        }
    }

    fn close_quarter(&mut self) {
        let period = std::mem::take(&mut self.current);
        let (year, quarter) = (period.year, period.quarter);
        if year == 1 && quarter == 1 && period.weeks == WEEKS_PER_QUARTER as u32 {
            self.first_quarter = Some(period.clone());
        }
        self.quarters.push_back(period);
        if self.quarters.len() > QUARTER_HISTORY {
            let mut expired = self
                .quarters
                .pop_front()
                .expect("history exceeds its limit");
            expired.cells.clear();
            self.current.cells = expired.cells;
        }
        if quarter == 4 {
            let mut parts = self.quarters.iter().filter(|part| part.year == year);
            let mut annual = parts
                .next()
                .expect("just inserted the closing quarter")
                .clone();
            annual.quarter = 0;
            for part in parts {
                annual.add_later(part);
            }
            if year == 2 && annual.complete_basket() {
                self.baskets.push(BasketYear {
                    year,
                    period: annual.clone(),
                    link: BTreeMap::new(),
                });
            }
            super::aggregate::push_year(&mut self.yearly, annual);
        }
    }

    pub(crate) fn valid_for(&self, markets: Option<&MarketStore>, continents: usize) -> bool {
        let Some(markets) = markets else {
            return self == &Self::default();
        };
        let count = price_cells(markets).count();
        let valid = |period: &PricePeriod, annual: bool| {
            let max_weeks = if annual {
                WEEKS_PER_YEAR
            } else {
                WEEKS_PER_QUARTER
            } as u32;
            let max_demand = i64::from(i32::MAX) * i64::from(period.weeks);
            (1..=i32::MAX / WEEKS_PER_YEAR + 1).contains(&period.year)
                && (if annual {
                    period.quarter == 0
                } else {
                    (1..=4).contains(&period.quarter)
                })
                && (1..=max_weeks).contains(&period.weeks)
                && period.cells.len() == count
                && period.cells.iter().all(|c| {
                    c.available_weeks <= c.quoted_weeks
                        && c.quoted_weeks <= period.weeks
                        && c.quote_sum >= i64::from(c.quoted_weeks)
                        && c.quote_sum <= i64::from(i32::MAX) * i64::from(c.quoted_weeks)
                        && c.available_quote_sum >= i64::from(c.available_weeks)
                        && c.available_quote_sum
                            <= i64::from(i32::MAX) * i64::from(c.available_weeks)
                        && c.available_quote_sum <= c.quote_sum
                        && c.reference_quote_sum_q16
                            <= i128::from(c.quote_sum) * i128::from(i64::MAX)
                        && c.available_reference_quote_sum_q16
                            <= i128::from(c.available_quote_sum) * i128::from(i64::MAX)
                        && (0..=c.reference_quote_sum_q16)
                            .contains(&c.available_reference_quote_sum_q16)
                        && (c.quoted_weeks != 0 || c.reference_quote_sum_q16 == 0)
                        && (c.available_weeks != 0 || c.available_reference_quote_sum_q16 == 0)
                        && (0..=max_demand).contains(&c.settled_demand)
                        && c.opening_pending >= -1
                        && c.closing_pending >= 0
                })
                && period
                    .deliveries
                    .iter()
                    .all(|(&(resident, market, good), &qty)| {
                        (0..markets.market_count() as i32).contains(&resident)
                            && (0..markets.market_count() as i32).contains(&market)
                            && (0..markets.good_base_demand.len() as i32).contains(&good)
                            && markets.try_find_cell(market as usize, good).is_some()
                            && qty > 0
                    })
        };
        let key = |p: &PricePeriod| (p.year, p.quarter);
        (self.current == PricePeriod::default()
            || (valid(&self.current, false)
                && self.current.weeks < WEEKS_PER_QUARTER as u32
                && self
                    .quarters
                    .back()
                    .is_none_or(|last| key(last) < key(&self.current))))
            && super::aggregate::valid_history(&self.quarters, &self.yearly, valid, key)
            && self.first_quarter.as_ref().is_none_or(|p| {
                valid(p, false) && key(p) == (1, 1) && p.weeks == WEEKS_PER_QUARTER as u32
            })
            && self.valid_baskets(markets.market_count(), continents, valid)
    }

    fn valid_baskets(
        &self,
        nodes: usize,
        continents: usize,
        valid: impl Fn(&PricePeriod, bool) -> bool,
    ) -> bool {
        self.baskets
            .first()
            .is_none_or(|b| b.year == 2 && b.link.is_empty())
            && self
                .baskets
                .windows(2)
                .all(|pair| pair[0].year < pair[1].year)
            && self.baskets.iter().all(|b| {
                b.year == b.period.year
                    && valid(&b.period, true)
                    && b.period.complete_basket()
                    && b.link
                        .iter()
                        .all(|(&scope, &index)| index >= 0 && scope.exists(nodes, continents))
            })
    }
}

#[cfg(test)]
#[path = "prices_tests.rs"]
mod tests;
