//! The read-only surveys a pricing pass makes before it changes anything: the conversion each
//! currency pair may need (`MarketExchange::new`), and the titled stock (`PassTitles`) and
//! home-currency offer of every cell, read for the cells with any title only, all from one
//! reading of each cell's lots. It reads the shelves, the owners' currencies and the contracts
//! only, so ranges of markets are read on several threads (`ForkJoin::map_ranges`) and the
//! results are used in cell order on the calling thread, as the single-threaded loops would.
use super::foreign::exchange_rate;
use crate::agents::intermediation::agency;
use crate::economy::markets::{CellTitles, KeptOwnerCurrencies, ShelfOffer};
use crate::economy::settlement::exchange::{CurrencyPair, ExchangeBudget};
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::{Services, WorldState};
use std::collections::BTreeMap;
use std::ops::Range;

/// Markets one survey piece reads.
const SURVEY_MARKETS: usize = 64;

/// What a pass reads of the world, shared by the survey threads.
#[derive(Clone, Copy)]
pub(super) struct Readers<'a> {
    pub world: &'a WorldState,
    pub nodes: &'a NodeTable,
    pub owners: &'a KeptOwnerCurrencies,
    pub markets: &'a MarketStore,
}

/// One foreign lot's part of its pair's conversion: the converted gross value and the units.
type PairAdd = (CurrencyPair, i64, i64);

/// One titled cell as the shelf survey read it: its titles, and its home-currency offer when
/// offers were asked for and it holds no agency stock.
pub(super) type SurveyedCell = (usize, CellTitles, Option<ShelfOffer>);

/// The pass's one reading of the shelves.
pub(super) struct Survey {
    /// The conversion each currency pair may need this pass: the gross value of every listed lot
    /// whose owner's currency is not its shelf's, plus one coin a unit for rounding.
    pub pairs: BTreeMap<CurrencyPair, i64>,
    /// `CellTitles` of every cell with any title, and, with `offers`, `MarketStore::shelf_offer`
    /// of each without agency stock, with home-currency sellers eligible; in cell order. A cell
    /// left out holds nothing: its titles are the default and its offer is empty
    /// (`titled_cells_in`). The pass keeps both until it changes the cell's shelf.
    pub cells: Vec<SurveyedCell>,
}

/// One survey piece: the lots read, the foreign lots' parts in shelf order, and its cells.
#[derive(Default)]
struct Part {
    lots: u64,
    adds: Vec<PairAdd>,
    cells: Vec<SurveyedCell>,
}

/// Reads every titled cell once, on several threads, for the pair needs, the titles and (with
/// `offers`) the home-currency offers. The pieces are joined in cell order, so the pairs add up
/// in the order of the single pass over `titled_lots`.
pub(super) fn survey(
    services: &Services,
    r: Readers<'_>,
    budget: &ExchangeBudget,
    offers: bool,
) -> Survey {
    let probe = r.world.probe();
    let count = r.markets.market_count();
    let fork = services.fork_join;
    let workers = fork.workers_for(count.div_ceil(SURVEY_MARKETS));
    probe.set(Counter::PricingSetupWorkers, workers as u64);
    let mark = probe.timer();
    let parts = fork.map_ranges(probe, 0..count, SURVEY_MARKETS, |markets| {
        survey_markets(r, budget, markets, offers)
    });
    probe.stop("pricing/exchange_setup/survey_wall", mark);
    let mut pairs = BTreeMap::<CurrencyPair, i64>::new();
    let mut cells = Vec::with_capacity(parts.iter().map(|part| part.cells.len()).sum());
    for part in parts {
        probe.count(Counter::PricingSetupLots, part.lots);
        probe.count(Counter::PricingTitledCells, part.cells.len() as u64);
        for (pair, value, units) in part.adds {
            let total = pairs.entry(pair).or_default();
            // Separate fills can round the same gross value differently.
            *total = total.saturating_add(value).saturating_add(units);
        }
        cells.extend(part.cells);
    }
    #[cfg(feature = "testing")]
    {
        assert_eq!(
            pairs,
            serial_pair_needs(r.world, r.nodes, r.markets, budget),
            "surveyed pair needs differ from the single pass"
        );
        serial_shelf_survey(r, offers, &cells);
    }
    Survey { pairs, cells }
}

