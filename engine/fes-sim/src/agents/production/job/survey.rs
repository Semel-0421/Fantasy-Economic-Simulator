//! The production job on several threads. Facilities are taken in batches. Each batch is read on
//! several threads first: every facility's planned output and costs, and for each input and aid
//! line what it still needs and what the cells in its reach offer. The batch is then applied in
//! facility order on the calling thread. A line's reading is used only when no cell it read has
//! changed since the batch began; otherwise the line is read again on the current state. The
//! rest of a reading depends only on prices, the facility's own store (which only the facility
//! itself changes) and tables the job never writes, and cash is compared at the time of applying,
//! so every facility acts on exactly what the serial job would read. Testing builds compare every
//! refreshed reading with a fresh one.
use super::{clamp, AidChoice, Observe, ProductionJob, Spend, FACILITY_SAMPLE_EVERY};
use crate::agents::production::lines::AID_LINE;
use crate::parallel::{ranges, ForkJoin};
use crate::probe::{Counter, Probe};
use crate::stats::production_accounts::Observation;
use crate::stats::series::idle::Outcome;
use crate::stats::Account;
use fes_core::{Fx, SimDetail};
use std::ops::Range;

/// How the forked job splits the facilities. Tests use small sizes to reach the forked path.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Batching {
    /// Facilities read together before any of them is applied: large enough that a fork's
    /// thread start-up stays small against the reading, small enough that few cells change
    /// under it.
    pub(crate) batch: usize,
    /// Facilities a worker reads in a row.
    pub(crate) chunk: usize,
    /// With fewer facilities than this the job runs serially: a fork would cost more than it
    /// saves.
    pub(crate) min_forked: usize,
}

impl Batching {
    /// Never forks: on the full-scale map most surveyed lines were read again at apply
    /// (639k re-read vs 533k reused at 4 workers), so the survey cost more than it saved.
    /// Explicit sizes (tests) still reach the forked path.
    pub(crate) const RELEASE: Self = Self {
        batch: 2048,
        chunk: 64,
        min_forked: usize::MAX,
    };
}

/// Which market cells the job changed during the current batch.
pub(crate) struct CellMarks {
    stamp: Vec<u32>,
    now: u32,
}

impl CellMarks {
    /// Marks nothing: the serial job never asks.
    pub(super) fn off() -> Self {
        Self {
            stamp: Vec::new(),
            now: 1,
        }
    }

    fn new(cells: usize) -> Self {
        Self {
            stamp: vec![0; cells],
            now: 0,
        }
    }

    fn next_batch(&mut self) {
        self.now += 1;
    }

    /// The job is about to change the lots of `cell`.
    pub(super) fn mark(&mut self, cell: usize) {
        if let Some(stamp) = self.stamp.get_mut(cell) {
            *stamp = self.now;
        }
    }

    fn changed(&self, cell: u32) -> bool {
        self.stamp.get(cell as usize) == Some(&self.now)
    }
}

/// What one input or aid line needs from the market and what its reach offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LineRead {
    k: usize,
    /// `market_need`: what the store does not cover.
    need: i64,
    /// `spend_in_reach` when `need > 0` (`None`: the reach is short); nothing to pay otherwise.
    spend: Option<Spend>,
    /// `available` in the line's own cell, read when the reach is short and the cell exists.
    bid_available: i64,
}

/// One facility's reading.
#[derive(Debug)]
pub(super) struct Plan {
    capacity: i64,
    output: Fx,
    input_cost: i64,
    /// Worth of the outputs that have a market, at the planned output.
    output_worth: i64,
    /// The input and aid lines in line order.
    lines: Vec<LineRead>,
    /// Per line, its part of `seen`.
    cells: Vec<Range<usize>>,
    /// The cells whose stock the lines read.
    seen: Vec<u32>,
}

impl Plan {
    #[cfg(feature = "testing")]
    fn same(&self, other: &Plan) -> bool {
        let key = |p: &Plan| {
            (
                p.capacity,
                p.output,
                p.input_cost,
                p.output_worth,
                p.lines.clone(),
            )
        };
        key(self) == key(other)
    }
}

/// How the lines of one applied facility were taken.
#[derive(Default)]
struct Refreshed {
    reused: u64,
    reread: u64,
}

