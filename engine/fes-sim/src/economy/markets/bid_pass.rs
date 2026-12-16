//! One wholesale bid pass: `WholesaleBids::at` for many cells of the same turn, with what stays
//! fixed during the pass looked up instead of recomputed. Other stages keep calling
//! `WholesaleBids::at`; nothing here is shared with them.
use super::{
    wholesale_tax_rates, MarketStore, ShelfTerms, WholesaleBids, WholesaleProjection,
    KIND_WHOLESALER,
};
use crate::agents::demand_forecast::{RetailRegions, RetailScratch};
use crate::agents::intermediation::tax::NationalTaxRate;
use crate::agents::GroupTable;
use crate::type_map::IntMap;
use crate::world::NodeTable;
use crate::SimContext;

/// Read-only data of the pass, built before the first cell.
pub(crate) struct WholesaleBidPass {
    regions: RetailRegions,
    /// Per node: its lowest wholesaler group, or -1.
    first_wholesaler: Vec<i32>,
}

/// What one evaluator carries from cell to cell.
pub(crate) struct WholesaleBidScratch {
    retail: RetailScratch,
    tax: IntMap<i32, DealerTax>,
}

struct DealerTax {
    initial_rate: i32,
    rates: Vec<NationalTaxRate>,
}

impl WholesaleBidPass {
    /// `targets` are the nodes whose cells the pass will price.
    pub(crate) fn build(ctx: &SimContext, targets: &[i32]) -> Self {
        let groups = ctx.world.get::<GroupTable>();
        let mut first_wholesaler = vec![-1; ctx.services.get::<NodeTable>().count()];
        for group in 0..groups.count() {
            if groups.kind[group] != KIND_WHOLESALER {
                continue;
            }
            if let Some(first) = first_wholesaler.get_mut(groups.node[group] as usize) {
                if *first < 0 {
                    *first = group as i32;
                }
            }
        }
        Self {
            regions: RetailRegions::build(ctx, targets),
            first_wholesaler,
        }
    }

    pub(crate) fn scratch(&self, ctx: &SimContext) -> WholesaleBidScratch {
        WholesaleBidScratch {
            retail: RetailScratch::new(ctx),
            tax: IntMap::default(),
        }
    }

    fn own_shelf(&self, node: i32, dealer: i32) -> bool {
        dealer >= 0 && self.first_wholesaler[node as usize] == dealer
    }

    /// `WholesaleBids::at`, for a cell of one of the pass targets.
    pub(crate) fn bids(
        &self,
        ctx: &SimContext,
        scratch: &mut WholesaleBidScratch,
        node: i32,
        cell: usize,
        dealer: i32,
    ) -> Option<WholesaleBids> {
        let markets = ctx.world.get::<MarketStore>();
        let capacity = markets.consign_room(cell);
        let groups = ctx.world.try_get::<GroupTable>()?;
        if groups.blocks_new_business(dealer) {
            return None;
        }
        if markets.price[cell] <= 1 || capacity <= 0 {
            return None;
        }
        let probe = ctx.world.probe();
        let mark = probe.timer();
        let retail = self
            .regions
            .projection(ctx, &mut scratch.retail, node, cell);
        probe.stop("wholesale_bids/retail_queue", mark);
        if retail.queue.units <= 0 {
            return None;
        }
        let mark = probe.timer();
        #[cfg(feature = "testing")]
        assert_eq!(
            self.own_shelf(node, dealer),
            (0..groups.count())
                .find(|&group| groups.kind[group] == KIND_WHOLESALER && groups.node[group] == node)
                == Some(dealer as usize),
            "first wholesaler of node {node}"
        );
        let tax = scratch.tax(ctx, dealer);
        let shelf = ShelfTerms {
            own_shelf: self.own_shelf(node, dealer),
            initial_rate: tax.initial_rate,
            rates: &tax.rates,
            capacity,
            commission_permille: 0,
        };
        let bids = WholesaleProjection::of(ctx, cell, retail, shelf).schedule(dealer);
        probe.stop("wholesale_bids/schedule", mark);
        Some(bids)
    }
}

impl WholesaleBidScratch {
    /// The dealer's tax rates, worked out on the dealer's first schedule of the pass.
    fn tax(&mut self, ctx: &SimContext, dealer: i32) -> &DealerTax {
        let tax = self.tax.entry(dealer).or_insert_with(|| {
            let (initial_rate, rates) = wholesale_tax_rates(ctx, dealer);
            DealerTax {
                initial_rate,
                rates,
            }
        });
        #[cfg(feature = "testing")]
        {
            let (initial_rate, rates) = wholesale_tax_rates(ctx, dealer);
            assert_eq!(
                (tax.initial_rate, &tax.rates),
                (initial_rate, &rates),
                "tax rates of dealer {dealer}"
            );
        }
        tax
    }
}
