//! H2: quarter-end share prices per listing and a share index per continent.
use crate::agents::asset_prices::{share_price, Refs};
use crate::agents::facilities::FacilityTable;
use crate::agents::share_capital::ShareCapital;
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable};
use std::collections::{BTreeMap, VecDeque};

/// Quarters a ring keeps (spec Q3: as many as the finance records).
pub const RING: usize = 20;
/// The index of a continent at its first point.
pub const INDEX_BASE: i64 = 10_000;

/// The last `RING` quarter-end values; the quarter index is `(year - 1) * 4 + quarter - 1`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ring {
    pub first_quarter: i32,
    pub values: VecDeque<i64>,
}

impl Ring {
    /// The quarter the closing turn ends.
    pub(crate) fn closing_quarter(turn: i32) -> i32 {
        (turn + 1) / WEEKS_PER_QUARTER - 1
    }

    pub(crate) fn push(&mut self, quarter: i32, value: i64) {
        if self.values.is_empty() {
            self.first_quarter = quarter;
        }
        self.values.push_back(value);
        if self.values.len() > RING {
            self.values.pop_front();
            self.first_quarter += 1;
        }
    }

    pub fn at(&self, quarter: i32) -> Option<i64> {
        let offset = usize::try_from(quarter.checked_sub(self.first_quarter)?).ok()?;
        self.values.get(offset).copied()
    }

    pub fn last_quarter(&self) -> Option<i32> {
        (!self.values.is_empty()).then(|| self.first_quarter + self.values.len() as i32 - 1)
    }

    pub fn last(&self) -> Option<i64> {
        self.values.back().copied()
    }

    pub(crate) fn valid(&self) -> bool {
        self.values.len() <= RING
            && self.first_quarter >= 0
            && self.first_quarter <= i32::MAX - RING as i32
    }
}

/// A listing at a quarter end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub facility: i32,
    pub continent: usize,
    pub price: i64,
    pub shares: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareHistory {
    /// By facility: coins per share at the quarter end.
    pub price: BTreeMap<i32, Ring>,
    /// By facility: shares outstanding at the last quarter end.
    pub shares: BTreeMap<i32, i64>,
    /// By continent, base 10000 at its first point: last quarter's shares at this quarter's
    /// prices over the same shares at last quarter's, chained.
    pub index: Vec<Ring>,
}

impl ShareHistory {
    pub(crate) fn close_quarter(&mut self, ctx: &SimContext) {
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let r = Refs {
            db: &ctx.services.database,
            nodes,
            banks,
        };
        let t = ctx.world.get::<FacilityTable>();
        let capital = ctx.world.get::<ShareCapital>();
        let listed: Vec<Listed> = (0..t.count())
            .filter(|&f| crate::views::is_listed(t, r, f))
            .map(|f| Listed {
                facility: f as i32,
                continent: nodes.continent[t.node[f] as usize] as usize,
                price: share_price(&ctx.world, r, f),
                shares: i64::from(capital.facility_shares[f]),
            })
            .collect();
        let quarter = Ring::closing_quarter(ctx.turn());
        self.observe(quarter, nodes.continent_count() as usize, &listed);
    }

    /// `listed` in facility order.
    pub(crate) fn observe(&mut self, quarter: i32, continents: usize, listed: &[Listed]) {
        self.index.resize_with(continents, Ring::default);
        let mut sums = vec![(0_i128, 0_i128); continents];
        for now in listed {
            let before = self
                .price
                .get(&now.facility)
                .and_then(|ring| ring.at(quarter - 1));
            if let (Some(before), Some(&held)) = (before, self.shares.get(&now.facility)) {
                let sum = &mut sums[now.continent];
                sum.0 += i128::from(now.price) * i128::from(held);
                sum.1 += i128::from(before) * i128::from(held);
            }
        }
        for (ring, (now, before)) in self.index.iter_mut().zip(sums) {
            let last = ring.last().unwrap_or(INDEX_BASE);
            let value = if before > 0 {
                i64::try_from(i128::from(last) * now / before).unwrap_or(i64::MAX)
            } else {
                last
            };
            ring.push(quarter, value);
        }
        self.price.retain(|facility, _| {
            listed
                .binary_search_by_key(facility, |l| l.facility)
                .is_ok()
        });
        self.shares.clear();
        for now in listed {
            self.price
                .entry(now.facility)
                .or_default()
                .push(quarter, now.price);
            self.shares.insert(now.facility, now.shares);
        }
    }