impl ProductionJob<'_> {
    /// `run_facility` of every facility, with the reading of each batch on several threads.
    pub(crate) fn execute_forked(
        &mut self,
        fork: ForkJoin,
        sizes: Batching,
        probe: &Probe,
        may_produce: impl Fn(usize) -> bool,
        in_company_tax: impl Fn(Account, i32) -> bool,
        mut observe: impl FnMut(usize, Observation),
    ) {
        let count = self.facility_node.len();
        if fork.workers() <= 1 || count < sizes.min_forked {
            probe.count(Counter::ProductionSerialRuns, 1);
            self.execute_probed(probe, may_produce, in_company_tax, observe);
            return;
        }
        let mut marks = CellMarks::new(self.markets.price.len());
        for batch in ranges(0..count, sizes.batch) {
            marks.next_batch();
            // `may_produce` reads only the world, which the job does not change.
            let allowed: Vec<bool> = batch.clone().map(&may_produce).collect();
            let mark = probe.timer();
            let job = &*self;
            let start = batch.start;
            let plans: Vec<Option<Plan>> =
                fork.flat_map_ranges(probe, batch.clone(), sizes.chunk, |range| {
                    range
                        .map(|f| allowed[f - start].then(|| job.plan(f)))
                        .collect()
                });
            probe.stop("production/job/survey_wall", mark);
            probe.count(Counter::ProductionBatches, 1);
            let mark = probe.timer();
            let lines = self.apply_plans(
                probe,
                batch,
                plans,
                &in_company_tax,
                &mut observe,
                &mut marks,
            );
            probe.count(Counter::ProductionLinesReused, lines.reused);
            probe.count(Counter::ProductionLinesReread, lines.reread);
            probe.count(
                Counter::ProductionPlans,
                allowed.iter().filter(|&&a| a).count() as u64,
            );
            probe.stop("production/job/apply", mark);
        }
    }

    /// Applies each planned facility of a batch in order, refreshing its plan from the cells
    /// changed since the batch was read.
    fn apply_plans(
        &mut self,
        probe: &Probe,
        batch: Range<usize>,
        plans: Vec<Option<Plan>>,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        observe: &mut impl FnMut(usize, Observation),
        marks: &mut CellMarks,
    ) -> Refreshed {
        let mut lines = Refreshed::default();
        for (f, plan) in batch.zip(plans) {
            let sampled = probe.sampled(Counter::ProductionFacility, FACILITY_SAMPLE_EVERY);
            let total = sampled.timer();
            let capacity = plan
                .as_ref()
                .map_or_else(|| self.output_capacity(f), |plan| plan.capacity);
            self.idle.open(f, capacity);
            if let Some(mut plan) = plan {
                let on_event = &mut |event| observe(f, event);
                let released = self.release_harvest(f, in_company_tax, on_event, marks);
                self.renew(f, &mut plan, released, marks, &mut lines);
                #[cfg(feature = "testing")]
                assert!(
                    plan.same(&self.plan(f)),
                    "a refreshed production reading must match a fresh one"
                );
                let on_event = &mut |event| observe(f, event);
                self.apply(f, &plan, in_company_tax, on_event, marks);
            }
            sampled.stop("production/job/facility_sampled/total", total);
        }
        lines
    }

    /// A release changes what the plan was read from, and another seller of coin metal the crown's
    /// budget; else only what others changed is read again.
    fn renew(
        &self,
        f: usize,
        plan: &mut Plan,
        released: bool,
        marks: &CellMarks,
        lines: &mut Refreshed,
    ) {
        if released || self.makes_coin_metal(f) {
            *plan = self.plan(f);
        } else {
            self.refresh(f, plan, marks, lines);
        }
    }

    fn makes_coin_metal(&self, f: usize) -> bool {
        self.range(f)
            .filter(|&k| self.lines.is_input[k] == 0)
            .any(|k| self.metal.goods.contains_key(&self.lines.good[k]))
    }

    /// What `run_facility` reads before it changes anything but the store caps.
    fn plan(&self, f: usize) -> Plan {
        let node = self.facility_node[f] as usize;
        let detailed = self.node_detail[node] == SimDetail::Detailed as u8;
        let output = self.planned_output(f, detailed);
        let mut plan = Plan {
            capacity: self.output_capacity(f),
            output,
            input_cost: self.input_cost(f, output),
            output_worth: self.output_worth(f, output),
            lines: Vec::new(),
            cells: Vec::new(),
            seen: Vec::new(),
        };
        for k in self.input_range(f) {
            let start = plan.seen.len();
            let line = self.read_line(f, k, output, &mut plan.seen);
            plan.lines.push(line);
            plan.cells.push(start..plan.seen.len());
        }
        plan
    }

    /// One line's reading on the current state, noting the cells read in `seen`.
    fn read_line(&self, f: usize, k: usize, output: Fx, seen: &mut Vec<u32>) -> LineRead {
        let need = self.market_need(f, k, output);
        let stored = Spend {
            lowest: self.stored_grade(f, k, output),
            ..Spend::default()
        };
        if need == 0 {
            return LineRead {
                k,
                need,
                spend: Some(stored),
                bid_available: 0,
            };
        }
        let spend = self
            .spend_in_reach_seen(f, k, need, |cell| seen.push(cell as u32))
            .map(|mut spend| {
                spend += stored;
                spend
            });
        #[cfg(feature = "testing")]
        assert_eq!(
            spend.is_none(),
            self.reach_short(f, k, need),
            "a line is short exactly when its spend finds no reach"
        );
        let cell = self.lines.cell[k];
        let bid_available = if spend.is_none() && cell >= 0 {
            seen.push(cell as u32);
            self.available(f, cell as usize)
        } else {
            0
        };
        LineRead {
            k,
            need,
            spend,
            bid_available,
        }
    }

    /// Reads again every line that read a cell changed since the batch began.
    fn refresh(&self, f: usize, plan: &mut Plan, marks: &CellMarks, count: &mut Refreshed) {
        for i in 0..plan.lines.len() {
            let changed = plan.seen[plan.cells[i].clone()]
                .iter()
                .any(|&cell| marks.changed(cell));
            if !changed {
                count.reused += 1;
                continue;
            }
            count.reread += 1;
            let start = plan.seen.len();
            plan.lines[i] = self.read_line(f, plan.lines[i].k, plan.output, &mut plan.seen);
            plan.cells[i] = start..plan.seen.len();
        }
    }

    /// `run_facility` from a current reading.
    fn apply(
        &mut self,
        f: usize,
        plan: &Plan,
        in_company_tax: &dyn Fn(Account, i32) -> bool,
        observe: &mut Observe,
        marks: &mut CellMarks,
    ) {
        self.facility_output_capacity[f] = plan.capacity;
        self.facility_handed[f] = 0;
        self.facility_output_wage[f] = 0;
        self.facility_output_worth[f] = 0;
        self.set_store_caps(f);
        self.facility_input_cost[f] = plan.input_cost;
        let lines = self.lines;
        let is_aid = |line: &&LineRead| lines.is_input[line.k] == AID_LINE;
        // `inputs_in_stock`.
        let stocked = plan.lines.iter().filter(|line| !is_aid(line)).try_fold(
            Spend::default(),
            |mut total, line| {
                total += line.spend?;
                Some(total)
            },
        );
        let Some(spend) = stocked else {
            let outcome = self.short_outcome(f, plan.input_cost, plan.output_worth);
            self.idle.close(f, outcome);
            self.bid_from_plan(f, plan);
            return;
        };
        if spend.total() > self.facility_cash[f] {
            self.idle.close(f, Outcome::NoCash);
            return;
        }
        // `try_aids`.
        let mut aid = None;
        if let Some(line) = plan.lines.iter().find(is_aid) {
            let cell = lines.cell[line.k];
            match self.choose_aid(f, line.k, plan.output, spend, line.spend, line.need) {
                AidChoice::Buy { grant } => aid = Some(grant),
                AidChoice::Bid => self.bid_read(cell as usize, line.need, line.bid_available),
                AidChoice::Skip => {}
            }
        }
        let week = self.week_with_room(f, plan.output, aid);
        self.idle.close(f, Self::room_outcome(&week));
        if let Some(week) = week {
            self.make_goods(f, week, in_company_tax, observe, marks);
        }
    }

    /// `bid_for_inputs` from a current reading.
    fn bid_from_plan(&mut self, f: usize, plan: &Plan) {
        self.note_lacks(f, plan.output, plan.input_cost, plan.output_worth);
        if plan.input_cost >= plan.output_worth || plan.input_cost > self.facility_cash[f] {
            return;
        }
        for line in &plan.lines {
            let cell = self.lines.cell[line.k];
            if cell < 0 || self.lines.is_input[line.k] == AID_LINE {
                continue;
            }
            if line.need > 0 && line.spend.is_none() {
                self.bid_read(cell as usize, line.need, line.bid_available);
            }
        }
    }

    /// `bid` with the cell's `available` already read.
    fn bid_read(&mut self, cell: usize, need: i64, available: i64) {
        self.markets.input_bid[cell] =
            clamp(i64::from(self.markets.input_bid[cell]) + need - available);
    }
}

#[cfg(test)]
#[path = "survey_tests.rs"]
mod tests;
