//! Shortest road distance between nodes (economy-flow spec 6.1). Not saved: rebuilt from the map.
#[cfg(test)]
mod tests;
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
///
/// Where the entries come from the tiles, the way kept is the cheapest within `max_turns`, then
/// the faster, then the safer, and an office has the distances of its core town (tile territory,
/// spec 7.3).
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
    cheapest: Option<Cheapest>,
    /// Unique to this build (a clone keeps it with the same contents). The fields are private and
    /// only `build` writes them, so equal numbers mean equal tables: caches of anything derived
    /// from the roads key on it instead of comparing the table.
    generation: u64,
}

/// What the table of the cheapest ways keeps beside its rows.
#[derive(Clone, Debug)]
struct Cheapest {
    /// The settlement each node is reached at: an office's core town, else itself.
    core: Vec<i32>,
    /// `points[start[k]..start[k + 1]]` belong to `by_node[k]`.
    start: Vec<usize>,
    /// Every way that is better than all the shorter ones, the shortest first. The last is the
    /// way of the table.
    points: Vec<Point>,
}

/// A way of `turns` weeks; the cheaper is better, then the safer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    turns: i32,
    cost: i32,
    danger: i64,
    /// The next node and the route there that the way begins with; -1 at its start.
    first: (i32, i32),
}

impl Point {
    const HERE: Self = Self {
        turns: 0,
        cost: 0,
        danger: 0,
        first: (-1, -1),
    };

    fn is_better(&self, old: Option<&Point>) -> bool {
        old.is_none_or(|old| (self.cost, self.danger) < (old.cost, old.danger))
    }

    /// Of two equal ways the one to the lower next node, then by the lower route.
    fn goes_before(&self, old: &Point) -> bool {
        (self.cost, self.danger, self.first) < (old.cost, old.danger, old.first)
    }

    fn then(&self, routes: &RouteTable, route: usize) -> Self {
        Self {
            turns: self.turns.saturating_add(routes.travel_turns[route]),
            cost: self.cost.saturating_add(routes.cost_per_unit[route]),
            danger: self.danger.saturating_add(routes.danger(route)),
            first: match self.first {
                (-1, _) => (routes.to[route], route as i32),
                first => first,
            },
        }
    }
}

impl RoadDistances {
    /// Reach from one node for an obligation with no configured trip horizon.
    /// Equal distances are ordered by stable node ID.
    pub(crate) fn return_reach(routes: &RouteTable, nodes: &NodeTable, from: i32) -> Vec<i32> {
        let start = town_of(routes, nodes, from);
        let mut best = vec![(i32::MAX, i32::MAX); nodes.count()];
        best[start as usize] = (0, 0);
        let mut touched = Vec::new();
        let mut heap = BinaryHeap::from([Reverse((0, 0, start))]);
        search(routes, i32::MAX, &mut best, &mut touched, &mut heap);
        touched.push(start as usize);
        touched.sort_unstable_by_key(|&node| (best[node].0, node));
        let office = (start != from).then_some(from);
        let towns = touched.into_iter().map(|node| node as i32);
        office.into_iter().chain(towns).collect()
    }

