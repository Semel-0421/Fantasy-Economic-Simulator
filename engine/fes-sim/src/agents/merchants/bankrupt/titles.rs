//! The merchant titles on the shelf, walked once for a bankruptcy pass instead of once per row.
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::Account;
use std::collections::{BTreeMap, BTreeSet};

/// Lives for one pass over the bankrupt rows. Within it the shelf only gains lots at the end of
/// cells (with new sequences), loses them or changes their units: no title moves in place and no
/// rewind runs, so the cells walked once plus the lots added since answer `has_title` exactly.
#[derive(Default)]
pub(super) struct PassTitles {
    index: Option<(u64, BTreeMap<Account, BTreeSet<usize>>)>,
}

impl PassTitles {
    /// `MarketStore::has_title` for merchant row `merchant`.
    pub(super) fn has_title(&mut self, ctx: &SimContext, merchant: i32) -> bool {
        let markets = ctx.world.get::<MarketStore>();
        let probe = ctx.world.probe();
        let owner = Account::Merchant(merchant);
        let answer = loop {
            if let Some((cutoff, cells)) = &self.index {
                if let Some((found, read)) =
                    markets.holds_title_since(owner, cells.get(&owner), *cutoff)
                {
                    probe.count(Counter::BankruptTitleIndexed, 1);
                    probe.count(Counter::BankruptTitleLotsRead, read);
                    break found;
                }
            }
            probe.count(Counter::BankruptTitleIndexBuilds, 1);
            self.index =
                Some(markets.owner_cell_index(|owner| matches!(owner, Account::Merchant(_))));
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
