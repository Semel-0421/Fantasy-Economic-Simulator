//! The quarter-opening remote sale pass over facility lots.
//!
//! A lot's best sale only reads the world. Only a lot with a chosen sale changes it (contracts,
//! cargo, shelf lots, cash), and a lot without one changes nothing. So a window of lots is
//! surveyed on several threads against the same world, and the calling thread applies the
//! surveys in lot order. At the first lot with a chosen sale, the rest of the window is
//! discarded and surveyed again from the next lot, against the world after that sale, with
//! fresh evaluators forked from the pass inputs (which the sale updated). Every lot is therefore
//! decided against exactly the world, commitments and lookups the sequential pass gives it, for
//! any worker count and window size.
//!
//! A survey offers the lot to the quotes as staged cargo instead of writing it to the cargo
//! table. That equals staging only while the lot's market holder carries none of its good
//! (otherwise unstaging draws on the older stock first); such a lot is compared staged in the
//! cargo table on the calling thread, as before.
//!
//! Window size. Lots with a chosen sale are rare (the base run spent 0.05 s in `sell` over 1.46
//! million lots), so most windows are applied whole and the work discarded after a sale is
//! small. The window doubles after a window without a sale, up to `MAX_WINDOW`, and after a
//! sale restarts at the distance between the last two sales (at least one chunk per worker):
//! a run of sales from one facility keeps windows short, a long quiet stretch keeps every
//! worker busy. The counters `facility_remote_sale.choices`, `.sold`, `.lots_discarded` and
//! `.resurveys` show the trade-off. One worker surveys one lot at a time, so nothing is
//! discarded.
//!
//! `facility_remote_sale/best_sale` is CPU time over all workers;
//! `facility_remote_sale/parallel_wall` is the elapsed time of the same surveys.
use super::quotes::{Choice, PassRows, QuoteInputs, SaleEvaluator};
use super::FacilityLot;
use crate::agents::cargo::CargoTable;
use crate::probe::Counter;
use crate::{SimContext, SimError};

/// Lots in a row that go to the same worker.
const CHUNK: usize = 8;
/// The most lots surveyed between two rounds of decisions.
const MAX_WINDOW: usize = 4096;

pub(super) struct SalePass {
    lots: Vec<FacilityLot>,
    inputs: QuoteInputs,
    evaluators: Vec<SaleEvaluator>,
    #[cfg(feature = "testing")]
    shadow: shadow::Sequential,
}

impl SalePass {
    pub(super) fn new(lots: Vec<FacilityLot>, inputs: QuoteInputs) -> Self {
        Self {
            lots,
            inputs,
            evaluators: Vec::new(),
            #[cfg(feature = "testing")]
            shadow: shadow::Sequential::default(),
        }
    }

    pub(super) fn run(mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let lot_loop = ctx.world.probe().timer();
        let workers = ctx
            .services
            .fork_join
            .workers_for(self.lots.len().div_ceil(CHUNK));
        ctx.world.probe().set(Counter::SaleWorkers, workers as u64);
        let (least, most) = if workers == 1 {
            (1, 1)
        } else {
            (workers * CHUNK, MAX_WINDOW)
        };
        self.refork(workers);
        let mut window = least;
        // Lots applied since the last lot with a chosen sale.
        let mut since = 0;
        let mut next = 0;
        while next < self.lots.len() {
            let free = self.unstocked(ctx, next, window);
            if free == 0 {
                since += 1;
                if self.staged(ctx, next)? {
                    window = std::mem::take(&mut since).clamp(least, most);
                }
                next += 1;
                continue;
            }
            let surveys = self.survey(ctx, next, free);
            let mut used = free;
            let mut changed = false;
            for (offset, choice) in surveys.into_iter().enumerate() {
                if self.apply(ctx, self.lots[next + offset], choice)? {
                    used = offset + 1;
                    changed = true;
                    break;
                }
            }
            let probe = ctx.world.probe();
            probe.count(Counter::SaleLotsDiscarded, (free - used) as u64);
            if used < free {
                probe.count(Counter::SaleResurveys, 1);
            }
            since += used;
            window = if changed {
                std::mem::take(&mut since).clamp(least, most)
            } else {
                (window * 2).min(most)
            };
            next += used;
        }
        ctx.world
            .probe()
            .stop("facility_remote_sale/lot_loop", lot_loop);
        Ok(())
    }

    /// Fresh evaluators of the pass's current commitments, nothing looked up yet.
    fn refork(&mut self, workers: usize) {
        for evaluator in &mut self.evaluators {
            evaluator.reset(self.inputs.carriage.fork());
        }
        while self.evaluators.len() < workers {
            let carriage = self.inputs.carriage.fork();
            self.evaluators.push(SaleEvaluator::new(carriage));
        }
    }

