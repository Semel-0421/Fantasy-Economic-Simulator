//! One wholesale bid pass: `WholesaleBids::at` for many cells of the same turn, with what stays
//! fixed during the pass looked up instead of recomputed. Other stages keep calling
//! `WholesaleBids::at`; nothing here is shared with them.
//!
//! The pass only reads the context and its nodes do not read each other's results, so
//! `target_bids` prices them on several threads. The rows `wholesale_bids/retail_queue` and
//! `wholesale_bids/schedule` are then CPU time over all workers; `wholesale_bids/parallel_wall`
//! is the elapsed time of the same work.
use super::{wholesale_tax_rates, MarketStore, ShelfTerms, WholesaleBids, WholesaleProjection};
use crate::agents::demand_forecast::{RetailProjection, RetailRegions, RetailScratch};
use crate::agents::groups::KIND_WHOLESALER;
use crate::agents::intermediation::tax::NationalTaxRate;
use crate::agents::trade_books::DealerTerms;
use crate::agents::GroupTable;
use crate::economy::pricing::demand::CurveMemo;
use crate::probe::Counter;
use crate::stats::Account;
use crate::type_map::IntMap;
use crate::world::NodeTable;
use crate::SimContext;

/// Runs of targets per worker in the parallel pass: enough for an even share of the work.
const TARGET_CHUNKS_PER_WORKER: usize = 16;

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
            let first = first_wholesaler.get_mut(groups.node[group] as usize);
            if let Some(first) = first.filter(|first| **first < 0) {
                *first = group as i32;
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

    /// `node_bids` of every target in `targets` order (`dealers` is indexed by node). The nodes
    /// are shared out among `evaluators`, one per worker (`ForkJoin::workers_for` the targets);
    /// an evaluator only remembers what the unchanged world says, so the bids do not depend on
    /// how many there are.
    pub(crate) fn target_bids(
        mut self,
        ctx: &SimContext,
        evaluators: &mut [WholesaleBidScratch<'_>],
        targets: &[i32],
        dealers: &[i32],
    ) -> Vec<(usize, WholesaleBids)> {
        let probe = ctx.world.probe();
        probe.set(Counter::WholesaleWorkers, evaluators.len() as u64);
        let chunk = (targets.len() / (evaluators.len() * TARGET_CHUNKS_PER_WORKER)).max(1);
        if evaluators.len() > 1 {
            let groups = ctx.world.get::<GroupTable>();
            let mut workers: Vec<_> = evaluators.iter_mut().map(|e| &mut e.retail).collect();
            self.regions
                .prepare_orders(ctx, &mut workers, targets, chunk, |node| {
                    !groups.blocks_new_business(dealers[node as usize])
                });
        }
        let mark = probe.timer();
        let node_bids = |scratch: &mut WholesaleBidScratch<'_>, _, &node: &i32| {
            let mut bids = Vec::new();
            self.node_bids(ctx, scratch, node, dealers[node as usize], &mut bids);
            bids
        };
        // Targets run in node order, a subtree after its root; neighbouring targets ask for the
        // same member cells, so a worker takes a run of them and reuses its orders. Any chunk
        // gives the same bids.
        let by_node = ctx
            .services
            .fork_join
            .map(probe, targets, chunk, evaluators, node_bids);
        probe.stop("wholesale_bids/parallel_wall", mark);
        probe.count(
            Counter::WholesaleQueueSharedReads,
            evaluators.iter().map(|e| e.retail.shared_reads()).sum(),
        );
        by_node.into_iter().flatten().collect()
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
            if markets.price[cell] <= fes_data::money::MOST_PRICE_WITHOUT_BID || capacity <= 0 {
                continue;
            }
            probe.count(Counter::WholesaleProjections, 1);
            if let Some(retail) =
                self.regions
                    .projection_if_sold(ctx, &mut scratch.retail, node, cell)
            {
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
            let terms = DealerTerms::of(ctx, dealer);
            let tax = scratch.tax(ctx, dealer);
            bids.extend(queued.drain(..).map(|(cell, capacity, retail)| {
                let shelf = ShelfTerms {
                    own_shelf,
                    dealer: terms,
                    held: markets.owned_by(cell, Account::Group(dealer)),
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
