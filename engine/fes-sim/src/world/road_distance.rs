//! Shortest road distance between nodes (economy-flow spec 6.1). Not saved: rebuilt from the map.
use super::nodes::NodeTable;
use super::routes::RouteTable;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicU64, Ordering};

/// The last number handed to a build: every build gets a new one.
static GENERATIONS: AtomicU64 = AtomicU64::new(0);

/// The reach every rule needs until `request.reach_turns` exists.
pub const DEFAULT_MAX_TURNS: i32 = 8;

/// Sparse all-pairs table: for each node, every node within `max_turns` of road travel.
/// Distance is the lowest total `travel_turns`; ties go to the lower total `cost_per_unit`,
/// then the lower node index. Rows are CSR slices sorted by `(turns, cost, node)`.
#[derive(Clone, Debug)]
pub struct RoadDistances {
    start: Vec<usize>,
    /// `(node, turns)` per row entry, sorted by turns, then cost, then node.
    entries: Vec<(i32, i32)>,
    /// Same CSR rows sorted by node for point queries; `entries` keeps road-reach order.
    by_node: Vec<(i32, i32, i32)>,
    /// Total `cost_per_unit` of the chosen path, parallel to `entries`. Kept so a next hop or a
    /// cost query can be added without a second search.
    costs: Vec<i32>,
    max_turns: i32,
    /// Unique to this build (a clone keeps it with the same contents). The fields are private and
    /// only `build` writes them, so equal numbers mean equal tables: caches of anything derived
    /// from the roads key on it instead of comparing the table.
    generation: u64,
}

impl RoadDistances {
    /// Reach from one node for an obligation with no configured trip horizon.
    /// Equal distances are ordered by stable node ID.
    pub(crate) fn return_reach(routes: &RouteTable, node_count: usize, from: i32) -> Vec<i32> {
        let mut best = vec![(i32::MAX, i32::MAX); node_count];
        best[from as usize] = (0, 0);
        let mut touched = Vec::new();
        let mut heap = BinaryHeap::from([Reverse((0, 0, from))]);
        search(routes, i32::MAX, &mut best, &mut touched, &mut heap);
        touched.push(from as usize);
        touched.sort_unstable_by_key(|&node| (best[node].0, node));
        touched.into_iter().map(|node| node as i32).collect()
    }

    /// Dijkstra from every node, cut off at `max_turns`.
    pub fn build(nodes: &NodeTable, routes: &RouteTable, max_turns: i32) -> Self {
        let n = nodes.count();
        let mut start = Vec::with_capacity(n + 1);
        let mut entries = Vec::new();
        let mut costs = Vec::new();
        let mut best: Vec<(i32, i32)> = vec![(i32::MAX, i32::MAX); n];
        let mut touched: Vec<usize> = Vec::new();
        let mut heap = BinaryHeap::new();
        for source in 0..n {
            start.push(entries.len());
            best[source] = (0, 0);
            touched.push(source);
            heap.push(Reverse((0, 0, source as i32)));
            search(routes, max_turns, &mut best, &mut touched, &mut heap);
            let mut row: Vec<(i32, i32, i32)> = touched
                .iter()
                .filter(|&&t| t != source)
                .map(|&t| (best[t].0, best[t].1, t as i32))
                .collect();
            row.sort_unstable();
            for (turns, cost, node) in row {
                entries.push((node, turns));
                costs.push(cost);
            }
            for &t in &touched {
                best[t] = (i32::MAX, i32::MAX);
            }
            touched.clear();
        }
        start.push(entries.len());
        let mut by_node: Vec<_> = entries
            .iter()
            .zip(&costs)
            .map(|(&(node, turns), &cost)| (node, turns, cost))
            .collect();
        for row in start.windows(2) {
            by_node[row[0]..row[1]].sort_unstable_by_key(|&(node, _, _)| node);
        }
        Self {
            start,
            entries,
            by_node,
            costs,
            max_turns,
            generation: GENERATIONS.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }

    /// See the field: a new number for every build.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn max_turns(&self) -> i32 {
        self.max_turns
    }

