//! The merchant titles on the shelf, walked once for a bankruptcy pass instead of once per row.
use crate::context::SimContext;
use crate::economy::markets::OwnerCells;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::Account;

/// Lives for one pass over the bankrupt rows. Within it the shelf only gains lots at the end of
/// cells (with new sequences), loses them or changes their units, and the titles that move in place
/// are of a row already asked about. So the cells walked once plus the lots added since answer
/// `has_title` exactly.
#[derive(Default)]
pub(super) struct BankruptTitles {
    index: Option<OwnerCells>,
}

impl BankruptTitles {
    /// `MarketStore::has_title` for merchant row `merchant`.
    pub(super) fn has_title(&mut self, ctx: &SimContext, merchant: i32) -> bool {
        let markets = ctx.world.get::<MarketStore>();
        let probe = ctx.world.probe();
        let owner = Account::Merchant(merchant);
        let answer = loop {
            if let Some((found, read)) = self
                .index
                .as_ref()
                .and_then(|index| index.has_title(markets, owner))
            {
                probe.count(Counter::BankruptTitleIndexed, 1);
                probe.count(Counter::BankruptTitleLotsRead, read);
                break found;
            }
            probe.count(Counter::BankruptTitleIndexBuilds, 1);
            self.index = Some(markets.owner_cells(|owner| matches!(owner, Account::Merchant(_))));
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            answer,
            markets.has_title(owner),
            "the pass title index must match the full shelf walk for merchant {merchant}"
        );
        answer
    }
}
