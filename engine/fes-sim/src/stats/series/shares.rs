//! H2: quarter-end share prices per listing and a share index per continent.
use crate::agents::asset_prices::{share_price, Refs};
use crate::agents::facilities::FacilityTable;
use crate::agents::share_capital::{
    outstanding, ShareCapital, ShareChange, ShareChangeRecord, ShareIssuer,
};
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

/// What became of last quarter's shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Since {
    /// One is now `.0 / .1`, by the bonus issues and the consolidations.
    Split(i128, i128),
    /// They are all gone, by a write-off: the shares of today are a
    /// new listing.
    Cancelled,
}

impl Since {
    pub(crate) const UNCHANGED: Self = Self::Split(1, 1);

    /// Reads a facility's `changes`, the latest first, back from `count` shares today. It ends at
    /// a record that leaves less than no shares, which only a changed save holds.
    fn read<'a>(changes: impl Iterator<Item = &'a ShareChangeRecord>, count: i64) -> Self {
        let mut factor = (1, 1);
        let mut after = count;
        for change in changes {
            let none = after == 0 || after == change.shares;
            if none || change.change == ShareChange::WriteOff as u8 {
                return Self::Cancelled;
            }
            let Some((before, product)) = back(change, after, factor) else {
                break;
            };
            (after, factor) = (before, product);
        }
        Self::Split(factor.0, factor.1)
    }

    /// `held` shares of last quarter at the price of today; none when they are no more, or when
    /// the value does not fit.
    fn value(self, held: i64, price: i64) -> Option<i128> {
        let Self::Split(now, then) = self else {
            return None;
        };
        let value = i128::from(held) * i128::from(price);
        Some(value.checked_mul(now)? / then)
    }
}

