//! Every cell's titled stock (`CellTitles`) as one pricing pass reads it. The pass asks each
//! served cell for its owned units, its agency stock and its households' own lots, and each
//! stepped cell for its owned and physical units; every answer is a search of the lot book. The
//! table reads them once, on several threads, before the pass changes anything, and reads a cell
//! again only when the pass changes its lots (`refresh`): a withdrawal, a purchase or a spoilage
//! changes that cell alone, the pledges on what it sells included, and nothing in the pass
//! changes the reservations, custody or foreign sales the answers also read.
use crate::economy::markets::CellTitles;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::WorldState;

pub(super) struct PassTitles {
    titles: Vec<CellTitles>,
}

/// The account whose own lots a cell's `CellTitles::own` counts: the households of its market.
pub(super) fn cell_owner(world: &WorldState, market: usize) -> Account {
    Account::Households(world.household_account_node(market as i32))
}

impl PassTitles {
    /// The table from the surveyed cells; every other cell holds nothing. It is written into
    /// `buffer`, a former table's memory.
    pub(super) fn new(
        cells: usize,
        surveyed: impl IntoIterator<Item = (usize, CellTitles)>,
        mut buffer: Vec<CellTitles>,
    ) -> Self {
        buffer.clear();
        buffer.resize(cells, CellTitles::default());
        let mut titles = buffer;
        for (cell, read) in surveyed {
            titles[cell] = read;
        }
        Self { titles }
    }

    /// The cell's titles as the lot book holds them now.
    pub(super) fn get(
        &self,
        _world: &WorldState,
        _markets: &MarketStore,
        cell: usize,
    ) -> CellTitles {
        let titles = self.titles[cell];
        #[cfg(feature = "testing")]
        assert_eq!(
            titles,
            _markets.cell_titles(
                cell,
                cell_owner(_world, _markets.market_for_cell(cell) as usize)
            ),
            "kept cell titles differ from the lot book"
        );
        titles
    }

    /// The pass changed the lots of `cell`.
    pub(super) fn refresh(&mut self, world: &WorldState, markets: &MarketStore, cell: usize) {
        let owner = cell_owner(world, markets.market_for_cell(cell) as usize);
        self.titles[cell] = markets.cell_titles(cell, owner);
        world
            .probe()
            .count(crate::probe::Counter::PricingTitlesRefreshed, 1);
    }

    /// The table's memory, for the next pass's table.
    pub(super) fn into_buffer(self) -> Vec<CellTitles> {
        self.titles
    }

    /// Every cell's titles, for a read-only survey on several threads.
    pub(super) fn all(&self) -> &[CellTitles] {
        &self.titles
    }
}
