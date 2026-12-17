//! The read-only surveys a pricing pass makes before it changes anything: the conversion each
//! currency pair may need (`MarketExchange::new`) and the home-currency offer of every cell. Both
//! read the shelves, the owners' currencies and the contracts only, so ranges of cells are read on
//! several threads (`ForkJoin::map`) and the results are used in cell order on the calling
//! thread, as the single-threaded loop would.
use super::owners::OwnerCurrencies;
use crate::agents::intermediation::agency;
use crate::economy::markets::ShelfOffer;
use crate::economy::settlement::exchange::{CurrencyPair, ExchangeBudget};
use crate::economy::{CurrencyState, MarketStore};
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::{Services, WorldState};
use std::collections::BTreeMap;
use std::ops::Range;

/// Cells one survey piece reads.
const SETUP_CELLS: usize = 4096;
/// Markets one offer piece reads.
const OFFER_MARKETS: usize = 64;

/// What a pass reads of the world, shared by the survey threads.
#[derive(Clone, Copy)]
pub(super) struct Readers<'a> {
    pub world: &'a WorldState,
    pub nodes: &'a NodeTable,
    pub owners: &'a OwnerCurrencies,
    pub markets: &'a MarketStore,
}

impl Readers<'_> {
    /// `lot_owner_currency` of `owner`, read from the pass's table.
    #[inline]
    pub(super) fn currency(&self, owner: Account) -> Option<i32> {
        owner_currency(self.owners, self.world, self.nodes, owner)
    }
}

#[inline]
pub(super) fn owner_currency(
    owners: &OwnerCurrencies,
    world: &WorldState,
    nodes: &NodeTable,
    owner: Account,
) -> Option<i32> {
    let currency = owners.of(owner);
    #[cfg(feature = "testing")]
    assert_eq!(
        currency,
        crate::economy::markets::lot_owner_currency(world, nodes, owner),
        "kept owner currency differs from the tables"
    );
    #[cfg(not(feature = "testing"))]
    let _ = (world, nodes);
    currency
}

/// One foreign lot's part of its pair's conversion: the converted gross value and the units.
type PairAdd = (CurrencyPair, i64, i64);

/// The lots of one range of cells: how many were read, and the foreign ones' parts in shelf
/// order.
struct SetupPart {
    lots: u64,
    adds: Vec<PairAdd>,
}

fn exchange_rate(world: &WorldState, (from, to): CurrencyPair) -> fes_core::Fx {
    world
        .get::<CurrencyState>()
        .rate(from as usize, to as usize)
}

fn survey_cells(r: Readers<'_>, budget: &ExchangeBudget, cells: Range<usize>) -> SetupPart {
    let mut part = SetupPart {
        lots: 0,
        adds: Vec::new(),
    };
    let mut shelf = None;
    for (cell, lot) in r.markets.titled_lots_in(cells) {
        part.lots += 1;
        let market = match shelf {
            Some((last, market)) if last == cell => market,
            _ => r.markets.market_for_cell(cell),
        };
        shelf = Some((cell, market));
        let from = r.nodes.continent[market as usize];
        let Some(to) = r.currency(lot.owner) else {
            continue;
        };
        if from == to {
            continue;
        }
        let pair = (from, to);
        let price = i64::from(r.markets.price[cell]);
        if !agency::listed_at(r.world, &lot, pair.0, price) {
            continue;
        }
        let rate = exchange_rate(r.world, pair);
        let max_source = budget.source_limit(pair, rate);
        let gross = price.max(0) * i64::from(lot.units);
        part.adds.push((
            pair,
            rate.mul_int(gross.min(max_source)),
            i64::from(lot.units),
        ));
    }
    part
}