/// The shares before `change`, and `factor` in lowest terms with the change in it if it is a
/// split; none when the record cannot be or the factor does not fit.
fn back(
    change: &ShareChangeRecord,
    after: i64,
    factor: (i128, i128),
) -> Option<(i64, (i128, i128))> {
    let before = after.checked_sub(change.shares)?;
    if after <= 0 || before <= 0 {
        return None;
    }
    if !is_split(change) {
        return Some((before, factor));
    }
    let now = factor.0.checked_mul(after.into())?;
    let then = factor.1.checked_mul(before.into())?;
    let shared = gcd(now, then);
    Some((before, (now / shared, then / shared)))
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// A listing at a quarter end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub facility: i32,
    pub continent: usize,
    pub price: i64,
    pub shares: i64,
    pub since: Since,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareHistory {
    /// By facility or complemented company group: coins per share at the quarter end.
    pub price: BTreeMap<i32, Ring>,
    /// Shares outstanding at the last quarter end, keyed as for prices.
    pub shares: BTreeMap<i32, i64>,
    /// By continent, base 10000 at its first point: last quarter's shares at this quarter's
    /// prices over the same shares at last quarter's, chained.
    pub index: Vec<Ring>,
}

fn is_split(record: &ShareChangeRecord) -> bool {
    record.change == ShareChange::BonusIssue as u8
        || record.change == ShareChange::Consolidation as u8
}

/// By facility: the quarter's changes of its shares, the latest first.
fn quarter_changes(capital: &ShareCapital, turn: i32) -> BTreeMap<i32, Vec<&ShareChangeRecord>> {
    let mut changes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for record in capital.records.iter().rev() {
        let issuer = ShareIssuer::from_code(record.issuer_kind, record.issuer);
        let in_quarter = record.turn > turn - WEEKS_PER_QUARTER && record.turn <= turn;
        if let Some(ShareIssuer::Facility(f)) = issuer.filter(|_| in_quarter) {
            changes.entry(f).or_default().push(record);
        }
    }
    changes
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
        let count = |f: i32| outstanding(&ctx.world, config, ShareIssuer::Facility(f)).max(0);
        let changes = quarter_changes(ctx.world.get::<ShareCapital>(), ctx.turn());
        let since = |f: i32| {
            let changes = changes.get(&f)?.iter().copied();
            Some(Since::read(changes, count(f)))
        };
        let mut listed: Vec<Listed> = (0..t.count())
            .filter(|&f| crate::views::is_listed(&ctx.world, r, f))
            .map(|f| Listed {
                facility: f as i32,
                continent: nodes.continent[t.node[f] as usize] as usize,
                price: share_price(&ctx.world, r, f),
                shares: count(f as i32),
                since: since(f as i32).unwrap_or(Since::UNCHANGED),
            })
            .collect();
        use crate::agents::companies::{shares, Companies};
        let first = listed.len();
        for (group, firm) in ctx
            .world
            .try_get::<Companies>()
            .into_iter()
            .flat_map(Companies::iter)
        {
            let Some(price) = shares::share_price(&ctx.world, r, group) else {
                continue;
            };
            let node = ctx.world.get::<crate::agents::GroupTable>().node[group as usize];
            listed.push(Listed {
                facility: !group,
                continent: nodes.continent[node as usize] as usize,
                price,
                shares: firm.shares,
                since: Since::UNCHANGED,
            });
        }
        // Negative keys in ascending order, followed by the facilities in their row order.
        listed[first..].reverse();
        if listed.len() != first {
            listed.rotate_left(first);
        }
        let quarter = Ring::closing_quarter(ctx.turn());
        self.observe(quarter, nodes.continent_count() as usize, &listed);
    }

    /// Last quarter's shares at the price of `now` and at last quarter's; none for a new listing.
    fn held_values(&self, quarter: i32, now: &Listed) -> Option<(i128, i128)> {
        let before = self.price.get(&now.facility)?.at(quarter - 1)?;
        let held = *self.shares.get(&now.facility)?;
        let value = now.since.value(held, now.price)?;
        Some((value, i128::from(before) * i128::from(held)))
    }

    /// `listed` in facility order.
    pub(crate) fn observe(&mut self, quarter: i32, continents: usize, listed: &[Listed]) {
        self.index.resize_with(continents, Ring::default);
        let mut sums = vec![(0_i128, 0_i128); continents];
        for now in listed {
            if let Some((value, before)) = self.held_values(quarter, now) {
                let sum = &mut sums[now.continent];
                sum.0 = sum.0.saturating_add(value);
                sum.1 = sum.1.saturating_add(before);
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
                .is_ok_and(|row| listed[row].since != Since::Cancelled)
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

    pub(crate) fn valid_for(
        &self,
        world: &crate::WorldState,
        facilities: usize,
        continents: usize,
    ) -> bool {
        let valid_count = |f: i32, n: i64| {
            if f < 0 {
                n > 0
            } else {
                (0..=i64::from(i32::MAX)).contains(&n)
            }
        };
        let in_table = |&f: &i32| {
            if f >= 0 {
                return (f as usize) < facilities;
            }
            let group = !f;
            // A company can close between the quarter-end observation and the next save.
            crate::agents::companies::shares::joint(world, group)
                || world
                    .try_get::<crate::agents::GroupTable>()
                    .and_then(|t| t.kind.get(group as usize))
                    == Some(&crate::agents::groups::KIND_CLOSED_COMPANY)
        };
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
                    && self.shares.get(f).is_some_and(|&n| valid_count(*f, n))
            })
    }
}

impl ShareHistory {
    pub(crate) fn clear_facility(&mut self, f: usize) {
        let Self {
            price,
            shares,
            index: _,
        } = self;
        price.remove(&(f as i32));
        shares.remove(&(f as i32));
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let Self {
            price,
            shares,
            index: _,
        } = self;
        let price = price.get(&(f as i32)).map(
            |Ring {
                 first_quarter,
                 values,
             }| { (first_quarter, values) },
        );
        let shares = shares.get(&(f as i32));
        format!("{price:?} {shares:?}")
    }
}

#[cfg(test)]
mod facility_reuse_tests {
    use super::{Listed, ShareHistory, Since};

    #[test]
    fn a_share_price_starts_anew() {
        let listing = |facility, price| Listed {
            facility,
            continent: 0,
            price,
            shares: 100,
            since: Since::UNCHANGED,
        };
        let mut history = ShareHistory::default();
        history.observe(0, 1, &[listing(-2, 20), listing(1, 90)]);
        let index = history.index.clone();
        let company_history = history.price[&-2].clone();

        history.clear_facility(1);
        assert_eq!(history.facility_dump(1), history.facility_dump(2));
        assert_eq!(history.index, index);
        assert_eq!(history.price[&-2], company_history);

        history.observe(8, 1, &[listing(1, 40), listing(2, 40)]);
        assert_eq!(history.facility_dump(1), history.facility_dump(2));
        assert_eq!(history.price[&1].at(0), None);
        assert_eq!(history.price[&1].at(8), Some(40));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::share_capital::{with_desk, Desk};
    use crate::agents::GroupTable;
    use crate::stats::{transfer, Account, TransferKind};

    fn listing(facility: i32, price: i64) -> Listed {
        Listed {
            facility,
            continent: 0,
            price,
            shares: 100,
            since: Since::UNCHANGED,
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
        assert!(history.valid_for(&crate::WorldState::default(), 4, 1));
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
            method: table.method[like],
            method_turn: -1,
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

    /// (change, turn, shares)
    type Change = (ShareChange, i32, i64);

    /// One facility with `held` shares and a price a quarter ago, `count` shares today and the
    /// changes between. A quarter ago a share cost one coin. Gives its history and row.
    fn after(held: i64, count: i32, changes: &[Change]) -> (ShareHistory, i32) {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        with_desk(ctx, |desk| desk.fit());
        let f = listed_row(ctx.world.get::<FacilityTable>());
        let capital = ctx.world.get_mut::<ShareCapital>();
        capital.facility_shares[f] = count;
        let records = changes
            .iter()
            .map(|&(change, turn, shares)| ShareChangeRecord {
                issuer_kind: 1,
                issuer: f as i32,
                change: change as u8,
                turn,
                shares,
                ..Default::default()
            });
        capital.records = records.collect();
        let mut history = ShareHistory::default();
        close(&mut history, ctx, 12);
        let f = f as i32;
        history.price.retain(|&row, _| row == f);
        history.price.get_mut(&f).unwrap().values[0] = 1;
        history.shares = [(f, held)].into();
        close(&mut history, ctx, 25);
        assert!(history.index.iter().all(|ring| ring.last() >= Some(0)));
        (history, f)
    }

    /// The index followed the price, all of it: the facility is in it and its shares are as many.
    fn follows_the_price((history, f): &(ShareHistory, i32)) -> bool {
        let ring = &history.price[f];
        let price = ring.last().unwrap();
        assert!(price > 1 && ring.values.len() == 2);
        let mut rings = history.index.iter();
        rings.any(|ring| ring.last() == Some(INDEX_BASE * price))
    }

    fn unmoved(history: &ShareHistory) -> bool {
        let mut rings = history.index.iter();
        rings.all(|ring| ring.last() == Some(INDEX_BASE))
    }

    #[test]
    fn shares_that_are_all_gone_make_a_new_listing() {
        use ShareChange::{BonusIssue, Consolidation, PaidIssue, WriteOff};
        let to_nothing = [(Consolidation, 14, -91), (Consolidation, 15, -9)];
        let refilled = [to_nothing[0], to_nothing[1], (PaidIssue, 16, 5)];
        let cases: [(i64, i32, &[Change]); 5] = [
            (100, 0, &to_nothing),
            (100, 5, &refilled),
            (100, 100, &[(BonusIssue, 14, 100), (WriteOff, 20, -200)]),
            (200, 200, &[(WriteOff, 14, -200), (BonusIssue, 20, 100)]),
            (300, 100, &[(WriteOff, 14, -300)]),
        ];
        for (held, count, changes) in cases {
            let (history, f) = after(held, count, changes);
            assert!(unmoved(&history), "{changes:?} {:?}", history.index);
            let ring = &history.price[&f];
            assert_eq!((ring.first_quarter, ring.values.len()), (1, 1));
        }
    }

    #[test]
    fn splits_that_cancel_out_leave_no_rounding() {
        use ShareChange::{BonusIssue, Consolidation, PaidIssue};
        let changes = [
            (PaidIssue, 14, 91),
            (Consolidation, 15, -90),
            (BonusIssue, 16, 90),
        ];
        assert!(follows_the_price(&after(9, 100, &changes)));
    }

    #[test]
    fn records_no_desk_wrote_neither_panic_nor_turn_the_index() {
        use ShareChange::{BonusIssue, Consolidation, PaidIssue, WriteOff};
        for change in [WriteOff, BonusIssue, PaidIssue] {
            for shares in [i64::MIN, i64::MAX] {
                after(100, 100, &[(BonusIssue, 14, 50), (change, 15, shares)]);
            }
        }
        after(100, 100, &[(Consolidation, 14, -500), (PaidIssue, 15, 200)]);
    }

    #[test]
    fn a_split_outside_the_quarter_is_not_applied() {
        for turn in [12, 26] {
            let played = after(100, 200, &[(ShareChange::BonusIssue, turn, 100)]);
            assert!(follows_the_price(&played), "{turn}");
        }
    }

    /// The desk floors each holding; one that would leave no share is not carried out.
    #[test]
    fn the_desk_never_consolidates_a_company_to_no_shares() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let mut history = ShareHistory::default();
        close(&mut history, ctx, 12);
        let f = listed_row(ctx.world.get::<FacilityTable>()) as i32;
        let nodes = ctx.services.get::<NodeTable>();
        let node = ctx.world.get::<FacilityTable>().node[f as usize];
        let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
        let homes = crate::agents::asset_prices::households_holder(nation);
        let table = ctx.world.get_mut::<crate::agents::ShareTable>();
        table.add(f, homes, 49 - table.held(f, homes));
        let group = ctx.world.get::<FacilityTable>().group[f as usize];
        let (mint, company) = (Account::Genesis, Account::Group(group));
        transfer(
            &mut ctx.world,
            mint,
            company,
            1 << 30,
            TransferKind::Seeding,
        );
        let issuer = ShareIssuer::Facility(f);
        for (turn, done) in [(14, true), (15, false)] {
            ctx.clock_mut().turn = turn;
            let coins = ctx.world.get::<GroupTable>().cash[group as usize];
            with_desk(ctx, |desk| assert_eq!(desk.consolidate(issuer, 10), done));
            let config = &ctx.services.database.config;
            assert_eq!(outstanding(&ctx.world, config, issuer), 9);
            let paid = coins - ctx.world.get::<GroupTable>().cash[group as usize];
            assert_eq!(paid > 0, done);
        }
        history.price.retain(|&row, _| row == f);
        history.shares.retain(|&row, _| row == f);
        close(&mut history, ctx, 25);
        assert_eq!(history.price[&f].values.len(), 2);
    }
}
