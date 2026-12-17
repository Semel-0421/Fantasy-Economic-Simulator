//! One wholesale bid pass: `WholesaleBids::at` for many cells of the same turn, with what stays
//! fixed during the pass looked up instead of recomputed. Other stages keep calling
//! `WholesaleBids::at`; nothing here is shared with them.
use super::{
    wholesale_tax_rates, MarketStore, ShelfTerms, WholesaleBids, WholesaleProjection,
    KIND_WHOLESALER,
};
use crate::agents::demand_forecast::{RetailProjection, RetailRegions, RetailScratch};
use crate::agents::intermediation::tax::NationalTaxRate;
use crate::agents::GroupTable;
use crate::economy::pricing::demand::CurveMemo;
use crate::probe::Counter;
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
pub(crate) struct WholesaleBidScratch<'a> {
    retail: RetailScratch<'a>,
    tax: IntMap<i32, DealerTax>,
    /// The cells of the node in hand that have a retail queue, waiting for their schedule.
    queued: Vec<(usize, i32, RetailProjection)>,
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

    pub(crate) fn scratch<'a>(
        &self,
        ctx: &SimContext,
        curve: &'a mut CurveMemo,
    ) -> WholesaleBidScratch<'a> {
        WholesaleBidScratch {
            retail: RetailScratch::new(ctx, curve),
            tax: IntMap::default(),
            queued: Vec::new(),
        }
    }

    fn own_shelf(&self, node: i32, dealer: i32) -> bool {
        dealer >= 0 && self.first_wholesaler[node as usize] == dealer
    }

    /// `WholesaleBids::at` for every cell of `node`, a target of the pass, in cell order.
    pub(crate) fn node_bids(
        &self,
        ctx: &SimContext,
        scratch: &mut WholesaleBidScratch<'_>,
        node: i32,
        dealer: i32,
        bids: &mut impl Extend<(usize, WholesaleBids)>,
    ) {
        let Some(groups) = ctx.world.try_get::<GroupTable>() else {
            return;
        };
        if groups.blocks_new_business(dealer) {
            return;
        }
        let markets = ctx.world.get::<MarketStore>();
        let start = markets.market_cell_start[node as usize] as usize;
        let end = start + markets.market_cell_count[node as usize] as usize;
        let probe = ctx.world.probe();
        probe.count(Counter::WholesaleCells, (end - start) as u64);
        let mark = probe.timer();
        let mut queued = std::mem::take(&mut scratch.queued);
        for cell in start..end {
            let capacity = markets.consign_room(cell);
            if markets.price[cell] <= 1 || capacity <= 0 {
                continue;
            }
            probe.count(Counter::WholesaleProjections, 1);
            let retail = self
                .regions
                .projection(ctx, &mut scratch.retail, node, cell);
            if retail.queue.units > 0 {
                queued.push((cell, capacity, retail));
            }
        }
        probe.stop("wholesale_bids/retail_queue", mark);
        if !queued.is_empty() {
            let mark = probe.timer();
            probe.count(Counter::WholesaleSchedules, queued.len() as u64);
            #[cfg(feature = "testing")]
            assert_eq!(
                self.own_shelf(node, dealer),
                (0..groups.count())
                    .find(|&group| groups.kind[group] == KIND_WHOLESALER
                        && groups.node[group] == node)
                    == Some(dealer as usize),
                "first wholesaler of node {node}"
            );
            let own_shelf = self.own_shelf(node, dealer);
            let tax = scratch.tax(ctx, dealer);
            bids.extend(queued.drain(..).map(|(cell, capacity, retail)| {
                let shelf = ShelfTerms {
                    own_shelf,
                    initial_rate: tax.initial_rate,
                    rates: &tax.rates,
                    capacity,
                    commission_permille: 0,
                };
                let bids = WholesaleProjection::of(ctx, cell, retail, shelf).schedule(dealer);
                (cell, bids)
            }));
            probe.stop("wholesale_bids/schedule", mark);
        }
        scratch.queued = queued;
    }
}

impl WholesaleBidScratch<'_> {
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

#[cfg(test)]
#[path = "bid_pass_tests.rs"]
mod tests;