    /// Nodes (other than `from`) within `max_turns` of `from` as `(node, turns)`, nearest first,
    /// ties by lower path cost then node index. A cut-off above the built reach is clamped to it.
    pub fn within(&self, from: i32, max_turns: i32) -> &[(i32, i32)] {
        let row = &self.entries[self.start[from as usize]..self.start[from as usize + 1]];
        let end = row.partition_point(|&(_, turns)| turns <= max_turns);
        &row[..end]
    }

    /// Total path cost per unit for each entry of `within(from, ..)`, same order.
    pub fn costs_from(&self, from: i32) -> &[i32] {
        &self.costs[self.start[from as usize]..self.start[from as usize + 1]]
    }

    /// Road turns from `from` to `to`; 0 for the same node, `None` when out of reach.
    pub fn turns(&self, from: i32, to: i32) -> Option<i32> {
        if from == to {
            return Some(0);
        }
        let row = &self.by_node[self.start[from as usize]..self.start[from as usize + 1]];
        row.binary_search_by_key(&to, |&(node, _, _)| node)
            .ok()
            .map(|at| row[at].1)
    }

    /// Total `cost_per_unit` of the chosen path; 0 for the same node, `None` when out of reach.
    pub fn cost(&self, from: i32, to: i32) -> Option<i32> {
        if from == to {
            return Some(0);
        }
        let row = &self.by_node[self.start[from as usize]..self.start[from as usize + 1]];
        row.binary_search_by_key(&to, |&(node, _, _)| node)
            .ok()
            .map(|at| row[at].2)
    }

    /// The route to take first on the shortest path from `from` to `to` (the path of `turns` and
    /// `cost`): among the routes out of `from` whose turns and cost add up with the rest of the way
    /// to the whole, the one to the lowest node index (then the lowest route index). `None` for the
    /// same node or a node out of reach.
    pub fn next_hop(&self, routes: &RouteTable, from: i32, to: i32) -> Option<i32> {
        if from == to {
            return None;
        }
        let (turns, cost) = (self.turns(from, to)?, self.cost(from, to)?);
        let first = routes.out_start[from as usize] as usize;
        let last = first + routes.out_count[from as usize] as usize;
        let mut best: Option<(i32, i32)> = None;
        for &route in &routes.route_index[first..last] {
            let r = route as usize;
            let next = routes.to[r];
            if next == from {
                continue;
            }
            let (Some(rest_turns), Some(rest_cost)) = (self.turns(next, to), self.cost(next, to))
            else {
                continue;
            };
            if routes.travel_turns[r] + rest_turns == turns
                && routes.cost_per_unit[r] + rest_cost == cost
                && best.is_none_or(|b| (next, route) < b)
            {
                best = Some((next, route));
            }
        }
        best.map(|(_, route)| route)
    }
}

type Frontier = BinaryHeap<Reverse<(i32, i32, i32)>>;

/// Lexicographic Dijkstra on `(turns, cost)` from the node already seeded in `heap`/`best`.
/// Every node reached is recorded once in `touched`.
fn search(
    routes: &RouteTable,
    max_turns: i32,
    best: &mut [(i32, i32)],
    touched: &mut Vec<usize>,
    heap: &mut Frontier,
) {
    while let Some(Reverse((turns, cost, node))) = heap.pop() {
        if best[node as usize] != (turns, cost) {
            continue;
        }
        let first = routes.out_start[node as usize] as usize;
        let last = first + routes.out_count[node as usize] as usize;
        for &route in &routes.route_index[first..last] {
            let r = route as usize;
            let Some(next_turns) = turns.checked_add(routes.travel_turns[r]) else {
                continue;
            };
            let next = (next_turns, cost.saturating_add(routes.cost_per_unit[r]));
            let to = routes.to[r] as usize;
            if next.0 > max_turns || next >= best[to] {
                continue;
            }
            if best[to].0 == i32::MAX {
                touched.push(to);
            }
            best[to] = next;
            heap.push(Reverse((next.0, next.1, to as i32)));
        }
    }
}
