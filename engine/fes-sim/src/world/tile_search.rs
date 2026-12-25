//! The best ways over the tiles from one or more starts.
use super::tile_costs::WayCost;
use fes_data::TileMap;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How far a tile is, and the start it is reached from.
type Label = (WayCost, i32);

/// The fastest, then cheapest paths, no longer than `limit` in half permille of a week. `step`
/// gives the cost of a step between two neighbours, or `None` where there is no way.
pub(super) struct Search<'a, S> {
    map: &'a TileMap,
    step: S,
    limit: i64,
    best: Vec<Option<Label>>,
    previous: Vec<u32>,
    touched: Vec<usize>,
    heap: BinaryHeap<Reverse<(Label, usize)>>,
}

impl<'a, S: Fn(usize, usize) -> Option<WayCost>> Search<'a, S> {
    pub(super) fn new(map: &'a TileMap, step: S, limit: i64) -> Self {
        let size = map.terrain.len();
        Self {
            map,
            step,
            limit,
            best: vec![None; size],
            previous: vec![0; size],
            touched: Vec::new(),
            heap: BinaryHeap::new(),
        }
    }

    /// The start each tile is best reached from, ties to the lower node; -1 for none.
    pub(super) fn owners(&self) -> Vec<i32> {
        let owner = |label: &Option<Label>| label.map_or(-1, |(_, owner)| owner);
        self.best.iter().map(owner).collect()
    }

    /// The tiles reached by the last run, the starts among them, in no order.
    pub(super) fn reached(&self) -> &[usize] {
        &self.touched
    }

    /// Starts over from `starts`, `(node, tile)` each.
    pub(super) fn run(&mut self, starts: &[(i32, usize)]) {
        for tile in self.touched.drain(..) {
            self.best[tile] = None;
        }
        for &(node, tile) in starts {
            self.offer(tile, tile, (WayCost::default(), node));
        }
        while let Some(Reverse((label, tile))) = self.heap.pop() {
            if self.best[tile] == Some(label) {
                self.spread(tile, label);
            }
        }
    }

    fn spread(&mut self, tile: usize, (reach, owner): Label) {
        let map = self.map;
        for to in map.neighbours(tile) {
            if let Some(step) = (self.step)(tile, to) {
                self.offer(to, tile, (reach + step, owner));
            }
        }
    }

    fn offer(&mut self, tile: usize, from: usize, label: Label) {
        let old = self.best[tile];
        if label.0.half_permille() > self.limit || old.is_some_and(|old| old <= label) {
            return;
        }
        if old.is_none() {
            self.touched.push(tile);
        }
        self.best[tile] = Some(label);
        self.previous[tile] = from as u32;
        self.heap.push(Reverse((label, tile)));
    }

    /// The way from the start to `end`, both ends included.
    pub(super) fn path_to(&self, end: usize) -> Option<(WayCost, Vec<u32>)> {
        let (reach, _) = self.best[end]?;
        let mut path = vec![end as u32];
        let mut at = end;
        while self.previous[at] as usize != at {
            at = self.previous[at] as usize;
            path.push(at as u32);
        }
        path.reverse();
        Some((reach, path))
    }
}
