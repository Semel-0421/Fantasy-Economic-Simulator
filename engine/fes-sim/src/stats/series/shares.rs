//! H2: quarter-end share prices per listing and a share index per continent.
use crate::agents::asset_prices::{share_price, Refs};
use crate::agents::facilities::FacilityTable;
use crate::agents::share_capital::{
    outstanding, ShareCapital, ShareChange, ShareChangeRecord, ShareIssuer,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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
    /// Last quarter's shares in the shares of today, when a split changed their number.
    pub restated: Option<i64>,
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

fn is_split(record: &ShareChangeRecord) -> bool {
    record.change == ShareChange::BonusIssue as u8
        || record.change == ShareChange::Consolidation as u8
}

/// The shares after and before each split of a company, from `count` shares today back through
/// its `changes`, the latest first.
fn splits<'a>(changes: impl Iterator<Item = &'a ShareChangeRecord>, count: i64) -> Vec<(i64, i64)> {
    let mut after = count;
    let mut splits = Vec::new();
    for change in changes {
        // A write-off cancels every share and starts a new count.
        let written_off = change.change == ShareChange::WriteOff as u8;
        let kept = if written_off { 0 } else { after };
        let before = kept - change.shares;
        if is_split(change) && before > 0 {
            splits.push((after, before));
        }
        after = before;
    }
    splits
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
        let config = &ctx.services.database.config;
        let count = |f: i32| outstanding(&ctx.world, config, ShareIssuer::Facility(f));
        let restated = self.restated(ctx.world.get::<ShareCapital>(), ctx.turn(), count);
        let listed: Vec<Listed> = (0..t.count())
            .filter(|&f| crate::views::is_listed(t, r, f))
            .map(|f| Listed {
                facility: f as i32,
                continent: nodes.continent[t.node[f] as usize] as usize,
                price: share_price(&ctx.world, r, f),
                shares: count(f as i32),
                restated: restated.get(&(f as i32)).copied(),
            })
            .collect();
        let quarter = Ring::closing_quarter(ctx.turn());
        self.observe(quarter, nodes.continent_count() as usize, &listed);
    }

    /// Last quarter's shares in the shares of today, by facility with a bonus issue or a
    /// consolidation since then: it changed their number and their price, not their worth.
    fn restated(
        &self,
        capital: &ShareCapital,
        turn: i32,
        count: impl Fn(i32) -> i64,
    ) -> BTreeMap<i32, i64> {
        let changes = || {
            let records = capital.records.iter().rev();
            records.filter(|r| {
                r.turn > turn - WEEKS_PER_QUARTER
                    && ShareIssuer::from_code(r.issuer_kind, r.issuer)
                        == Some(ShareIssuer::Facility(r.issuer))
            })
        };
        let split: BTreeSet<i32> = changes()
            .filter(|r| is_split(r))
            .map(|r| r.issuer)
            .collect();
        let held = split
            .into_iter()
            .filter_map(|f| Some((f, *self.shares.get(&f)?)));
        held.map(|(f, held)| {
            let splits = splits(changes().filter(|r| r.issuer == f), count(f));
            let forward = splits.into_iter().rev();
            let now = forward.fold(held, |held, (after, before)| {
                let product = i128::from(held) * i128::from(after);
                i64::try_from(product / i128::from(before)).unwrap_or(i64::MAX)
            });
            (f, now)
        })
        .collect()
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
                sum.0 += i128::from(now.price) * i128::from(now.restated.unwrap_or(held));
                sum.1 += i128::from(before) * i128::from(held);
            }
        }
        for (ring, (now, before)) in self.index.iter_mut().zip(sums) {
            let last = ring.last().unwrap_or(INDEX_BASE);
            let value = if before > 0 {
                let product = i128::from(last).checked_mul(now);
                product
                    .and_then(|product| i64::try_from(product / before).ok())
                    .unwrap_or(i64::MAX)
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
                    && self
                        .shares
                        .get(f)
                        .is_some_and(|n| (0..=i64::from(i32::MAX)).contains(n))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::share_capital::{with_desk, Desk};

    fn listing(facility: i32, price: i64) -> Listed {
        Listed {
            facility,
            continent: 0,
            price,
            shares: 100,
            restated: None,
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

    #[test]
    fn an_index_past_the_range_is_held_at_its_end() {
        let mut history = ShareHistory::default();
        let heavy = |price| Listed {
            shares: i64::MAX,
            ..listing(1, price)
        };
        history.observe(0, 1, &[heavy(1 << 40)]);
        history.index[0].values[0] = i64::MAX;
        history.observe(1, 1, &[heavy(1 << 40)]);
        assert_eq!(history.index[0].last(), Some(i64::MAX));
    }

    fn close(history: &mut ShareHistory, ctx: &mut SimContext, turn: i32) {
        ctx.clock_mut().turn = turn;
        history.close_quarter(ctx);
    }

    #[test]
    fn a_facility_founded_after_the_counts_were_fitted_has_the_starting_count() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let config = ctx.services.database.config.clone();
        with_desk(ctx, |desk| desk.fit());
        let table = ctx.world.get_mut::<FacilityTable>();
        let (like, new) = (listed_row(table), table.count());
        table.add(crate::agents::facilities::NewFacility {
            node: table.node[like],
            def_index: table.def_index[like],
            owner: table.owner[like],
            mode: table.mode[like],
            level: 1,
            efficiency: fes_core::Fx::ONE,
            cash: 1_000,
        });
        table.group[new] = table.group[like];
        assert_eq!(ctx.world.get::<ShareCapital>().facility_shares.len(), new);
        let mut history = ShareHistory::default();
        close(&mut history, ctx, 12);
        let shares = i64::from(config.facility_shares);
        assert_eq!(history.shares.get(&(new as i32)), Some(&shares));
    }

    /// A listed facility of the fixture.
    fn listed_row(table: &FacilityTable) -> usize {
        let mut rows = 0..table.count();
        rows.find(|&f| table.owner[f] < 0 && table.group[f] >= 0 && table.level[f] > 0)
            .unwrap()
    }

    /// The index of the facility's continent after `change` between two closes, all else equal.
    fn index_after(change: impl FnOnce(&mut Desk, ShareIssuer)) -> i64 {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let mut history = ShareHistory::default();
        close(&mut history, ctx, 12);
        let dearest = history.price.iter().max_by_key(|(_, ring)| ring.last());
        let f = *dearest.unwrap().0;
        history.price.retain(|&row, _| row == f);
        history.shares.retain(|&row, _| row == f);
        ctx.clock_mut().turn = 20;
        with_desk(ctx, |desk| change(desk, ShareIssuer::Facility(f)));
        close(&mut history, ctx, 25);
        let nodes = ctx.services.get::<NodeTable>();
        let node = ctx.world.get::<FacilityTable>().node[f as usize];
        history.index[nodes.continent[node as usize] as usize]
            .last()
            .unwrap()
    }

    /// Within the coin a price is rounded to.
    #[test]
    fn a_bonus_issue_alone_leaves_the_index() {
        let index = index_after(|desk, issuer| desk.bonus_issue(issuer, 2));
        assert!((INDEX_BASE - index).abs() <= 100, "{index}");
    }

    #[test]
    fn a_consolidation_alone_leaves_the_index() {
        let index = index_after(|desk, issuer| assert!(desk.consolidate(issuer, 2)));
        assert!((INDEX_BASE - index).abs() <= 100, "{index}");
    }
}