/// A lot listed for sale in a foreign currency adds what its seller could take out of the exchange.
fn note_foreign_lot(
    r: Readers<'_>,
    budget: &ExchangeBudget,
    (lot, to): (&crate::economy::markets::LotFill, Option<i32>),
    (home, price): (i32, i64),
    adds: &mut Vec<PairAdd>,
) {
    let Some(to) = to.filter(|&to| to != home) else {
        return;
    };
    let pair = (home, to);
    if !agency::listed_at(r.world, lot, pair.0, price) {
        return;
    }
    let rate = exchange_rate(r.world, pair);
    let max_source = budget.source_limit(pair, rate);
    let gross = price.max(0) * i64::from(lot.units);
    adds.push((
        pair,
        rate.mul_int(gross.min(max_source)),
        i64::from(lot.units),
    ));
}

fn survey_markets(
    r: Readers<'_>,
    budget: &ExchangeBudget,
    markets: Range<usize>,
    offers: bool,
) -> Part {
    let mut part = Part::default();
    let Some(last) = markets
        .end
        .checked_sub(1)
        .filter(|&last| last >= markets.start)
    else {
        return part;
    };
    let from = r.markets.market_cell_start[markets.start] as usize;
    let to =
        r.markets.market_cell_start[last] as usize + r.markets.market_cell_count[last] as usize;
    let titled = r.markets.titled_cells_in(from..to);
    let mut next = titled.iter().copied().peekable();
    let currency = |owner: Account| r.owners.of(r.world, r.nodes, owner);
    for market in markets {
        let start = r.markets.market_cell_start[market] as usize;
        let end = start + r.markets.market_cell_count[market] as usize;
        let home = r.nodes.continent[market];
        let owner = super::titles::cell_owner(r.world, market);
        while let Some(cell) = next.next_if(|&cell| cell < end) {
            debug_assert!(cell >= start);
            let price = i64::from(r.markets.price[cell]);
            let (lots, adds) = (&mut part.lots, &mut part.adds);
            let (titles, offer) =
                r.markets
                    .survey_cell(cell, owner, (offers, home), currency, |lot, to| {
                        *lots += 1;
                        note_foreign_lot(r, budget, (lot, to), (home, price), adds);
                    });
            part.cells.push((cell, titles, offer));
        }
    }
    part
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

/// Shadow check: every cell, titled or not, read one at a time as before the survey.
#[cfg(feature = "testing")]
fn serial_shelf_survey(r: Readers<'_>, offers: bool, surveyed: &[SurveyedCell]) {
    let mut next = surveyed.iter().peekable();
    for market in 0..r.markets.market_count() {
        let start = r.markets.market_cell_start[market] as usize;
        let end = start + r.markets.market_cell_count[market] as usize;
        let home = r.nodes.continent[market];
        let owner = super::titles::cell_owner(r.world, market);
        for cell in start..end {
            assert_eq!(r.markets.market_for_cell(cell), market as i32);
            let titles = r.markets.cell_titles(cell, owner);
            let offer = (offers && !r.markets.has_agency_stock(cell)).then(|| {
                let local = |owner| r.owners.of(r.world, r.nodes, owner) == Some(home);
                r.markets.shelf_offer(cell, local)
            });
            let kept = match next.next_if(|kept| kept.0 == cell) {
                Some(kept) => (kept.1, kept.2.clone()),
                None => (
                    CellTitles::default(),
                    offers.then(ShelfOffer::default).filter(|_| !titles.agency),
                ),
            };
            assert_eq!(
                kept,
                (titles, offer),
                "surveyed shelf of cell {cell} differs"
            );
        }
    }
    assert!(
        next.next().is_none(),
        "a surveyed cell lies outside every market"
    );
}
