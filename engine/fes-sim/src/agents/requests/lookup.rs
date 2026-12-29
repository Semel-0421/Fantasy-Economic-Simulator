//! Derived indices use board indices throughout; compaction and loading rebuild them.
use super::{poster_parts, Poster, Request, RequestBoard};
use crate::world::RoadDistances;
use fes_core::GoodId;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

type PosterGood = (i32, i32, i32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RequestIndex {
    open: BTreeMap<i32, Vec<usize>>,
    live: BTreeMap<PosterGood, Vec<usize>>,
    posters: BTreeMap<(i32, i32), Vec<usize>>,
    /// The live rows of each place and base good, whatever their grade.
    ordered: BTreeMap<(i32, i32), Vec<usize>>,
}

impl RequestIndex {
    pub(super) fn build(requests: &[Request]) -> Self {
        let mut index = Self::default();
        for (r, &q) in requests.iter().enumerate() {
            index.update(r, None, Some(q));
        }
        index
    }

    pub(super) fn find(&self, poster: Poster, good: i32) -> Option<usize> {
        self.live.get(&key(poster, good))?.first().copied()
    }

    pub(super) fn rows_of(&self, poster: Poster) -> &[usize] {
        self.posters
            .get(&poster_parts(poster))
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn update(&mut self, r: usize, before: Option<Request>, after: Option<Request>) {
        // Include ended entries too: escrow_of historically sums every row of the poster.
        change(
            &mut self.posters,
            r,
            before.map(|q| poster_parts(q.poster)),
            after.map(|q| poster_parts(q.poster)),
        );
        change(
            &mut self.open,
            r,
            before.filter(|q| q.open > 0 && !q.closed).map(|q| q.node),
            after.filter(|q| q.open > 0 && !q.closed).map(|q| q.node),
        );
        change(
            &mut self.live,
            r,
            before
                .filter(Request::is_live)
                .map(|q| key(q.poster, q.good)),
            after
                .filter(Request::is_live)
                .map(|q| key(q.poster, q.good)),
        );
        change(
            &mut self.ordered,
            r,
            before
                .filter(Request::is_live)
                .map(|q| base(q.node, q.good)),
            after.filter(Request::is_live).map(|q| base(q.node, q.good)),
        );
    }

    pub(super) fn is_ordered(&self, node: i32, good: i32) -> bool {
        self.ordered.contains_key(&base(node, good))
    }
}

fn key(poster: Poster, good: i32) -> PosterGood {
    let (kind, id) = poster_parts(poster);
    (kind, id, good)
}

fn base(node: i32, good: i32) -> (i32, i32) {
    (node, GoodId(good).base_index())
}

fn change<K: Ord + Copy>(
    map: &mut BTreeMap<K, Vec<usize>>,
    r: usize,
    before: Option<K>,
    after: Option<K>,
) {
    if before == after {
        return;
    }
    if let Some(key) = before {
        let rows = map.get_mut(&key).expect("indexed request key");
        rows.remove(rows.binary_search(&r).expect("indexed request row"));
        if rows.is_empty() {
            map.remove(&key);
        }
    }
    if let Some(key) = after {
        let rows = map.entry(key).or_default();
        let at = rows.binary_search(&r).unwrap_err();
        rows.insert(at, r);
    }
}

impl RequestBoard {
    /// Reservable requests within road reach, merged into the original board order.
    pub fn visible_from<'a>(
        &'a self,
        node: i32,
        reach: &'a RoadDistances,
        max_turns: i32,
    ) -> impl Iterator<Item = usize> + 'a {
        let mut heap = BinaryHeap::new();
        if !self.index.open.is_empty() {
            // `within` excludes the source node; the old turns query includes it at zero turns.
            let local = std::iter::once(node).filter(|_| max_turns >= 0);
            let nearby = reach.within(node, max_turns).iter().map(|&(n, _)| n);
            for (&first, rest) in local
                .chain(nearby)
                .filter_map(|n| self.index.open.get(&n)?.split_first())
            {
                heap.push(Reverse((first, rest)));
            }
        }
        std::iter::from_fn(move || {
            let Reverse((r, rest)) = heap.pop()?;
            if let Some((&first, tail)) = rest.split_first() {
                heap.push(Reverse((first, tail)));
            }
            Some(r)
        })
    }
}
