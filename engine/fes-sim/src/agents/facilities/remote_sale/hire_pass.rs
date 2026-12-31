//! The quarter-opening hiring pass over facility lots.
//!
//! A lot's comparison only reads the world, and of the earlier lots' decisions it reads nothing
//! but which rows they took. So the lots of a batch are surveyed on several threads against the
//! rows taken before the batch, and the calling thread then decides and applies them in lot
//! order, leaving out the rows taken meanwhile. The queued hires and the recorded weeks are
//! those of the staged pass for any worker count and batch size.
//!
//! A comparison names one load. While loads of a lot take rows, its rest is compared again before
//! the next lot, so a lot is surveyed at most once more than it takes rows. A load without a row
//! ends its lot: the rest sells at home sooner than that load would, so a trip gains it less.
//!
//! The rows under `queue_facility_hires/lot_loop/plan_direct` are CPU time over all workers;
//! `queue_facility_hires/lot_loop/parallel_wall` is the elapsed time of the same surveys.
use super::quotes::{DirectSurvey, HireEvaluator, HiringComparison, PassRows, QuoteInputs};
use super::FacilityLot;
use crate::agents::cargo::CargoTable;
use crate::agents::intermediation::carriage::utilisation::record_compared_load;
use crate::agents::intermediation::hiring::lifecycle::queue_facility_opening_hire;
use crate::agents::intermediation::{DatedHireLoad, HireRequest};
use crate::agents::FacilityTable;
use crate::probe::Counter;
use crate::{SimContext, SimError};
use std::collections::BTreeSet;

pub(super) struct HirePass {
    lots: Vec<FacilityLot>,
    inputs: QuoteInputs,
    /// Lots surveyed between two rounds of decisions.
    batch: usize,
    /// Lots in a row that go to the same worker.
    chunk: usize,
}

/// The decisions applied so far.
#[derive(Default)]
struct Applied {
    /// Rows a lot took; no later lot may take them.
    assigned: BTreeSet<i32>,
    /// Every offered lot with its decision.
    #[cfg(test)]
    trace: Vec<(crate::economy::markets::LotFill, Option<HiringComparison>)>,
    /// Lots surveyed with a row that an earlier lot of their batch then took.
    #[cfg(test)]
    redecided: usize,
}

impl Applied {
    /// The survey's choice among the rows still free.
    fn decide(&mut self, ctx: &SimContext, survey: DirectSurvey) -> HiringComparison {
        let lost = survey.lost_a_row(&self.assigned);
        ctx.world
            .probe()
            .count(Counter::HireLotsRedecided, u64::from(lost));
        #[cfg(test)]
        {
            self.redecided += usize::from(lost);
        }
        survey.decide(&self.assigned)
    }

    /// Queues what the lot chose. Returns the rest of a lot whose load took a row.
    fn apply(
        &mut self,
        ctx: &mut SimContext,
        lot: FacilityLot,
        candidate: Option<HiringComparison>,
    ) -> Result<Option<FacilityLot>, SimError> {
        #[cfg(test)]
        self.trace.push((lot.fill, candidate.clone()));
        let Some(candidate) = candidate else {
            return Ok(None);
        };
        if ctx.turn() > 0 {
            if let Some(weeks) = candidate.travel_weeks {
                let home = ctx.world.get::<FacilityTable>().node[lot.facility as usize];
                let mark = ctx.world.probe().timer();
                record_compared_load(ctx, home, weeks);
                ctx.world
                    .probe()
                    .stop("queue_facility_hires/lot_loop/record_compared_load", mark);
            }
        }
        let Some((row, hire)) = candidate.hire else {
            return Ok(None);
        };
        self.assigned.insert(row);
        let rest = lot.after_load(candidate.units);
        let Some(load) = hire else {
            return Ok(rest);
        };
        let mark = ctx.world.probe().timer();
        queue_facility_opening_hire(
            ctx,
            HireRequest {
                employer: lot.group,
                row,
                loads: vec![DatedHireLoad {
                    load: load.load,
                    departure: ctx.turn(),
                    available_again: ctx.turn() + load.weeks,
                    trip_cost: load.trip_cost,
                    outside: load.outside,
                }],
            },
        )?;
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/opening_hire", mark);
        Ok(rest)
    }
}

