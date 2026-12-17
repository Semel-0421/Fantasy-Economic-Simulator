//! `beyond` for one weighed good, with what a node pays for a unit of it remembered.
//!
//! The trip search weighs every stocked good on every route out of the group's node, and each
//! route walks `judge_hops - 1` further hops. Paths of those walks meet again at the same nodes,
//! and each meeting priced the node's sale again. Nothing the job writes changes while one good
//! is weighed (`weigh_cell` and `bid_for_what_is_missing` only read), so a node's price for that
//! good, that group and that reach is the same at every meeting. `NodeValues` keeps it for one
//! good of one group; `begin` forgets it in constant time.
use super::job::{u, DetailedJob};
use super::job_coins::GroupReach;
use crate::probe::Counter;
use fes_core::Fx;

/// What a node pays a group for a unit of one good, as `beyond` works it out per neighbour.
#[derive(Clone, Copy, Default)]
struct NodeValue {
    cell: i32,
    /// `earn` of the unit's sale price there, 0 without a cell.
    here: i64,
    /// `sold_at`: `here` when the traders or households there can pay for it, otherwise 0.
    sold: i64,
    toll_rate: i64,
}

/// Node values of one good of one group's search, valid until the next `begin`; and whether
/// the group may take each route out of a node (`may_go`, which reads only the group, its reach
/// and the map), valid for every good until the next `begin_search`.
#[derive(Default)]
pub(crate) struct NodeValues {
    round: u32,
    stamp: Vec<u32>,
    value: Vec<NodeValue>,
    /// Per route slot of the out-lists (`route_index`).
    edge_round: u32,
    edge_stamp: Vec<u32>,
    edge_may: Vec<bool>,
    /// Values answered from the memo since the last `flush`.
    reused: u64,
}

/// Advances a stamp round over `stamp` (sized `len`), clearing it when the round would wrap.
fn next_round(round: &mut u32, stamp: &mut Vec<u32>, len: usize) {
    if stamp.len() != len || *round == u32::MAX {
        stamp.clear();
        stamp.resize(len, 0);
        *round = 0;
    }
    *round += 1;
}

impl NodeValues {
    /// Forgets every node value; call before each good.
    pub(super) fn begin(&mut self, nodes: usize) {
        next_round(&mut self.round, &mut self.stamp, nodes);
        self.value.resize(nodes, NodeValue::default());
    }

    /// Forgets the routes as well; call before each group's search (`slots` route slots).
    pub(super) fn begin_search(&mut self, slots: usize) {
        next_round(&mut self.edge_round, &mut self.edge_stamp, slots);
        self.edge_may.resize(slots, false);
    }

    /// Whether `begin_search` has sized the route stamps for `slots` route slots.
    pub(super) fn sized_for_routes(&self, slots: usize) -> bool {
        self.edge_stamp.len() == slots && self.edge_round > 0
    }

    /// Hands the reuse count to the probe.
    pub(super) fn flush(&mut self, probe: &crate::probe::Probe) {
        probe.count(
            Counter::MerchantBeyondReused,
            std::mem::take(&mut self.reused),
        );
    }
}

impl DetailedJob<'_> {
    /// `may_go(a, at, to, reach)` for the route in slot `k` of `at`'s out-list.
    pub(super) fn may_go_slot(
        &self,
        memo: &mut NodeValues,
        a: usize,
        k: usize,
        at: i32,
        reach: &GroupReach,
    ) -> bool {
        let to = self.p.route_to[u(self.p.route_index[k])];
        if memo.edge_stamp[k] == memo.edge_round {
            memo.reused += 1;
            #[cfg(feature = "testing")]
            assert_eq!(
                memo.edge_may[k],
                self.may_go(a, at, to, reach),
                "may_go of group {a} from {at} to {to}"
            );
            return memo.edge_may[k];
        }
        let may = self.may_go(a, at, to, reach);
        memo.edge_stamp[k] = memo.edge_round;
        memo.edge_may[k] = may;
        may
    }

    fn node_value(
        &self,
        memo: &mut NodeValues,
        a: usize,
        node: i32,
        good: i32,
        reach: &GroupReach,
    ) -> NodeValue {
        let n = u(node);
        if memo.stamp[n] == memo.round {
            memo.reused += 1;
            return memo.value[n];
        }
        let cell = self.find_cell(node, good);
        let here = if cell >= 0 {
            self.earn(a, node, self.sale_unit_price(a, node, cell))
        } else {
            0
        };
        let value = NodeValue {
            cell,
            here,
            sold: self.sold_at(a, node, cell, good, here, reach),
            toll_rate: self.toll_rate(node, good),
        };
        memo.stamp[n] = memo.round;
        memo.value[n] = value;
        value
    }

    /// `beyond` with node values and routes taken from `memo`, which must hold only values of
    /// this group, this good and this reach.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn beyond_with(
        &self,
        memo: &mut NodeValues,
        a: usize,
        at: i32,
        from: i32,
        good: i32,
        reach: &GroupReach,
        hops: i32,
    ) -> i64 {
        if hops <= 0 {
            return 0;
        }
        let mut best = 0i64;
        let first = u(self.p.out_start[u(at)]);
        for k in first..first + u(self.p.out_count[u(at)]) {
            let r = self.p.route_index[k];
            let next = self.p.route_to[u(r)];
            if next == from || !self.may_go_slot(memo, a, k, at, reach) {
                continue;
            }
            let value = self.node_value(memo, a, next, good, reach);
            let further = if hops > 1 {
                self.beyond_with(memo, a, next, at, good, reach, hops - 1)
            } else {
                0
            };
            let worth = value.sold.max(further);
            if worth <= 0 {
                continue;
            }
            let carriage = Fx::round_shift(
                self.p.route_cost_raw[u(r)].wrapping_mul(self.vehicle_unit_cost(a)),
            );
            let toll = Fx::mul_int_raw(
                if value.cell >= 0 { value.here } else { worth },
                value.toll_rate,
            );
            best = best.max(worth - toll - Fx::mul_int_raw(1, carriage));
        }
        best
    }
}
