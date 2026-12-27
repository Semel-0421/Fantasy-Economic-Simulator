//! The quarter-opening remote sale pass over facility lots.
//!
//! A lot's best sale only reads the world. Only a lot with a chosen sale changes it (contracts,
//! cargo, shelf lots, cash), and a lot without one changes nothing. So a window of lots is
//! surveyed on several threads against the same world, and the calling thread applies the
//! surveys in lot order. At the first lot with a chosen sale, the rest of the window is
//! discarded and surveyed again from the rest of the sold lot on, against the world after that sale, with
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
//! A survey stops early: a worker skips every lot after the first lot found with a chosen sale
//! (an atomic minimum over lot indices). Every lot up to the window's first lot with a chosen
//! sale is still surveyed, since the minimum never falls below it, and the lots after it are
//! discarded anyway; so skipping changes no decision, only how much work is thrown away
//! (`facility_remote_sale.lots_skipped_after_a_sale`). Short windows, after sales close
//! together, are surveyed on the calling thread alone (`SERIAL_WINDOW`): no thread is started
//! and nothing is discarded. Evaluators are forked again only when next used after a sale.
//!
//! `facility_remote_sale/best_sale` is CPU time over all workers;
//! `facility_remote_sale/parallel_wall` is the elapsed time of the same surveys.
use super::quotes::{Choice, PassRows, QuoteInputs, SaleEvaluator};
use super::FacilityLot;
use crate::agents::cargo::CargoTable;
use crate::probe::Counter;
use crate::{SimContext, SimError};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Lots in a row that go to the same worker.
const CHUNK: usize = 8;
/// The most lots surveyed between two rounds of decisions.
const MAX_WINDOW: usize = 4096;
/// Windows of at most this many lots are surveyed on the calling thread alone.
const SERIAL_WINDOW: usize = 64;

pub(super) struct SalePass {
    lots: Vec<FacilityLot>,
    inputs: QuoteInputs,
    evaluators: Vec<SaleEvaluator>,
    /// How many evaluators, from the first, were forked from the current commitments.
    fresh: usize,
    /// Lots in a row that go to the same worker; `CHUNK` outside tests.
    chunk: usize,
    /// The most lots surveyed between two rounds of decisions; `MAX_WINDOW` outside tests.
    max_window: usize,
    /// Windows of at most this many lots are surveyed serially; `SERIAL_WINDOW` outside tests.
    serial_window: usize,
    /// Lots with a chosen sale so far.
    #[cfg(test)]
    choices: usize,
    #[cfg(feature = "testing")]
    shadow: shadow::Sequential,
}

impl SalePass {
    pub(super) fn new(lots: Vec<FacilityLot>, inputs: QuoteInputs) -> Self {
        Self {
            lots,
            inputs,
            evaluators: Vec::new(),
            fresh: 0,
            chunk: CHUNK,
            max_window: MAX_WINDOW,
            serial_window: SERIAL_WINDOW,
            #[cfg(test)]
            choices: 0,
            #[cfg(feature = "testing")]
            shadow: shadow::Sequential::default(),
        }
    }

    pub(super) fn run(mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        self.sell_all(ctx)
    }

    fn sell_all(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let lot_loop = ctx.world.probe().timer();
        let workers = ctx
            .services
            .fork_join
            .workers_for(self.lots.len().div_ceil(self.chunk));
        ctx.world.probe().set(Counter::SaleWorkers, workers as u64);
        let (least, most) = if workers == 1 {
            (1, 1)
        } else {
            (workers * self.chunk, self.max_window)
        };
        let mut window = least;
        // Lots applied since the last lot with a chosen sale.
        let mut since = 0;
        let mut next = 0;
        while next < self.lots.len() {
            let free = self.unstocked(ctx, next, window);
            if free == 0 {
                since += 1;
                let sale = self.staged(ctx, next)?;
                window = sale.map_or(window, |_| std::mem::take(&mut since).clamp(least, most));
                next = sale.unwrap_or(next + 1);
                continue;
            }
            let width = if window <= self.serial_window {
                1
            } else {
                workers
            };
            let surveys = self.survey(ctx, next, free, width);
            let (used, sale) = self.apply_surveys(ctx, next, surveys)?;
            let probe = ctx.world.probe();
            probe.count(Counter::SaleLotsDiscarded, (free - used) as u64);
            if used < free {
                probe.count(Counter::SaleResurveys, 1);
            }
            since += used;
            window = if sale.is_some() {
                std::mem::take(&mut since).clamp(least, most)
            } else {
                (window * 2).min(most)
            };
            next = sale.unwrap_or(next + used);
        }
        ctx.world
            .probe()
            .stop("facility_remote_sale/lot_loop", lot_loop);
        Ok(())
    }

    /// The first `width` evaluators of the pass's current commitments: those not forked since
    /// the last chosen sale are forked again, with nothing looked up yet.
    fn ready(&mut self, width: usize) {
        for at in self.fresh..width {
            let carriage = self.inputs.carriage.fork();
            match self.evaluators.get_mut(at) {
                Some(evaluator) => evaluator.reset(carriage),
                None => self.evaluators.push(SaleEvaluator::new(carriage)),
            }
        }
        self.fresh = self.fresh.max(width);
    }