    /// How many lots from `next`, at most `window`, may be surveyed unstaged: their market
    /// holders carry none of their goods.
    fn unstocked(&self, ctx: &SimContext, next: usize, window: usize) -> usize {
        let cargo = ctx.world.get::<CargoTable>();
        self.lots[next..]
            .iter()
            .take(window)
            .take_while(|lot| cargo.quantity_of(lot.holder(), lot.good) == 0)
            .count()
    }

    /// The lot at `next` compared staged in the cargo table, then applied; true when it had a
    /// chosen sale.
    fn staged(&mut self, ctx: &mut SimContext, next: usize) -> Result<bool, SimError> {
        let lot = self.lots[next];
        ctx.world.probe().count(Counter::SaleLotsStaged, 1);
        let mark = ctx.world.probe().timer();
        let rows: PassRows<'_> = self.inputs.rows();
        let evaluator = &self.evaluators[0];
        let choice = lot.with_staged(ctx, lot.fill, |ctx| evaluator.staged(ctx, rows, lot));
        ctx.world.probe().stop("facility_remote_sale/staged", mark);
        self.apply(ctx, lot, choice)
    }

    /// The best sales of `count` lots from `next`, in lot order.
    fn survey(&mut self, ctx: &SimContext, next: usize, count: usize) -> Vec<Option<Choice>> {
        let rows = self.inputs.rows();
        let lots = &self.lots[next..next + count];
        let probe = ctx.world.probe();
        probe.count(Counter::SaleLotsSurveyed, count as u64);
        let mark = probe.timer();
        let survey = |evaluator: &mut SaleEvaluator, _, &lot: &FacilityLot| {
            let probe = ctx.world.probe();
            let mark = probe.timer();
            let choice = evaluator.survey(ctx, rows, lot);
            probe.stop("facility_remote_sale/best_sale", mark);
            choice
        };
        let choices = ctx
            .services
            .fork_join
            .map(probe, lots, CHUNK, &mut self.evaluators, survey);
        probe.stop("facility_remote_sale/parallel_wall", mark);
        choices
    }

    /// Sells the lot by its chosen sale; true when the lot had one, so the world may have
    /// changed and the evaluators were forked again.
    fn apply(
        &mut self,
        ctx: &mut SimContext,
        lot: FacilityLot,
        choice: Option<Choice>,
    ) -> Result<bool, SimError> {
        #[cfg(feature = "testing")]
        self.shadow.check(ctx, &self.inputs, lot, choice.as_ref());
        if choice.is_none() {
            return Ok(false);
        }
        let probe = ctx.world.probe();
        probe.count(Counter::SaleChoices, 1);
        let mark = probe.timer();
        let sold = lot.sell_choice(ctx, choice, &mut self.inputs)?;
        let probe = ctx.world.probe();
        probe.stop("facility_remote_sale/sell", mark);
        probe.count(Counter::SaleSold, u64::from(sold));
        #[cfg(feature = "testing")]
        self.shadow.after_sale(sold);
        let workers = self.evaluators.len();
        self.refork(workers);
        Ok(true)
    }
}

/// The sequential pass run beside the surveyed one: every lot's choice must equal the one its
/// staged comparison makes with the lookups the sequential pass carried from lot to lot.
#[cfg(feature = "testing")]
mod shadow {
    use super::{Choice, FacilityLot, QuoteInputs};
    use crate::agents::facilities::remote_sale::{quotes, scratch::QuoteScratch};
    use crate::agents::intermediation::agency::FacilityRetailQuotes;
    use crate::SimContext;

    #[derive(Default)]
    pub(super) struct Sequential {
        retail: FacilityRetailQuotes,
        scratch: QuoteScratch,
    }

    impl Sequential {
        pub(super) fn check(
            &mut self,
            ctx: &mut SimContext,
            inputs: &QuoteInputs,
            lot: FacilityLot,
            surveyed: Option<&Choice>,
        ) {
            let (retail, scratch) = (&self.retail, &self.scratch);
            let staged = lot.with_staged(ctx, lot.fill, |ctx| {
                quotes::best_sale(ctx, lot, retail, Some(inputs), Some(scratch))
            });
            assert_eq!(
                surveyed,
                staged.as_ref(),
                "best sale of facility {} lot {}",
                lot.facility,
                lot.fill.sequence
            );
        }

        /// After a lot with a chosen sale, as the sequential pass resets its lookups.
        pub(super) fn after_sale(&mut self, sold: bool) {
            self.scratch.clear();
            if sold {
                self.retail = FacilityRetailQuotes::default();
            }
        }
    }
}
