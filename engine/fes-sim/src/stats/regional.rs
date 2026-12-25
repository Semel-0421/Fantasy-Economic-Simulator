//! End-of-week coin stocks and quarter-end model employment. Money is in Q16
//! local coins except for the world total, converted at each observation's rates.
use super::account::MoneyClass;
use super::aggregate::{Scope, MAX_SUM_Q16, QUARTER_HISTORY};
use super::Account;
use crate::agents::private_banks::fund::{fund_values, FundTable};
use crate::agents::private_banks::term::TermBuckets;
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
    /// Money aggregates (C8, C14): weekly sums and closing values of balances by the seat of the
    /// account, at face. Positive balances of accounts that are no bank's.
    pub outside_sum_q16: i128,
    pub outside_close_q16: i128,
    /// Coins the banks keep for demand depositors.
    pub demand_sum_q16: i128,
    pub demand_close_q16: i128,
    /// A bank's own coins.
    pub bank_own_sum_q16: i128,
    pub bank_own_close_q16: i128,
    /// Negative balances, never above 0: debts, which are no money.
    pub overdrawn_sum_q16: i128,
    pub overdrawn_close_q16: i128,
    /// What time depositors are owed, at the bank's seat.
    pub term_sum_q16: i128,
    pub term_close_q16: i128,
    /// Fund units at value, at the bank's seat.
    pub fund_sum_q16: i128,
    pub fund_close_q16: i128,
}

/// A private bank's seat, what its time depositors are owed and the value of its fund.
pub(crate) type BankClaim = (i32, i64, i64);

/// The claims of every private bank, in one pass over the tables; `views::bank_figures` has the
/// same for one bank.
pub(crate) fn bank_claims(ctx: &crate::SimContext) -> Vec<BankClaim> {
    let world = &ctx.world;
    let (Some(private), Some(banks)) = (
        world.try_get::<crate::agents::private_banks::PrivateBanks>(),
        ctx.services.try_get::<crate::world::NodeBanks>(),
    ) else {
        return Vec::new();
    };
    let r = crate::agents::asset_prices::Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks,
    };
    let buckets = world.get::<TermBuckets>();
    let mut term = BTreeMap::<i32, i64>::new();
    for (b, &bank) in buckets.bank.iter().enumerate() {
        *term.entry(bank).or_default() += buckets.idle[b] + buckets.lent[b];
    }
    let (values, funds) = (fund_values(world, r), world.get::<FundTable>());
    let groups = world.get::<crate::agents::GroupTable>();
    let both = private.postal.iter().chain(&private.trade);
    both.filter(|&&bank| bank >= 0)
        .map(|&bank| {
            let owed = term.get(&bank).copied().unwrap_or(0);
            let fund = funds.of_bank(bank).map_or(0, |fund| values[fund]);
            (groups.node[bank as usize], owed, fund)
        })
        .collect()
}

/// The columns of a seat while a week is summed up the node tree.
const HELD: usize = 0;
const PEOPLE: usize = 1;
const JOBS: usize = 2;
const OUTSIDE: usize = 3;
const DEMAND: usize = 4;
const BANK_OWN: usize = 5;
const OVERDRAWN: usize = 6;
const TERM: usize = 7;
const FUND: usize = 8;
type Seat = [i128; 9];

/// Adds a seat to another, its coins at `rate`. People and jobs are counts and keep theirs.
fn add_seat(into: &mut Seat, from: Seat, rate: i128) {
    for (column, (into, from)) in into.iter_mut().zip(from).enumerate() {
        *into += from
            * if matches!(column, PEOPLE | JOBS) {
                1
            } else {
                rate
            };
    }
}

impl RegionalTotals {
    /// Mean M1 of the period: coins outside the banks and demand deposits.
    pub fn m1_mean_q16(&self, weeks: u32) -> i128 {
        (self.outside_sum_q16 + self.demand_sum_q16) / i128::from(weeks.max(1))
    }

    /// Mean M2: M1 and what time depositors and fund holders are owed.
    pub fn m2_mean_q16(&self, weeks: u32) -> i128 {
        self.m1_mean_q16(weeks) + (self.term_sum_q16 + self.fund_sum_q16) / i128::from(weeks.max(1))
    }

    /// The money classes hold a period's stocks, none below zero but the debts and none of those
    /// above, and the classes of the coins are the coins held: below zero in a week whose debts
    /// are more than its coins.
    fn money_valid(&self, max_sum: i128) -> bool {
        let stock =
            |sum: i128, close: i128| (0..=max_sum).contains(&sum) && (0..=sum).contains(&close);
        stock(self.outside_sum_q16, self.outside_close_q16)
            && stock(self.demand_sum_q16, self.demand_close_q16)
            && stock(self.bank_own_sum_q16, self.bank_own_close_q16)
            && stock(self.term_sum_q16, self.term_close_q16)
            && stock(self.fund_sum_q16, self.fund_close_q16)
            && (-max_sum..=0).contains(&self.overdrawn_sum_q16)
            && (self.overdrawn_sum_q16..=0).contains(&self.overdrawn_close_q16)
            && self.held_sum_q16
                == self.outside_sum_q16
                    + self.demand_sum_q16
                    + self.bank_own_sum_q16
                    + self.overdrawn_sum_q16
            && self.held_close_q16
                == self.outside_close_q16
                    + self.demand_close_q16
                    + self.bank_own_close_q16
                    + self.overdrawn_close_q16
    }