    /// Applies the surveyed lots from `next` in order up to the first chosen sale; returns how
    /// many were used and where to go on after a chosen sale.
    fn apply_surveys(
        &mut self,
        ctx: &mut SimContext,
        next: usize,
        surveys: Vec<Option<Option<Choice>>>,
    ) -> Result<(usize, Option<usize>), SimError> {
        let free = surveys.len();
        for (offset, survey) in surveys.into_iter().enumerate() {
            let at = next + offset;
            let choice = survey.expect("only lots after a chosen sale are skipped");
            #[cfg(feature = "testing")]
            self.shadow
                .check(ctx, &self.inputs, self.lots[at], choice.as_ref());
            if let Some(after) = self.apply(ctx, at, choice)? {
                return Ok((offset + 1, Some(after)));
            }
        }
        Ok((free, None))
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

    /// The lot at `next` compared staged in the cargo table, then applied like `apply`. The shadow
    /// compares inside the same staging, so testing builds stage the lot as often as release
    /// builds: staging then unstaging is no exact restore here, since unstaging takes the holder's
    /// oldest title.
    fn staged(&mut self, ctx: &mut SimContext, next: usize) -> Result<Option<usize>, SimError> {
        let lot = self.lots[next];
        ctx.world.probe().count(Counter::SaleLotsStaged, 1);
        let mark = ctx.world.probe().timer();
        self.ready(1);
        let rows: PassRows<'_> = self.inputs.rows();
        let evaluator = &self.evaluators[0];
        #[cfg(feature = "testing")]
        let (shadow, inputs) = (&self.shadow, &self.inputs);
        let choice = lot.with_staged(ctx, lot.fill, |ctx| {
            let choice = evaluator.staged(ctx, rows, lot);
            #[cfg(feature = "testing")]
            shadow.compare(ctx, inputs, lot, choice.as_ref());
            choice
        });
        ctx.world.probe().stop("facility_remote_sale/staged", mark);
        self.apply(ctx, next, choice)
    }

    /// The best sales of `count` lots from `next`, in lot order, on `width` evaluators; `None`
    /// for a lot skipped because an earlier lot of the window has a chosen sale.
    fn survey(
        &mut self,
        ctx: &SimContext,
        next: usize,
        count: usize,
        width: usize,
    ) -> Vec<Option<Option<Choice>>> {
        self.ready(width);
        let rows = self.inputs.rows();
        let lots = &self.lots[next..next + count];
        let probe = ctx.world.probe();
        let mark = probe.timer();
        // The least index with a chosen sale found so far; never below the window's first.
        let first = AtomicUsize::new(usize::MAX);
        let survey = |evaluator: &mut SaleEvaluator, index: usize, &lot: &FacilityLot| {
            if index > first.load(Ordering::Relaxed) {
                return None;
            }
            let probe = ctx.world.probe();
            let mark = probe.timer();
            let choice = evaluator.survey(ctx, rows, lot);
            probe.stop("facility_remote_sale/best_sale", mark);
            if choice.is_some() {
                first.fetch_min(index, Ordering::Relaxed);
            }
            Some(choice)
        };
        let evaluators = &mut self.evaluators[..width];
        let choices = ctx
            .services
            .fork_join
            .map(probe, lots, self.chunk, evaluators, survey);
        probe.stop(
            if width == 1 {
                "facility_remote_sale/serial_wall"
            } else {
                "facility_remote_sale/parallel_wall"
            },
            mark,
        );
        let skipped = choices.iter().filter(|choice| choice.is_none()).count();
        probe.count(Counter::SaleLotsSurveyed, (count - skipped) as u64);
        probe.count(Counter::SaleLotsSkipped, skipped as u64);
        choices
    }

    /// Sells the lot at `at` by its chosen sale; the caller has shadow-checked the choice. `None`
    /// when it had none; else the lot to go on with: a sale fills one vehicle or one buyer's
    /// purse, so the rest of the lot is offered again. The world may have changed by then, so
    /// every evaluator is forked again before its next use.
    fn apply(
        &mut self,
        ctx: &mut SimContext,
        at: usize,
        choice: Option<Choice>,
    ) -> Result<Option<usize>, SimError> {
        if choice.is_none() {
            return Ok(None);
        }
        let lot = self.lots[at];
        #[cfg(test)]
        {
            self.choices += 1;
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
        self.fresh = 0;
        let rest = sold.then(|| lot.on_shelf(ctx)).flatten();
        let smaller = |rest: &FacilityLot| rest.fill.units < lot.fill.units;
        debug_assert!(rest.as_ref().is_none_or(smaller));
        // The bound of the pass: a lot comes again only with fewer units.
        let rest = rest.filter(smaller);
        Ok(Some(rest.map_or(at + 1, |rest| {
            self.lots[at] = rest;
            at
        })))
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
        /// Checks a surveyed lot, which was never staged: stages it in the cargo table to
        /// compare. Only for lots whose market holder carries none of the good, where staging
        /// then unstaging restores the cargo table exactly.
        pub(super) fn check(
            &self,
            ctx: &mut SimContext,
            inputs: &QuoteInputs,
            lot: FacilityLot,
            surveyed: Option<&Choice>,
        ) {
            lot.with_staged(ctx, lot.fill, |ctx| {
                self.compare(ctx, inputs, lot, surveyed)
            });
        }

        /// Checks a lot's choice against the sequential pass's, the lot already staged.
        pub(super) fn compare(
            &self,
            ctx: &SimContext,
            inputs: &QuoteInputs,
            lot: FacilityLot,
            chosen: Option<&Choice>,
        ) {
            let staged =
                quotes::best_sale(ctx, lot, &self.retail, Some(inputs), Some(&self.scratch));
            assert_eq!(
                chosen,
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

#[cfg(test)]
#[path = "sale_pass_tests.rs"]
mod tests;