    /// Dijkstra from every node, cut off at `max_turns`.
    pub fn build(nodes: &NodeTable, routes: &RouteTable, max_turns: i32) -> Self {
        if routes.on_tiles() {
            return Self::cheapest(nodes, routes, max_turns);
        }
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
            cheapest: None,
            generation: next_generation(),
        }
    }

    /// The best way from every node for each number of weeks up to `max_turns`.
    fn cheapest(nodes: &NodeTable, routes: &RouteTable, max_turns: i32) -> Self {
        let n = nodes.count();
        let mut table = Self {
            start: vec![0],
            entries: Vec::new(),
            by_node: Vec::new(),
            costs: Vec::new(),
            max_turns,
            cheapest: None,
            generation: next_generation(),
        };
        let (mut fronts, mut starts, mut points) = (Fronts::new(n, max_turns), vec![0], Vec::new());
        for source in 0..n {
            fronts.run(routes, source);
            let mut row = Vec::with_capacity(fronts.touched.len());
            fronts.touched.sort_unstable();
            for &to in fronts.touched.iter().filter(|&&to| to != source) {
                let front = &fronts.kept[to];
                points.extend_from_slice(front);
                starts.push(points.len());
                let best = front[front.len() - 1];
                table.by_node.push((to as i32, best.turns, best.cost));
                row.push((best.turns, best.cost, to as i32));
            }
            row.sort_unstable();
            table
                .entries
                .extend(row.iter().map(|&(turns, _, node)| (node, turns)));
            table.costs.extend(row.iter().map(|&(_, cost, _)| cost));
            table.start.push(table.entries.len());
        }
        table.cheapest = Some(Cheapest {
            core: nodes.core.clone(),
            start: starts,
            points,
        });
        table
    }

    /// Where a node is reached: an office at its core town.
    fn town(&self, node: i32) -> i32 {
        self.cheapest
            .as_ref()
            .map_or(node, |c| c.core[node as usize])
    }

    /// The place of `to` in `by_node` for the row of `from`, both settlements.
    fn place(&self, from: i32, to: i32) -> Option<usize> {
        let first = self.start[from as usize];
        let row = &self.by_node[first..self.start[from as usize + 1]];
        let at = row.binary_search_by_key(&to, |&(node, _, _)| node);
        at.ok().map(|at| first + at)
    }

    /// The ways kept from `from` to `to`, two settlements, the shortest first.
    fn points(&self, from: i32, to: i32) -> &[Point] {
        if from == to {
            return &[];
        }
        let kept = self.cheapest.as_ref().zip(self.place(from, to));
        kept.map_or(&[], |(c, at)| &c.points[c.start[at]..c.start[at + 1]])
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
        let from = self.town(from) as usize;
        let row = &self.entries[self.start[from]..self.start[from + 1]];
        let end = row.partition_point(|&(_, turns)| turns <= max_turns);
        &row[..end]
    }

    /// Total path cost per unit for each entry of `within(from, ..)`, same order.
    pub fn costs_from(&self, from: i32) -> &[i32] {
        let from = self.town(from) as usize;
        &self.costs[self.start[from]..self.start[from + 1]]
    }

    /// Road turns from `from` to `to`; 0 for the same node, `None` when out of reach.
    pub fn turns(&self, from: i32, to: i32) -> Option<i32> {
        let (from, to) = (self.town(from), self.town(to));
        if from == to {
            return Some(0);
        }
        self.place(from, to).map(|at| self.by_node[at].1)
    }

    /// Total `cost_per_unit` of the chosen path; 0 for the same node, `None` when out of reach.
    pub fn cost(&self, from: i32, to: i32) -> Option<i32> {
        let (from, to) = (self.town(from), self.town(to));
        if from == to {
            return Some(0);
        }
        self.place(from, to).map(|at| self.by_node[at].2)
    }

    /// The route to take first on the shortest path from `from` to `to` (the path of `turns` and
    /// `cost`): among the routes out of `from` whose turns and cost add up with the rest of the way
    /// to the whole, the one to the lowest node index (then the lowest route index). `None` for the
    /// same node or a node out of reach.
    pub fn next_hop(&self, routes: &RouteTable, from: i32, to: i32) -> Option<i32> {
        self.next_hop_within(routes, from, to, self.max_turns)
    }

    /// Like `next_hop` with `turns` left for the way. A way of 8 weeks can be the cheapest from its
    /// start and yet not from its first stop, from where a cheaper one fits into 8 weeks; whoever
    /// goes hop by hop says what is left. With too little left the fastest way is taken.
    pub fn next_hop_within(
        &self,
        routes: &RouteTable,
        from: i32,
        to: i32,
        turns: i32,
    ) -> Option<i32> {
        let (from, to) = (self.town(from), self.town(to));
        if self.cheapest.is_some() {
            let points = self.points(from, to);
            let fits = points.partition_point(|p| p.turns <= turns);
            let way = points.get(fits.saturating_sub(1))?;
            return Some(way.first.1);
        }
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

    /// The routes from `from` to `to` one after the other, with the `turns` and `cost` of the
    /// table; empty for the same place, `None` out of reach.
    pub fn path(&self, routes: &RouteTable, from: i32, to: i32) -> Option<Vec<i32>> {
        self.path_within(routes, from, to, self.turns(from, to)?)
    }

    /// Like `path` with `left` weeks for the way; the fastest one where that is too little.
    pub fn path_within(
        &self,
        routes: &RouteTable,
        from: i32,
        to: i32,
        mut left: i32,
    ) -> Option<Vec<i32>> {
        let (mut at, to) = (self.town(from), self.town(to));
        let mut path = Vec::new();
        while at != to {
            let route = self.next_hop_within(routes, at, to, left)?;
            left -= routes.travel_turns[route as usize];
            at = routes.to[route as usize];
            path.push(route);
        }
        Some(path)
    }

    /// The way of a load that was sent when the tables were others: `path_within`, or the fastest
    /// way of any length where the table has none now.
    pub(crate) fn path_under_way(
        &self,
        routes: &RouteTable,
        from: i32,
        to: i32,
        left: i32,
    ) -> Option<Vec<i32>> {
        self.path_within(routes, from, to, left)
            .or_else(|| self.fastest(routes, from, to))
    }

    /// The first route of `path_under_way`; `None` at the end of the way too.
    pub(crate) fn hop_under_way(
        &self,
        routes: &RouteTable,
        from: i32,
        to: i32,
        left: i32,
    ) -> Option<i32> {
        self.next_hop_within(routes, from, to, left)
            .or_else(|| self.fastest(routes, from, to)?.first().copied())
    }

    /// The fastest way without the bound of the table.
    fn fastest(&self, routes: &RouteTable, from: i32, to: i32) -> Option<Vec<i32>> {
        let (from, mut at) = (self.town(from), self.town(to));
        let mut best = vec![(i32::MAX, i32::MAX); self.start.len() - 1];
        best[from as usize] = (0, 0);
        let mut heap = BinaryHeap::from([Reverse((0, 0, from))]);
        search(routes, i32::MAX, &mut best, &mut Vec::new(), &mut heap);
        if best[at as usize].0 == i32::MAX {
            return None;
        }
        let mut path = Vec::new();
        while at != from {
            let ends_the_way = |&r: &usize| {
                let (turns, cost) = best[routes.from[r] as usize];
                let there = (
                    turns.saturating_add(routes.travel_turns[r]),
                    cost.saturating_add(routes.cost_per_unit[r]),
                );
                routes.to[r] == at && turns < i32::MAX && there == best[at as usize]
            };
            let route = (0..routes.count()).find(ends_the_way)?;
            at = routes.from[route];
            path.push(route as i32);
        }
        path.reverse();
        Some(path)
    }
}

