//! Derived indices use board indices throughout; compaction and loading rebuild them.
use super::{Poster, Request, RequestBoard};
use crate::world::{NodeTable, RoadDistances};
use fes_core::GoodId;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// What stands between a place and an entry the board shows there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Take {
    Now,
    /// Weeks the members of the receiving guild still come first.
    MembersFirst(i32),
    /// Turns to the place that wants the goods, more than the reach.
    TooFar(i32),
    /// No way within the horizon of the road table.
    NoWay,
}

impl Take {
    /// Why nothing can be promised from there.
    pub fn refusal(self) -> Option<&'static str> {
        match self {
            Self::Now => None,
            Self::MembersFirst(_) => Some("The members of the guild come first."),
            Self::TooFar(_) => Some("The request is too far away."),
            Self::NoWay => Some("No way leads to the request."),
        }
    }
}

impl Request {
    /// Whether it has stood on the board for `weeks`.
    pub(crate) fn is_read(&self, turn: i32, weeks: i32) -> bool {
        turn >= self.posted.saturating_add(weeks)
    }

    /// Weeks its guild's members still come first; 0 when anyone may take it.
    pub(crate) fn members_weeks(&self, turn: i32) -> i32 {
        if self.members_until == 0 {
            return 0;
        }
        self.members_until
            .saturating_sub(turn)
            .saturating_add(1)
            .max(0)
    }

    /// Whether the board of `node` shows it: from the next week on its own continent, after
    /// `sea_weeks` on another.
    pub(crate) fn is_seen(&self, nodes: &NodeTable, node: i32, turn: i32, sea_weeks: i32) -> bool {
        let same = nodes.continent[node as usize] == nodes.continent[self.node as usize];
        self.is_read(turn, if same { 1 } else { sea_weeks })
    }
}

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
        self.posters.get(&poster.parts()).map_or(&[], Vec::as_slice)
    }

    pub(super) fn update(&mut self, r: usize, before: Option<Request>, after: Option<Request>) {
        // Include ended entries too: escrow_of historically sums every row of the poster.
        change(
            &mut self.posters,
            r,
            before.map(|q| q.poster.parts()),
            after.map(|q| q.poster.parts()),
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
    let (kind, id) = poster.parts();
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
    /// Requests within road reach that are a week old and that anyone may take, merged into the
    /// original board order.
    pub fn visible_from<'a>(
        &'a self,
        node: i32,
        reach: &'a RoadDistances,
        max_turns: i32,
        turn: i32,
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
        let rows = std::iter::from_fn(move || {
            let Reverse((r, rest)) = heap.pop()?;
            if let Some((&first, tail)) = rest.split_first() {
                heap.push(Reverse((first, tail)));
            }
            Some(r)
        });
        let requests = &self.requests;
        rows.filter(move |&r| requests[r].is_read(turn, 1) && requests[r].members_weeks(turn) == 0)
    }

    /// Reservable entries the board of `node` shows, in board order: the week after they were made
    /// on the same continent, `sea_weeks` after across the sea.
    pub fn seen_from<'a>(
        &'a self,
        nodes: &'a NodeTable,
        node: i32,
        turn: i32,
        sea_weeks: i32,
    ) -> impl Iterator<Item = usize> + 'a {
        let rows = self.requests.iter().enumerate();
        rows.filter(|(_, q)| q.open > 0 && !q.closed)
            .filter(move |(_, q)| q.is_seen(nodes, node, turn, sea_weeks))
            .map(|(r, _)| r)
    }

    /// The goods of the poster's live entries.
    pub(crate) fn live_goods(&self, poster: Poster) -> impl Iterator<Item = i32> + '_ {
        let rows = self.index.rows_of(poster).iter();
        let live = rows.map(|&r| &self.requests[r]).filter(|q| q.is_live());
        live.map(|q| q.good)
    }

    /// Whether someone outside its guild can promise goods for entry `r` from `node`.
    pub fn take_from(
        &self,
        r: usize,
        roads: &RoadDistances,
        node: i32,
        turn: i32,
        reach: i32,
    ) -> Take {
        match (
            self.way_from(r, roads, node, reach),
            self.requests[r].members_weeks(turn),
        ) {
            (Take::NoWay, _) => Take::NoWay,
            (way, 0) => way,
            (_, weeks) => Take::MembersFirst(weeks),
        }
    }

    /// `take_from` for a member.
    pub(crate) fn way_from(&self, r: usize, roads: &RoadDistances, node: i32, reach: i32) -> Take {
        match roads.turns(node, self.requests[r].node) {
            None => Take::NoWay,
            Some(turns) if turns > reach => Take::TooFar(turns),
            Some(_) => Take::Now,
        }
    }
}

// These maps are derived from the board's request vector.
const _: fn(&RequestIndex) = |RequestIndex {
                                  open: _,
                                  live: _,
                                  posters: _,
                                  ordered: _,
                              }| {};