    pub(crate) fn valid_for(&self, facilities: usize, continents: usize) -> bool {
        let in_table = |f: &i32| usize::try_from(*f).is_ok_and(|f| f < facilities);
        self.index.len() <= continents
            && self
                .index
                .iter()
                .all(|ring| ring.valid() && ring.values.iter().all(|&v| v >= 0))
            && self.price.len() == self.shares.len()
            && self.price.iter().all(|(f, ring)| {
                in_table(f)
                    && ring.valid()
                    && !ring.values.is_empty()
                    && ring.values.iter().all(|&p| p > 0)
                    && self.shares.get(f).is_some_and(|&n| n >= 0)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(facility: i32, price: i64) -> Listed {
        Listed {
            facility,
            continent: 0,
            price,
            shares: 100,
        }
    }

    #[test]
    fn the_ring_keeps_twenty_quarters() {
        let mut history = ShareHistory::default();
        for quarter in 0..25 {
            history.observe(quarter, 1, &[listing(3, 50 + i64::from(quarter))]);
        }
        let ring = &history.price[&3];
        assert_eq!((ring.values.len(), ring.first_quarter), (RING, 5));
        assert_eq!(
            (ring.at(5), ring.at(24), ring.at(4)),
            (Some(55), Some(74), None)
        );
        assert_eq!(ring.last_quarter(), Some(24));
        assert_eq!(history.index[0].values.len(), RING);
        assert!(history.valid_for(4, 1));
    }

    #[test]
    fn the_index_does_not_move_when_a_listing_joins_or_leaves() {
        let mut history = ShareHistory::default();
        history.observe(0, 1, &[listing(1, 40), listing(2, 70)]);
        history.observe(1, 1, &[listing(1, 40), listing(2, 70), listing(5, 900)]);
        history.observe(2, 1, &[listing(1, 40), listing(5, 900)]);
        assert_eq!(history.index[0].values, [INDEX_BASE; 3]);
    }

    #[test]
    fn the_index_follows_a_uniform_price_change() {
        let mut history = ShareHistory::default();
        history.observe(0, 1, &[listing(1, 40), listing(2, 70)]);
        history.observe(1, 1, &[listing(1, 80), listing(2, 140)]);
        assert_eq!(history.index[0].values, [INDEX_BASE, 2 * INDEX_BASE]);
        // The weights are the shares of the quarter before.
        let mut heavy = listing(2, 140);
        heavy.shares = 300;
        history.observe(2, 1, &[listing(1, 80), heavy]);
        history.observe(3, 1, &[listing(1, 80), listing(2, 280)]);
        let expected = 2 * INDEX_BASE * (80 * 100 + 280 * 300) / (80 * 100 + 140 * 300);
        assert_eq!(history.index[0].last(), Some(expected));
    }

    #[test]
    fn a_delisted_facility_has_no_ring() {
        let mut history = ShareHistory::default();
        history.observe(0, 1, &[listing(1, 40), listing(2, 70)]);
        history.observe(1, 1, &[listing(2, 70)]);
        assert!(!history.price.contains_key(&1) && !history.shares.contains_key(&1));
        // Listed again, it starts a new ring and is in no index until it has two points.
        history.observe(2, 1, &[listing(1, 400), listing(2, 70)]);
        assert_eq!(history.price[&1].first_quarter, 2);
        assert_eq!(history.index[0].last(), Some(INDEX_BASE));
    }
}
