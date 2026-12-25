//! Pair plans made ahead of the gap scan on several threads. A plan reads the world and changes
//! nothing, and nothing a plan reads changes between two signings, so `Signer::plans` is a memo
//! of `plan_pair`: filling it early cannot change what the scan decides. The scan itself stays
//! on the calling thread, in its order, and alone applies `beats`, refusals and the best gap.
//!
//! A wave is the pairs from the scan's position on that the scan will plan if its best gap stays
//! where the last scan of the nation ended, plus a bounded number that beat the best gap now. One
//! worker makes no wave: the scan plans each pair as it reaches it.
use super::carriage_plan::FreshCosts;
use super::{route_key, ContractRoute, GapScan, Signer};
use crate::probe::{Counter, Probe};
use std::collections::HashSet;

/// Which plans were made ahead and not yet read, and how far the next wave of this scan looks.
#[derive(Default)]
pub(super) struct Ahead {
    unread: HashSet<i64>,
    /// Pairs the next wave may take below the expected end of the scan.
    explore: usize,
    /// This scan's wave already took every pair above the expected end.
    swept: bool,
    planned: u64,
}

impl Ahead {
    const FIRST: usize = 32;
    const MOST: usize = 512;
    /// Pairs in a row planned by one worker: a short wave starts few threads.
    const CHUNK: usize = 8;

    pub(super) fn open_scan(&mut self) {
        self.explore = Self::FIRST;
        self.swept = false;
    }

    /// Whether the plan under `key` was made ahead and is read now for the first time.
    pub(super) fn used(&mut self, probe: &Probe, key: i64) -> bool {
        let used = self.unread.remove(&key);
        if used {
            probe.count(Counter::ContractPlansAheadUsed, 1);
        }
        used
    }

    /// The plans are dropped: the ones never read were wasted.
    pub(super) fn discard(&mut self, probe: &Probe) {
        probe.count(
            Counter::ContractPlansAheadDiscarded,
            self.unread.len() as u64,
        );
        self.unread.clear();
    }

    #[cfg(test)]
    pub(super) fn planned(&self) -> u64 {
        self.planned
    }

    fn budget(&mut self) -> usize {
        let budget = self.explore;
        self.explore = (budget * 2).min(Self::MOST);
        budget
    }
}

impl Signer<'_> {
    /// Before the scan plans the pair at `from` (group, target): plans it and the pairs of its
    /// wave on the simulation's workers, unless it is planned already.
    pub(super) fn plan_ahead(&mut self, scan: &mut GapScan, from: (usize, usize), best_gap: i64) {
        let fork = self.ctx.services.fork_join;
        let (g, targets) = self.group_targets(scan, from.0);
        let pair = g.route_to(&targets[from.1]);
        if fork.workers() < 2
            || self
                .plans
                .contains_key(&route_key(pair.from_cell, pair.to_cell))
        {
            return;
        }
        let routes = self.wave(scan, from, best_gap);
        if routes.is_empty() {
            return;
        }
        let probe = self.ctx.world.probe();
        let mark = probe.timer();
        let this = &*self;
        let workers = fork.workers_for(routes.len().div_ceil(Ahead::CHUNK));
        let mut scratch: Vec<_> = (0..workers).map(|_| FreshCosts::default()).collect();
        let plan = |fresh: &mut FreshCosts, _, &route: &ContractRoute| {
            probe.time("contracts/gap_pair_plan", || this.plan_pair(route, fresh))
        };
        let plans = fork.map(probe, &routes, Ahead::CHUNK, &mut scratch, plan);
        for fresh in scratch {
            self.outside.absorb(probe, fresh);
        }
        probe.stop("contracts/plan_ahead_wall", mark);
        probe.count(Counter::ContractPlanWaves, 1);
        probe.count(Counter::ContractPlansAhead, routes.len() as u64);
        self.ahead.planned += routes.len() as u64;
        for (route, plan) in routes.into_iter().zip(plans) {
            let key = route_key(route.from_cell, route.to_cell);
            self.plans.insert(key, plan);
            self.ahead.unread.insert(key);
        }
    }

    /// The unplanned pairs of a wave, in scan order from (`first`, `skip`).
    fn wave(
        &mut self,
        scan: &mut GapScan,
        (first, skip): (usize, usize),
        best_gap: i64,
    ) -> Vec<ContractRoute> {
        let sure = if self.ahead.swept {
            i64::MAX
        } else {
            best_gap.max(scan.hint)
        };
        let mut explore = self.ahead.budget();
        let mut routes = Vec::new();
        for gi in first..scan.groups.len() {
            if explore == 0 && sure == i64::MAX {
                return routes;
            }
            let floor = if explore == 0 { sure } else { best_gap };
            if scan.groups[gi].reach <= floor {
                continue;
            }
            let skip = if gi == first { skip } else { 0 };
            self.wave_group(
                scan,
                (gi, skip),
                (sure, best_gap),
                (&mut explore, &mut routes),
            );
        }
        self.ahead.swept = true;
        routes
    }

    /// Adds the unplanned pairs of one group that beat the best gap, spending the exploration budget.
    fn wave_group(
        &self,
        scan: &mut GapScan,
        (gi, skip): (usize, usize),
        (sure, best_gap): (i64, i64),
        (explore, routes): (&mut usize, &mut Vec<ContractRoute>),
    ) {
        let (g, targets) = self.group_targets(scan, gi);
        for e in targets.iter_mut().skip(skip) {
            let gap = e.price - g.price;
            if gap <= sure && *explore == 0 {
                continue;
            }
            let pair = g.route_to(e);
            let planned = self
                .plans
                .contains_key(&route_key(pair.from_cell, pair.to_cell));
            if planned || !self.beats(g, e, gap, best_gap) {
                continue;
            }
            if gap <= sure {
                *explore -= 1;
            }
            routes.push(pair);
        }
    }
}