impl HirePass {
    /// Each batch ends at a barrier where idle workers wait for the slowest chunk; the surveys
    /// name the same decisions for any batch size.
    const BATCH: usize = 16384;
    const CHUNK: usize = 32;

    pub(super) fn new(ctx: &SimContext, mut lots: Vec<FacilityLot>, inputs: QuoteInputs) -> Self {
        let all = lots.len();
        lots.retain(|lot| lot.group >= 0);
        ctx.world
            .probe()
            .count(Counter::HireLotsWithoutGroup, (all - lots.len()) as u64);
        Self {
            lots,
            inputs,
            batch: Self::BATCH,
            chunk: Self::CHUNK,
        }
    }

    pub(super) fn run(&self, ctx: &mut SimContext) -> Result<(), SimError> {
        let lot_loop = ctx.world.probe().timer();
        let mut applied = Applied::default();
        if self.staging_restores(ctx) {
            self.surveyed(ctx, &mut applied)?;
        } else {
            self.staged(ctx, &mut applied)?;
        }
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop", lot_loop);
        Ok(())
    }

    /// True when staging then unstaging any lot leaves the cargo table as it was: the lot's
    /// market holder carries none of its good. Otherwise unstaging draws on the older stock
    /// first, and a later lot reads what an earlier one left.
    fn staging_restores(&self, ctx: &SimContext) -> bool {
        let cargo = ctx.world.get::<CargoTable>();
        self.lots
            .iter()
            .all(|lot| cargo.quantity_of(lot.holder(), lot.good) == 0)
    }

    /// The lot's comparison with the lot in the cargo table.
    fn staged_plan(
        ctx: &mut SimContext,
        evaluator: &mut HireEvaluator,
        rows: PassRows<'_>,
        lot: FacilityLot,
        assigned: &BTreeSet<i32>,
    ) -> Option<HiringComparison> {
        let mark = ctx.world.probe().timer();
        lot.stage(ctx, lot.fill);
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/stage", mark);
        let mark = ctx.world.probe().timer();
        let candidate = evaluator.plan_screened(ctx, rows, lot, assigned);
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/plan_direct", mark);
        let mark = ctx.world.probe().timer();
        lot.unstage(ctx, lot.fill.units);
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/unstage", mark);
        candidate
    }

    /// One lot after another, each staged in the cargo table while it is compared.
    fn staged(&self, ctx: &mut SimContext, applied: &mut Applied) -> Result<(), SimError> {
        let rows = self.inputs.rows();
        let mut evaluator = HireEvaluator::new(self.inputs.carriage.fork());
        ctx.world
            .probe()
            .count(Counter::HireLotsStaged, self.lots.len() as u64);
        for &lot in &self.lots {
            let mut offered = Some(lot);
            while let Some(lot) = offered {
                let assigned = &applied.assigned;
                let candidate = Self::staged_plan(ctx, &mut evaluator, rows, lot, assigned);
                offered = applied.apply(ctx, lot, candidate)?;
            }
        }
        Ok(())
    }

    /// Batch by batch: the surveys on every worker, then the decisions in lot order.
    fn surveyed(&self, ctx: &mut SimContext, applied: &mut Applied) -> Result<(), SimError> {
        let rows = self.inputs.rows();
        let chunks = self.lots.len().min(self.batch).div_ceil(self.chunk);
        let workers = ctx.services.fork_join.workers_for(chunks);
        ctx.world.probe().set(Counter::HireWorkers, workers as u64);
        let first = HireEvaluator::new(self.inputs.carriage.fork());
        #[cfg(feature = "testing")]
        let mut shadow = shadow::StagedPass::new(&first);
        let mut evaluators = vec![first];
        while evaluators.len() < workers {
            evaluators.push(evaluators[0].fork());
        }
        for batch in self.lots.chunks(self.batch) {
            let surveys = self.survey(ctx, &mut evaluators, batch, &applied.assigned);
            let mark = ctx.world.probe().timer();
            let mut lots = batch.iter().copied().zip(surveys);
            // The rest of a lot comes before the next lot.
            let mut rest = None;
            while let Some((lot, survey)) = rest.take().or_else(|| lots.next()) {
                let candidate = survey.map(|survey| applied.decide(ctx, survey));
                #[cfg(feature = "testing")]
                shadow.check(ctx, rows, lot, &applied.assigned, candidate.as_ref());
                let left = applied.apply(ctx, lot, candidate)?;
                let taken = &applied.assigned;
                rest = left.map(|lot| (lot, evaluators[0].survey(ctx, rows, lot, taken)));
            }
            ctx.world
                .probe()
                .stop("queue_facility_hires/lot_loop/decide", mark);
        }
        Ok(())
    }