/// The conversion each currency pair may need this pass: the gross value of every listed lot
/// whose owner's currency is not its shelf's, plus one coin a unit for rounding.
pub(super) fn pair_needs(
    services: &Services,
    r: Readers<'_>,
    budget: &ExchangeBudget,
) -> BTreeMap<CurrencyPair, i64> {
    let probe = r.world.probe();
    let ranges: Vec<Range<usize>> = (0..r.markets.cell_count())
        .step_by(SETUP_CELLS)
        .map(|start| start..(start + SETUP_CELLS).min(r.markets.cell_count()))
        .collect();
    let fork = services.fork_join;
    let mut scratch = vec![(); fork.workers_for(ranges.len())];
    probe.set(Counter::PricingSetupWorkers, scratch.len() as u64);
    let mark = probe.timer();
    let parts = fork.map(probe, &ranges, 1, &mut scratch, |_, _, cells| {
        survey_cells(r, budget, cells.clone())
    });
    probe.stop("pricing/exchange_setup/survey_wall", mark);
    let mut pairs = BTreeMap::<CurrencyPair, i64>::new();
    for part in parts {
        probe.count(Counter::PricingSetupLots, part.lots);
        for (pair, value, units) in part.adds {
            let total = pairs.entry(pair).or_default();
            // Separate fills can round the same gross value differently.
            *total = total.saturating_add(value).saturating_add(units);
        }
    }
    #[cfg(feature = "testing")]
    assert_eq!(
        pairs,
        serial_pair_needs(r.world, r.nodes, r.markets, budget),
        "surveyed pair needs differ from the single pass"
    );
    pairs
}

/// The single-threaded loop `pair_needs` replaces, kept as its shadow check.
#[cfg(feature = "testing")]
fn serial_pair_needs(
    world: &WorldState,
    nodes: &NodeTable,
    markets: &MarketStore,
    budget: &ExchangeBudget,
) -> BTreeMap<CurrencyPair, i64> {
    let mut pairs = BTreeMap::<CurrencyPair, i64>::new();
    for (cell, lot) in markets.titled_lots() {
        let market = markets.market_for_cell(cell);
        let from = nodes.continent[market as usize];
        let Some(pair) = crate::economy::markets::lot_owner_currency(world, nodes, lot.owner)
            .map(|to| (from, to))
        else {
            continue;
        };
        if pair.0 == pair.1 {
            continue;
        }
        if !agency::listed_at(world, &lot, pair.0, i64::from(markets.price[cell])) {
            continue;
        }
        let rate = exchange_rate(world, pair);
        let max_source = budget.source_limit(pair, rate);
        let gross = i64::from(markets.price[cell]).max(0) * i64::from(lot.units);
        let total = pairs.entry(pair).or_default();
        *total = total
            .saturating_add(rate.mul_int(gross.min(max_source)))
            .saturating_add(i64::from(lot.units));
    }
    pairs
}

/// `MarketStore::shelf_offer` of every cell without agency stock, with home-currency sellers
/// eligible, as `(cell, offer)` in cell order. The pass keeps each until it changes the shelf.
pub(super) fn home_offers(services: &Services, r: Readers<'_>) -> Vec<(usize, ShelfOffer)> {
    let probe = r.world.probe();
    let count = r.markets.market_count();
    let ranges: Vec<Range<usize>> = (0..count)
        .step_by(OFFER_MARKETS)
        .map(|start| start..(start + OFFER_MARKETS).min(count))
        .collect();
    let fork = services.fork_join;
    let mut scratch = vec![(); fork.workers_for(ranges.len())];
    let mark = probe.timer();
    let parts = fork.map(probe, &ranges, 1, &mut scratch, |_, _, markets| {
        let mut out = Vec::new();
        for market in markets.clone() {
            let start = r.markets.market_cell_start[market] as usize;
            let end = start + r.markets.market_cell_count[market] as usize;
            let home = r.nodes.continent[market];
            for cell in start..end {
                #[cfg(feature = "testing")]
                assert_eq!(r.markets.market_for_cell(cell), market as i32);
                if r.markets.has_agency_stock(cell) {
                    continue;
                }
                let local = |owner| r.currency(owner) == Some(home);
                out.push((cell, r.markets.shelf_offer(cell, local)));
            }
        }
        r.world
            .probe()
            .count(Counter::PricingOfferPrefilled, out.len() as u64);
        out
    });
    probe.stop("pricing/exchange_setup/offers_wall", mark);
    parts.into_iter().flatten().collect()
}