fn next_generation() -> u64 {
    GENERATIONS.fetch_add(1, Ordering::Relaxed) + 1
}

/// Where a node is on the routes: with entries from the tiles an office stands at its core town.
fn town_of(routes: &RouteTable, nodes: &NodeTable, node: i32) -> i32 {
    if routes.on_tiles() {
        nodes.core[node as usize]
    } else {
        node
    }
}

/// The search for the cheapest ways from one node: week by week, since every route takes one or
/// more.
struct Fronts {
    /// Per node the kept points, by weeks.
    kept: Vec<Vec<Point>>,
    /// Per node the best way for each number of weeks not yet looked at.
    open: Vec<Vec<Option<Point>>>,
    /// The nodes that may be looked at in each week.
    due: Vec<Vec<usize>>,
    touched: Vec<usize>,
}

impl Fronts {
    fn new(nodes: usize, max_turns: i32) -> Self {
        let weeks = max_turns.max(0) as usize + 1;
        Self {
            kept: vec![Vec::new(); nodes],
            open: vec![vec![None; weeks]; nodes],
            due: vec![Vec::new(); weeks],
            touched: Vec::new(),
        }
    }

    fn run(&mut self, routes: &RouteTable, source: usize) {
        self.touched
            .drain(..)
            .for_each(|node| self.kept[node].clear());
        self.offer(source, Point::HERE);
        for week in 0..self.due.len() {
            for node in std::mem::take(&mut self.due[week]) {
                self.settle(routes, node, week);
            }
        }
    }

    /// No way of fewer or as many weeks to `node` can still come up.
    fn settle(&mut self, routes: &RouteTable, node: usize, week: usize) {
        let Some(point) = self.open[node][week].take() else {
            return;
        };
        if !point.is_better(self.kept[node].last()) {
            return;
        }
        if self.kept[node].is_empty() {
            self.touched.push(node);
        }
        self.kept[node].push(point);
        for &route in routes.out_of(node) {
            let route = route as usize;
            self.offer(routes.to[route] as usize, point.then(routes, route));
        }
    }

    fn offer(&mut self, node: usize, point: Point) {
        let week = point.turns as usize;
        let Some(open) = self.open[node].get_mut(week) else {
            return;
        };
        let gains = open.as_ref().is_none_or(|open| point.goes_before(open));
        if !gains || !point.is_better(self.kept[node].last()) {
            return;
        }
        if open.replace(point).is_none() {
            self.due[week].push(node);
        }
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