    /// The surveys of `batch` in lot order, without the rows in `taken`.
    fn survey(
        &self,
        ctx: &SimContext,
        evaluators: &mut [HireEvaluator],
        batch: &[FacilityLot],
        taken: &BTreeSet<i32>,
    ) -> Vec<Option<DirectSurvey>> {
        let rows = self.inputs.rows();
        let probe = ctx.world.probe();
        probe.count(Counter::HireLotsSurveyed, batch.len() as u64);
        let mark = probe.timer();
        let survey = |evaluator: &mut HireEvaluator, _, &lot: &FacilityLot| {
            let probe = ctx.world.probe();
            let mark = probe.timer();
            let survey = evaluator.survey(ctx, rows, lot, taken);
            probe.stop("queue_facility_hires/lot_loop/plan_direct", mark);
            survey
        };
        let surveys = ctx
            .services
            .fork_join
            .map(probe, batch, self.chunk, evaluators, survey);
        probe.stop("queue_facility_hires/lot_loop/parallel_wall", mark);
        surveys
    }
}

/// The staged pass run beside the surveyed one: every decision must equal its decision for the
/// same lot at the same point, and every staged title must read as the cargo table's own.
#[cfg(feature = "testing")]
mod shadow {
    use super::{FacilityLot, HireEvaluator, HiringComparison, PassRows};
    use crate::agents::cargo::{CargoLot, CargoTable};
    use crate::agents::intermediation::carriage::CarriageQuoteInputs;
    use crate::stats::Account;
    use crate::SimContext;
    use std::collections::BTreeSet;

    pub(super) struct StagedPass {
        evaluator: HireEvaluator,
        offering: CarriageQuoteInputs,
    }

    impl StagedPass {
        pub(super) fn new(evaluator: &HireEvaluator) -> Self {
            Self {
                evaluator: evaluator.fork(),
                offering: evaluator.carriage().fork(),
            }
        }

        /// What the lot's owner and a stranger may ship from the lot's holder.
        fn titles(
            ctx: &SimContext,
            inputs: Option<&CarriageQuoteInputs>,
            lot: FacilityLot,
        ) -> [Vec<CargoLot>; 2] {
            [lot.fill.owner, Account::Group(i32::MAX)].map(|owner| {
                let lots = CarriageQuoteInputs::available_title_lots(
                    inputs,
                    ctx,
                    lot.holder(),
                    lot.good,
                    owner,
                );
                lots.collect()
            })
        }

        pub(super) fn check(
            &mut self,
            ctx: &mut SimContext,
            rows: PassRows<'_>,
            lot: FacilityLot,
            assigned: &BTreeSet<i32>,
            decided: Option<&HiringComparison>,
        ) {
            self.offering.stage(Some(lot.staged_title()));
            let offered = Self::titles(ctx, Some(&self.offering), lot);
            self.offering.stage(None);
            let before = ctx.world.get::<CargoTable>().count();
            lot.stage(ctx, lot.fill);
            assert_eq!(
                offered,
                Self::titles(ctx, None, lot),
                "staged title of facility {} lot {}",
                lot.facility,
                lot.fill.sequence
            );
            let staged = self.evaluator.plan(ctx, rows, lot, assigned);
            lot.unstage(ctx, lot.fill.units);
            assert_eq!(ctx.world.get::<CargoTable>().count(), before);
            assert_eq!(
                decided,
                staged.as_ref(),
                "hiring decision of facility {} lot {}",
                lot.facility,
                lot.fill.sequence
            );
        }
    }
}

#[cfg(test)]
#[path = "hire_pass_tests.rs"]
mod tests;