    /// One week's stocks of a seat, `scale` raw units a coin; `issued` is already scaled.
    fn week(seat: Seat, scale: i128, issued: i128) -> Self {
        let at = |column: usize| seat[column] * scale;
        Self {
            held_sum_q16: at(HELD),
            held_close_q16: at(HELD),
            issued_sum_q16: issued,
            issued_close_q16: issued,
            population_sum: seat[PEOPLE],
            employed_sum_q16: seat[JOBS],
            outside_sum_q16: at(OUTSIDE),
            outside_close_q16: at(OUTSIDE),
            demand_sum_q16: at(DEMAND),
            demand_close_q16: at(DEMAND),
            bank_own_sum_q16: at(BANK_OWN),
            bank_own_close_q16: at(BANK_OWN),
            overdrawn_sum_q16: at(OVERDRAWN),
            overdrawn_close_q16: at(OVERDRAWN),
            term_sum_q16: at(TERM),
            term_close_q16: at(TERM),
            fund_sum_q16: at(FUND),
            fund_close_q16: at(FUND),
        }
    }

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
        self.outside_sum_q16 += later.outside_sum_q16;
        self.demand_sum_q16 += later.demand_sum_q16;
        self.bank_own_sum_q16 += later.bank_own_sum_q16;
        self.overdrawn_sum_q16 += later.overdrawn_sum_q16;
        self.term_sum_q16 += later.term_sum_q16;
        self.fund_sum_q16 += later.fund_sum_q16;
        self.outside_close_q16 = later.outside_close_q16;
        self.demand_close_q16 = later.demand_close_q16;
        self.bank_own_close_q16 = later.bank_own_close_q16;
        self.overdrawn_close_q16 = later.overdrawn_close_q16;
        self.term_close_q16 = later.term_close_q16;
        self.fund_close_q16 = later.fund_close_q16;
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

    fn add_week(&mut self, scope: Scope, week: RegionalTotals) {
        self.by_scope.entry(scope).or_default().add_later(week);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionalEvidence {
    pub current: RegionalPeriod,
    pub quarters: VecDeque<RegionalPeriod>,
    pub yearly: VecDeque<RegionalPeriod>,
}

impl RegionalEvidence {
    /// `claims` are the week's `bank_claims`.
    pub(crate) fn finish_week(
        &mut self,
        world: &WorldState,
        nodes: &NodeTable,
        claims: &[BankClaim],
    ) {
        let Some(labor) = world.try_get::<LaborState>() else {
            return;
        };
        let clock = world.get::<SimClock>();
        let currency = world.get::<CurrencyState>();
        let mut seats: Vec<Seat> = vec![[0; 9]; nodes.count()];
        let groups = world.get::<crate::agents::GroupTable>();
        // Each entry by itself: a debt in one entry of an account hides no coins in another.
        for (account, balance) in Account::balances(world).filter(|(_, amount)| *amount != 0) {
            let seat = &mut seats[account.node(world) as usize];
            seat[HELD] += i128::from(balance);
            let class = if balance < 0 {
                OVERDRAWN
            } else {
                match account.money_class(groups) {
                    MoneyClass::Outside => OUTSIDE,
                    MoneyClass::Demand => DEMAND,
                    // Neither is money; the saved row has one column for both.
                    MoneyClass::BankOwn | MoneyClass::Hoarded => BANK_OWN,
                }
            };
            seat[class] += i128::from(balance);
        }
        for &(node, term, fund) in claims {
            seats[node as usize][TERM] += i128::from(term);
            seats[node as usize][FUND] += i128::from(fund);
        }
        if clock.is_quarter_end() {
            let purses = world.get::<PurseState>();
            for (node, &pop) in world.get::<HouseholdState>().population.iter().enumerate() {
                seats[node][PEOPLE] = i128::from(pop);
                seats[node][JOBS] = i128::from(pop)
                    * i128::from(labor.employment[purses.node_float[node] as usize]);
            }
        }
        let period = &mut self.current;
        period.year = clock.year() + 1;
        period.quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
        period.weeks += 1;
        let (mut world_seat, mut world_issued): (Seat, i128) = ([0; 9], 0);
        let unit = i128::from(Fx::ONE_RAW);
        // NodeTable is sorted by level; all descendants have contributed before each parent.
        for node in (0..nodes.count()).rev() {
            let seat = seats[node];
            let parent = nodes.parent[node];
            if parent >= 0 {
                add_seat(&mut seats[parent as usize], seat, 1);
            }
            let (scope, issued) = match nodes.level_of(node as i32) {
                WorldLevel::Region => (Scope::Region(node as i32), 0),
                WorldLevel::Nation => (Scope::Nation(node as i32), 0),
                WorldLevel::Continent => {
                    let c = nodes.continent[node] as usize;
                    let issued = i128::from(currency.coin_supply[c]);
                    let rate = i128::from(currency.exchange_rate[c].raw());
                    add_seat(&mut world_seat, seat, rate);
                    world_issued += issued * rate;
                    (Scope::Continent(c as i32), issued)
                }
                _ => continue,
            };
            period.add_week(scope, RegionalTotals::week(seat, unit, issued * unit));
        }
        period.add_week(
            Scope::World,
            RegionalTotals::week(world_seat, 1, world_issued),
        );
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
        super::aggregate::push_year(&mut self.yearly, annual);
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
                    in_range
                        && r.money_valid(
                            MAX_SUM_Q16 / i128::from(WEEKS_PER_YEAR) * i128::from(p.weeks),
                        )
                        && (0..=MAX_SUM_Q16).contains(&r.issued_sum_q16)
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
            && super::aggregate::valid_history(&self.quarters, &self.yearly, valid, key)
    }
}

#[cfg(test)]
#[path = "regional_tests.rs"]
mod tests;
