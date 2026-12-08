//! End-of-week coin stocks and quarter-end model employment. Money is in Q16
//! local coins except for the world total, converted at each observation's rates.
use super::aggregate::{Scope, QUARTER_HISTORY, YEAR_HISTORY};
use super::Account;
use crate::agents::{LaborState, PurseState};
use crate::clock::{SimClock, WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::{CurrencyState, HouseholdState};
use crate::world::{NodeTable, WorldState};
use fes_core::{Fx, WorldLevel};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionalTotals {
    /// Weekly stock in actual coin-holding accounts, including pooled cash and reserves.
    pub held_sum_q16: i128,
    pub held_close_q16: i128,
    /// Issuer's coin-supply series. Only continents and the world have an issuer total.
    pub issued_sum_q16: i128,
    pub issued_close_q16: i128,
    /// Population weights across observed quarter ends (person-quarters for annual rows).
    pub population_sum: i128,
    /// Population times its purse's modeled employment rate, in Q16 person-quarters.
    pub employed_sum_q16: i128,
}

impl RegionalTotals {
    pub(crate) fn employment_bps(&self) -> Option<i128> {
        (self.population_sum > 0).then(|| {
            self.employed_sum_q16 * 10_000 / (self.population_sum * i128::from(Fx::ONE_RAW))
        })
    }

    fn add_later(&mut self, later: Self) {
        self.held_sum_q16 += later.held_sum_q16;
        self.issued_sum_q16 += later.issued_sum_q16;
        self.held_close_q16 = later.held_close_q16;
        self.issued_close_q16 = later.issued_close_q16;
        self.population_sum += later.population_sum;
        self.employed_sum_q16 += later.employed_sum_q16;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionalPeriod {
    pub year: i32,
    pub quarter: u8,
    pub weeks: u32,
    pub by_scope: BTreeMap<Scope, RegionalTotals>,
}

impl RegionalPeriod {
    pub fn complete(&self) -> bool {
        self.weeks
            == if self.quarter == 0 {
                WEEKS_PER_YEAR
            } else {
                WEEKS_PER_QUARTER
            } as u32
    }

    fn add_week(&mut self, scope: Scope, held: i128, issued: i128, people: i128, employed: i128) {
        self.by_scope
            .entry(scope)
            .or_default()
            .add_later(RegionalTotals {
                held_sum_q16: held,
                held_close_q16: held,
                issued_sum_q16: issued,
                issued_close_q16: issued,
                population_sum: people,
                employed_sum_q16: employed,
            });
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionalEvidence {
    pub current: RegionalPeriod,
    pub quarters: VecDeque<RegionalPeriod>,
    pub yearly: VecDeque<RegionalPeriod>,
}

impl RegionalEvidence {
    pub(crate) fn finish_week(&mut self, world: &WorldState, nodes: &NodeTable) {
        let Some(labor) = world.try_get::<LaborState>() else {
            return;
        };
        let clock = world.get::<SimClock>();
        let currency = world.get::<CurrencyState>();
        let mut seats = vec![[0_i128; 3]; nodes.count()];
        for (account, balance) in Account::balances(world).filter(|(_, amount)| *amount != 0) {
            seats[account.node(world) as usize][0] += i128::from(balance);
        }
        if clock.is_quarter_end() {
            let purses = world.get::<PurseState>();
            for (node, &pop) in world.get::<HouseholdState>().population.iter().enumerate() {
                seats[node][1] = i128::from(pop);
                seats[node][2] = i128::from(pop)
                    * i128::from(labor.employment[purses.node_float[node] as usize]);
            }
        }
        let period = &mut self.current;
        period.year = clock.year() + 1;
        period.quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
        period.weeks += 1;
        let (mut world_held, mut world_issued, mut people, mut employed) = (0, 0, 0, 0);
        let unit = i128::from(Fx::ONE_RAW);
        // NodeTable is sorted by level; all descendants have contributed before each parent.
        for node in (0..nodes.count()).rev() {
            let [cash, population, jobs] = seats[node];
            let parent = nodes.parent[node];
            if parent >= 0 {
                let higher = &mut seats[parent as usize];
                higher[0] += cash;
                higher[1] += population;
                higher[2] += jobs;
            }
            let (scope, issued) = match nodes.level_of(node as i32) {
                WorldLevel::Region => (Scope::Region(node as i32), 0),
                WorldLevel::Nation => (Scope::Nation(node as i32), 0),
                WorldLevel::Continent => {
                    let c = nodes.continent[node] as usize;
                    let issued = i128::from(currency.coin_supply[c]);
                    let rate = i128::from(currency.exchange_rate[c].raw());
                    world_held += cash * rate;
                    world_issued += issued * rate;
                    people += population;
                    employed += jobs;
                    (Scope::Continent(c as i32), issued)
                }
                _ => continue,
            };
            period.add_week(scope, cash * unit, issued * unit, population, jobs);
        }
        period.add_week(Scope::World, world_held, world_issued, people, employed);
        if clock.is_quarter_end() {
            self.close_quarter();
        }
    }

    fn close_quarter(&mut self) {
        let (year, quarter) = (self.current.year, self.current.quarter);
        self.quarters.push_back(std::mem::take(&mut self.current));
        if self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_front();
        }
        if quarter != 4 {
            return;
        }
        let mut annual = RegionalPeriod {
            year,
            ..Default::default()
        };
        for q in self.quarters.iter().filter(|q| q.year == year) {
            annual.weeks += q.weeks;
            for (&scope, &row) in &q.by_scope {
                annual.by_scope.entry(scope).or_default().add_later(row);
            }
        }
        self.yearly.push_back(annual);
        if self.yearly.len() > YEAR_HISTORY {
            self.yearly.pop_front();
        }
    }

    pub(crate) fn valid_for(&self, world: &WorldState) -> bool {
        let Some(purses) = world.try_get::<PurseState>() else {
            return self == &Self::default();
        };
        let key = |p: &RegionalPeriod| (p.year, p.quarter);
        let valid = |p: &RegionalPeriod, annual: bool| {
            let weeks = if annual {
                WEEKS_PER_YEAR
            } else {
                WEEKS_PER_QUARTER
            } as u32;
            let quarter_valid = if annual {
                p.quarter == 0
            } else {
                (1..=4).contains(&p.quarter)
            };
            let max_population =
                purses.node_float.len() as i128 * i128::from(i64::MAX) * if annual { 4 } else { 1 };
            (1..=i32::MAX / WEEKS_PER_YEAR + 1).contains(&p.year)
                && quarter_valid
                && (1..=weeks).contains(&p.weeks)
                && p.by_scope.contains_key(&Scope::World)
                && p.by_scope.iter().all(|(&scope, r)| {
                    let in_range = match scope {
                        Scope::World => true,
                        Scope::Continent(c) => (c as usize) < purses.continent_count,
                        Scope::Nation(n) => (world.account_nation_node(0)
                            ..world.account_nation_node(purses.nation_count as i32))
                            .contains(&n),
                        Scope::Region(n) => (n as usize) < purses.node_float.len(),
                    };
                    let max_stock_sum =
                        (i128::MAX / i128::from(WEEKS_PER_YEAR)) * i128::from(p.weeks);
                    in_range
                        && (0..=max_stock_sum).contains(&r.held_sum_q16)
                        && (0..=r.held_sum_q16).contains(&r.held_close_q16)
                        && (0..=max_stock_sum).contains(&r.issued_sum_q16)
                        && (0..=r.issued_sum_q16).contains(&r.issued_close_q16)
                        && (matches!(scope, Scope::World | Scope::Continent(_))
                            || r.issued_sum_q16 == 0)
                        && (0..=max_population).contains(&r.population_sum)
                        && (0..=r.population_sum * i128::from(Fx::ONE_RAW))
                            .contains(&r.employed_sum_q16)
                })
        };
        (self.current == RegionalPeriod::default()
            || (valid(&self.current, false)
                && self.current.weeks < WEEKS_PER_QUARTER as u32
                && self
                    .current
                    .by_scope
                    .values()
                    .all(|r| r.population_sum == 0)
                && self
                    .quarters
                    .back()
                    .is_none_or(|last| key(last) < key(&self.current))))
            && self.quarters.len() <= QUARTER_HISTORY
            && self.quarters.iter().all(|p| valid(p, false))
            && self.quarters.iter().map(key).is_sorted_by(|a, b| a < b)
            && self.yearly.len() <= YEAR_HISTORY
            && self.yearly.iter().all(|p| valid(p, true))
            && self.yearly.iter().map(key).is_sorted_by(|a, b| a < b)
    }
}

#[cfg(test)]
#[path = "regional_tests.rs"]
mod tests;
