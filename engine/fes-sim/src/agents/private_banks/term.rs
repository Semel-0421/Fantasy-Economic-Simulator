//! Time deposits: money left at a bank until a date, which the bank may lend only to loans that end
//! before that date (Plan 4a Task 7, rules T1 to T9, L2).
use super::lender::{loan_rate, LenderId, Owed};
use super::{shares, PrivateBanks};
use crate::agents::bond_desk::depositors;
use crate::agents::columns::{read_list, write_col};
use crate::clock::SimClock;
use crate::context::SimContext;
use crate::economy::credibility::Credibility;
use crate::economy::national_credibility::{count_entrusted, move_custody, GroupDeposits};
use crate::economy::HouseholdCash;
use crate::stats::{
    read_account_code, transfer, write_account_code, Account, Accrual, TransferKind,
};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::money::{LEAST_DEPOSIT, LEAST_TERM_LOAN_PART};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// The borrower id of the player's loans in `TermFunding`.
pub const PLAYER_BORROWER: i32 = -1;
/// Weeks of lent shares an advertised rate averages.
pub const HISTORY_WEEKS: usize = 13;
/// The term NPC depositors choose.
const NPC_TERM_WEEKS: i32 = 52;

/// The coins each bank keeps for time deposits, its buckets by maturity, and the lent share of
/// each term over the last quarter (`agents.term_buckets`, version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TermBuckets {
    /// Per group there was at the start: the `BankTerm` balance.
    pub coins: Vec<i64>,
    pub bank: Vec<i32>,
    pub term: Vec<i32>,
    pub matures: Vec<i32>,
    /// Coins in the bucket that are not out on loan.
    pub idle: Vec<i64>,
    /// Principal out on loan.
    pub lent: Vec<i64>,
    /// Interest received for the depositors, after the bank's margin.
    pub interest: Vec<i64>,
    /// Loans the bucket still funds.
    pub open_claims: Vec<i32>,
    /// Per bank slot (nation × 2 + 0 postal, 1 trade), term and week: lent share in permille, -1
    /// for a week with no money of that term.
    pub history: Vec<i32>,
    pub history_at: i32,
}

/// Who holds what in each bucket (`agents.term_deposits`, version 1). The principal of a bucket's
/// deposits adds up to its idle and lent coins.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TermDeposits {
    pub bucket: Vec<i32>,
    pub holder: Vec<Account>,
    pub principal: Vec<i64>,
}

/// Which buckets funded which loan (`agents.term_funding`, version 1). A loan is named by its
/// lender bank and borrower (`PLAYER_BORROWER` or the NPC loan's borrower), which stay put while
/// loan rows move.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TermFunding {
    pub bank: Vec<i32>,
    pub borrower: Vec<i32>,
    pub bucket: Vec<i32>,
    /// Principal still out from the bucket.
    pub amount: Vec<i64>,
    /// What the loan still owes the bucket: principal and its interest.
    pub due: Vec<i64>,
}

impl TermBuckets {
    pub(super) fn new(groups: usize, nations: usize, terms: usize) -> Self {
        Self {
            coins: vec![0; groups],
            history: vec![-1; nations * 2 * terms * HISTORY_WEEKS],
            ..Self::default()
        }
    }

    pub fn count(&self) -> usize {
        self.bank.len()
    }

    fn remove(&mut self, b: usize) {
        self.bank.swap_remove(b);
        self.term.swap_remove(b);
        self.matures.swap_remove(b);
        self.idle.swap_remove(b);
        self.lent.swap_remove(b);
        self.interest.swap_remove(b);
        self.open_claims.swap_remove(b);
    }
}

impl TermDeposits {
    pub fn count(&self) -> usize {
        self.bucket.len()
    }

    /// Rows of bucket `b`.
    pub fn rows(&self, b: usize) -> Vec<usize> {
        (0..self.count())
            .filter(|&r| self.bucket[r] == b as i32)
            .collect()
    }

    /// What `holder` holds in all buckets of `bank`.
    pub fn held(&self, buckets: &TermBuckets, holder: Account, bank: i32) -> i64 {
        (0..self.count())
            .filter(|&r| self.holder[r] == holder && buckets.bank[self.bucket[r] as usize] == bank)
            .map(|r| self.principal[r])
            .sum()
    }
}

impl TermFunding {
    pub fn count(&self) -> usize {
        self.bank.len()
    }

    fn rows_of(&self, bank: i32, borrower: i32) -> Vec<usize> {
        (0..self.count())
            .filter(|&r| self.bank[r] == bank && self.borrower[r] == borrower)
            .collect()
    }

    fn push(&mut self, bank: i32, borrower: i32, bucket: i32, amount: i64, due: i64) {
        self.bank.push(bank);
        self.borrower.push(borrower);
        self.bucket.push(bucket);
        self.amount.push(amount);
        self.due.push(due);
    }

    fn remove(&mut self, r: usize) {
        self.bank.swap_remove(r);
        self.borrower.swap_remove(r);
        self.bucket.swap_remove(r);
        self.amount.swap_remove(r);
        self.due.swap_remove(r);
    }
}

impl Component for TermBuckets {
    fn key(&self) -> &'static str {
        "agents.term_buckets"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.coins);
        write_col(w, &self.bank);
        write_col(w, &self.term);
        write_col(w, &self.matures);
        write_col(w, &self.idle);
        write_col(w, &self.lent);
        write_col(w, &self.interest);
        write_col(w, &self.open_claims);
        write_col(w, &self.history);
        let _ = w.write_i32(self.history_at);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.coins)?;
        read_list(r, &mut self.bank)?;
        read_list(r, &mut self.term)?;
        read_list(r, &mut self.matures)?;
        read_list(r, &mut self.idle)?;
        read_list(r, &mut self.lent)?;
        read_list(r, &mut self.interest)?;
        read_list(r, &mut self.open_claims)?;
        read_list(r, &mut self.history)?;
        self.history_at = r.read_i32()?;
        let n = self.bank.len();
        let lengths = [
            self.term.len(),
            self.matures.len(),
            self.idle.len(),
            self.lent.len(),
            self.interest.len(),
            self.open_claims.len(),
        ];
        if lengths.iter().any(|&l| l != n) {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

impl Component for TermDeposits {
    fn key(&self) -> &'static str {
        "agents.term_deposits"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.bucket);
        write_col(w, &self.principal);
        for &holder in &self.holder {
            write_account_code(holder, w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.bucket)?;
        read_list(r, &mut self.principal)?;
        if self.bucket.len() != self.principal.len() {
            return Err(IoError::InvalidLength);
        }
        self.holder = (0..self.bucket.len())
            .map(|_| read_account_code(r))
            .collect::<Result<_, _>>()?;
        Ok(())
    }
}

impl Component for TermFunding {
    fn key(&self) -> &'static str {
        "agents.term_funding"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.bank);
        write_col(w, &self.borrower);
        write_col(w, &self.bucket);
        write_col(w, &self.amount);
        write_col(w, &self.due);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.bank)?;
        read_list(r, &mut self.borrower)?;
        read_list(r, &mut self.bucket)?;
        read_list(r, &mut self.amount)?;
        read_list(r, &mut self.due)?;
        let n = self.bank.len();
        if [
            self.borrower.len(),
            self.bucket.len(),
            self.amount.len(),
            self.due.len(),
        ]
        .iter()
        .any(|&l| l != n)
        {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

/// `amount` shared by `weights`, rounded down; what is left goes to the largest weight, lowest
/// index on a tie, and while `amount` is within the weights never past a weight, then to the next
/// largest.
pub fn split(amount: i64, weights: &[i64]) -> Vec<i64> {
    let total: i64 = weights.iter().sum();
    if total <= 0 {
        return vec![0; weights.len()];
    }
    let capped = amount <= total;
    let mut parts: Vec<i64> = weights
        .iter()
        .map(|&w| (i128::from(amount) * i128::from(w) / i128::from(total)) as i64)
        .collect();
    let mut left = amount - parts.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(weights[i]), i));
    for i in order {
        let room = if capped {
            (weights[i] - parts[i]).min(left)
        } else {
            left
        };
        parts[i] += room;
        left -= room;
    }
    parts
}

fn safety_weeks(config: &SimulationConfig) -> i32 {
    if config.bank_term_safety_weeks >= 0 {
        config.bank_term_safety_weeks
    } else {
        config.loan_grace_weeks + config.auction_weeks
    }
}

fn turn(world: &WorldState) -> i32 {
    world.get::<SimClock>().turn
}

/// Opens a time deposit of `holder`'s coins; returns what was paid in, 0 for a term the banks do
/// not offer.
pub fn open_deposit(
    world: &mut WorldState,
    config: &SimulationConfig,
    holder: Account,
    bank: i32,
    term_weeks: i32,
    amount: i64,
) -> i64 {
    if !config.bank_term_weeks.contains(&term_weeks) || amount <= 0 {
        return 0;
    }
    let paid = transfer(
        world,
        holder,
        Account::BankTerm(bank),
        amount,
        TransferKind::Deposit,
    );
    if paid <= 0 {
        return 0;
    }
    if let Account::Households(node) = holder {
        world.get_mut::<HouseholdCash>().saved_year[node as usize] += paid;
    }
    let matures = turn(world) + term_weeks;
    let buckets = world.get_mut::<TermBuckets>();
    let found = (0..buckets.count()).rposition(|b| {
        buckets.bank[b] == bank && buckets.matures[b] == matures && buckets.term[b] == term_weeks
    });
    let b = found.unwrap_or_else(|| {
        buckets.bank.push(bank);
        buckets.term.push(term_weeks);
        buckets.matures.push(matures);
        buckets.idle.push(0);
        buckets.lent.push(0);
        buckets.interest.push(0);
        buckets.open_claims.push(0);
        buckets.count() - 1
    });
    buckets.idle[b] += paid;
    let deposits = world.get_mut::<TermDeposits>();
    deposits.bucket.push(b as i32);
    deposits.holder.push(holder);
    deposits.principal.push(paid);
    paid
}

/// Buckets of `bank` a loan whose last instalment is due in `last_instalment_week` may draw on,
/// earliest first (rule T3). None: capital only.
fn eligible_buckets(
    world: &WorldState,
    config: &SimulationConfig,
    bank: i32,
    last_instalment_week: Option<i32>,
) -> Vec<usize> {
    let Some(week) = last_instalment_week else {
        return Vec::new();
    };
    let from = week.saturating_add(safety_weeks(config));
    let buckets = world.get::<TermBuckets>();
    let mut rows: Vec<usize> = (0..buckets.count())
        .filter(|&b| {
            buckets.bank[b] == bank
                && buckets.matures[b] >= from
                && buckets.idle[b] >= LEAST_TERM_LOAN_PART
        })
        .collect();
    rows.sort_by_key(|&b| (buckets.matures[b], b));
    rows
}

/// What a loan of `amount` takes from each eligible bucket, earliest first: nothing or at least
/// `LEAST_TERM_LOAN_PART`.
fn loan_parts(
    world: &WorldState,
    config: &SimulationConfig,
    bank: i32,
    last_instalment_week: Option<i32>,
    amount: i64,
) -> Vec<(i32, i64)> {
    let idle = &world.get::<TermBuckets>().idle;
    let mut left = amount;
    eligible_buckets(world, config, bank, last_instalment_week)
        .into_iter()
        .map_while(|b| {
            let take = idle[b].min(left);
            left -= take;
            (take >= LEAST_TERM_LOAN_PART).then_some((b as i32, take))
        })
        .collect()
}

/// What `draw` takes for `amount`, less than a `LEAST_TERM_LOAN_PART` under it while the buckets
/// hold it.
pub fn eligible(
    world: &WorldState,
    config: &SimulationConfig,
    bank: i32,
    last_instalment_week: Option<i32>,
    amount: i64,
) -> i64 {
    let parts = loan_parts(world, config, bank, last_instalment_week, amount);
    parts.iter().map(|&(_, part)| part).sum()
}

/// Takes the parts of a loan of `amount` off the buckets; the caller moves the coins.
pub fn draw(
    world: &mut WorldState,
    config: &SimulationConfig,
    bank: i32,
    last_instalment_week: Option<i32>,
    amount: i64,
) -> Vec<(i32, i64)> {
    let parts = loan_parts(world, config, bank, last_instalment_week, amount);
    let buckets = world.get_mut::<TermBuckets>();
    for &(b, part) in &parts {
        buckets.idle[b as usize] -= part;
        buckets.lent[b as usize] += part;
    }
    parts
}

/// A repayment that came into `BankTerm`: the principal is idle again, the margin of the interest
/// is the bank's, the rest the depositors'.
pub fn repay(
    world: &mut WorldState,
    config: &SimulationConfig,
    bucket: i32,
    (principal, interest): (i64, i64),
) {
    let b = bucket as usize;
    let bank = world.get::<TermBuckets>().bank[b];
    let margin_permille = i64::from(shares::policy(world, config, bank).term_margin_permille);
    let margin = interest * margin_permille / 1000;
    let margin = transfer(
        world,
        Account::BankTerm(bank),
        Account::Group(bank),
        margin,
        TransferKind::Fee,
    );
    let buckets = world.get_mut::<TermBuckets>();
    buckets.lent[b] -= principal;
    buckets.idle[b] += principal;
    buckets.interest[b] += interest - margin;
}

/// A loss of principal lent from `bucket`: each deposit loses its part (rule T4). No coin moves.
/// Returns what each holder lost.
pub fn lose(world: &mut WorldState, bucket: i32, amount: i64) -> Vec<(Account, i64)> {
    let b = bucket as usize;
    let rows = world.get::<TermDeposits>().rows(b);
    let deposits = world.get_mut::<TermDeposits>();
    let weights: Vec<i64> = rows.iter().map(|&r| deposits.principal[r]).collect();
    let parts = split(amount, &weights);
    let mut lost = Vec::with_capacity(rows.len());
    for (&r, part) in rows.iter().zip(parts) {
        deposits.principal[r] -= part;
        lost.push((deposits.holder[r], part));
    }
    let (bank, week) = (world.get::<TermBuckets>().bank[b], turn(world));
    world.get_mut::<TermBuckets>().lent[b] -= amount;
    let nation = world.get::<PrivateBanks>().nation_of(bank);
    if let Some(cred) = world.try_get_mut::<Credibility>() {
        // 5.1b E3: the year's write-offs at the nation's banks.
        if let Some(lost) = cred.term_written_off.get_mut(nation as usize) {
            *lost += amount;
        }
    }
    world.journal.accrue(Accrual {
        week,
        payer: Account::BankTerm(bank),
        payee: Account::Genesis,
        amount,
        kind: TransferKind::WriteOff,
    });
    lost
}

/// Pays out what has matured: the idle coins and the interest, by principal (rule T6); interest of
/// a bucket whose principal is all lost goes to its first deposit, or with none to the bank. A
/// bucket whose loans are not resolved stays for those claims and pays each recovery as it comes.
pub fn mature(world: &mut WorldState, turn: i32) {
    let mut b = 0;
    while b < world.get::<TermBuckets>().count() {
        let buckets = world.get::<TermBuckets>();
        if buckets.matures[b] > turn {
            b += 1;
            continue;
        }
        let (bank, idle, interest) = (buckets.bank[b], buckets.idle[b], buckets.interest[b]);
        let waits = buckets.lent[b] != 0 || buckets.open_claims[b] != 0;
        if waits && idle == 0 && interest == 0 {
            b += 1;
            continue;
        }
        let rows = world.get::<TermDeposits>().rows(b);
        let weights: Vec<i64> = rows
            .iter()
            .map(|&r| world.get::<TermDeposits>().principal[r])
            .collect();
        let idle_parts = split(idle, &weights);
        let mut interest_parts = split(interest, &weights);
        let unowned = interest - interest_parts.iter().sum::<i64>();
        match interest_parts.first_mut() {
            Some(first) => *first += unowned,
            None => {
                transfer(
                    world,
                    Account::BankTerm(bank),
                    Account::Group(bank),
                    unowned,
                    TransferKind::Fee,
                );
            }
        }
        for ((&r, back), gain) in rows.iter().zip(idle_parts).zip(interest_parts) {
            let holder = world.get::<TermDeposits>().holder[r];
            let paid = transfer(
                world,
                Account::BankTerm(bank),
                holder,
                back + gain,
                TransferKind::Withdraw,
            );
            debug_assert_eq!(paid, back + gain);
            if let Account::Households(node) = holder {
                world.get_mut::<HouseholdCash>().saved_year[node as usize] -= back;
            }
            world.get_mut::<TermDeposits>().principal[r] -= back;
        }
        let buckets = world.get_mut::<TermBuckets>();
        buckets.idle[b] = 0;
        buckets.interest[b] = 0;
        if waits {
            b += 1;
        } else {
            remove_bucket(world, b);
        }
    }
}

/// Drops bucket `b` and its deposits; the last bucket takes its number.
fn remove_bucket(world: &mut WorldState, b: usize) {
    let last = world.get::<TermBuckets>().count() - 1;
    world.get_mut::<TermBuckets>().remove(b);
    let deposits = world.get_mut::<TermDeposits>();
    let mut r = 0;
    while r < deposits.count() {
        if deposits.bucket[r] == b as i32 {
            deposits.bucket.swap_remove(r);
            deposits.holder.swap_remove(r);
            deposits.principal.swap_remove(r);
            continue;
        }
        if deposits.bucket[r] == last as i32 {
            deposits.bucket[r] = b as i32;
        }
        r += 1;
    }
    let funding = world.get_mut::<TermFunding>();
    for bucket in &mut funding.bucket {
        if *bucket == last as i32 {
            *bucket = b as i32;
        }
    }
}

/// The slot of a bank in `TermBuckets::history`.
fn slot(banks: &PrivateBanks, bank: i32) -> usize {
    let nation = banks.nation_of(bank);
    nation as usize * 2 + usize::from(banks.trade[nation as usize] == bank)
}

fn history_index(terms: usize, slot: usize, term: usize, week: usize) -> usize {
    (slot * terms + term) * HISTORY_WEEKS + week
}

/// The rate `bank` advertises for `term_weeks`: its loan rate less the margin, times the share of
/// that term's money it had out on loan over the last quarter (rule T8).
pub fn advertised_rate(
    world: &WorldState,
    config: &SimulationConfig,
    bank: i32,
    term_weeks: i32,
) -> Fx {
    let margin = i64::from(shares::policy(world, config, bank).term_margin_permille);
    let rate = loan_rate(world, LenderId::bank(bank));
    let terms = config.bank_term_weeks.len();
    let Some(term) = config.bank_term_weeks.iter().position(|&t| t == term_weeks) else {
        return Fx::ZERO;
    };
    let buckets = world.get::<TermBuckets>();
    let at = slot(world.get::<PrivateBanks>(), bank);
    let known: Vec<i64> = (0..HISTORY_WEEKS)
        .map(|w| buckets.history[history_index(terms, at, term, w)])
        .filter(|&share| share >= 0)
        .map(i64::from)
        .collect();
    let share = if known.is_empty() {
        1000
    } else {
        known.iter().sum::<i64>() / known.len() as i64
    };
    Fx::from_raw(rate.raw() * (1000 - margin) / 1000 * share / 1000)
}

/// Writes this week's lent share of every bank's terms: the permille of the open deposits of that
/// term out on loan, -1 with none.
fn record_history(world: &mut WorldState, config: &SimulationConfig) {
    let terms = &config.bank_term_weeks;
    let banks = world.get::<PrivateBanks>();
    let buckets = world.get::<TermBuckets>();
    let now = turn(world);
    let mut sums = vec![(0i64, 0i64); banks.postal.len() * 2 * terms.len()];
    for b in (0..buckets.count()).filter(|&b| buckets.matures[b] > now) {
        let of_term = terms.iter().enumerate();
        for (t, _) in of_term.filter(|&(_, &term)| term == buckets.term[b]) {
            let (lent, all) = &mut sums[slot(banks, buckets.bank[b]) * terms.len() + t];
            *lent += buckets.lent[b];
            *all += buckets.lent[b] + buckets.idle[b];
        }
    }
    let week = buckets.history_at as usize % HISTORY_WEEKS;
    let count = terms.len();
    let buckets = world.get_mut::<TermBuckets>();
    for (at, (lent, all)) in sums.into_iter().enumerate() {
        buckets.history[history_index(count, at / count, at % count, week)] = if all > 0 {
            (lent * 1000 / all) as i32
        } else {
            -1
        };
    }
    buckets.history_at = (buckets.history_at + 1) % HISTORY_WEEKS as i32;
}

/// The bank of `nation` with the higher advertised rate for `term_weeks`; the lower-numbered on a
/// tie.
pub fn best_bank(
    world: &WorldState,
    config: &SimulationConfig,
    nation: i32,
    term_weeks: i32,
) -> i32 {
    let [postal, trade] = world.get::<PrivateBanks>().of_nation(nation);
    let (first, second) = (postal.min(trade), postal.max(trade));
    let rate = |bank| advertised_rate(world, config, bank, term_weeks);
    if rate(second) > rate(first) {
        second
    } else {
        first
    }
}

/// Households and groups put their spare money into the better-paying bank's 52-week deposits
/// (rule T8).
/// Before that, groups move their national custody (Plan 4c, spec 5.1b E4) and the week's
/// entrusted share is counted (E5); a group's time deposit is its amount less what it paid in, and
/// under `LEAST_DEPOSIT` it opens none.
fn npc_deposits(world: &mut WorldState, config: &SimulationConfig) {
    let placing = depositors(world, config);
    let paid_in = if world.try_get::<Credibility>().is_some() {
        // Neither step opens or ends a deposit.
        let deposits = GroupDeposits::of(world);
        let paid = move_custody(world, config, &placing, &deposits);
        count_entrusted(world, config, &deposits);
        paid
    } else {
        Vec::new()
    };
    if !config.bank_term_weeks.contains(&NPC_TERM_WEEKS) {
        return;
    }
    // A new deposit moves no rate: those come from the lent shares of past weeks.
    let mut best = BTreeMap::new();
    for (holder, nation, amount) in placing {
        let custody = match holder {
            Account::Group(g) => paid_in.get(g as usize).copied().unwrap_or(0),
            _ => 0,
        };
        let rest = amount - custody;
        if rest < LEAST_DEPOSIT {
            continue;
        }
        let chosen = best.entry(nation);
        let bank = *chosen.or_insert_with(|| best_bank(world, config, nation, NPC_TERM_WEEKS));
        #[cfg(feature = "testing")]
        assert_eq!(bank, best_bank(world, config, nation, NPC_TERM_WEEKS));
        open_deposit(world, config, holder, bank, NPC_TERM_WEEKS, rest);
    }
}

/// The borrower id of a loan to `account`.
pub fn borrower_id(account: Account) -> i32 {
    match account {
        Account::Facility(f) => f,
        Account::Merchant(a) => crate::agents::bank_npc::merchant_borrower(a),
        _ => PLAYER_BORROWER,
    }
}

/// Each of `rows`' part of `paid` toward a loan's time deposits: the row, its principal and its
/// part. The interest in a part is its share by `lender::share_in`; the rest is principal.
fn payment_rows(funding: &TermFunding, rows: &[usize], paid: i64) -> Vec<(usize, i64, i64)> {
    let weights: Vec<i64> = rows.iter().map(|&r| funding.due[r]).collect();
    let parts = rows.iter().zip(split(paid, &weights));
    parts
        .map(|(&r, part)| {
            let (amount, due) = (funding.amount[r], funding.due[r]);
            (
                r,
                part - super::lender::share_in(part, due, due - amount),
                part,
            )
        })
        .collect()
}

/// The interest a loan owes its time deposits, and the interest in `paid` of it.
pub(super) fn interest_paid(
    world: &WorldState,
    (bank, borrower): (i32, i32),
    paid: i64,
) -> (i64, i64) {
    let Some(funding) = world.try_get::<TermFunding>() else {
        return (0, 0);
    };
    let rows = funding.rows_of(bank, borrower);
    let owed = rows
        .iter()
        .map(|&r| funding.due[r] - funding.amount[r])
        .sum();
    let parts = payment_rows(funding, &rows, paid);
    (
        owed,
        parts
            .iter()
            .map(|&(_, principal, part)| part - principal)
            .sum(),
    )
}

/// Takes `paid` of what a loan owes its buckets off its funding rows, by what each is owed;
/// returns each row's principal and interest. Rows paid in full are dropped.
fn take_off(world: &mut WorldState, rows: &[usize], paid: i64) -> Vec<(i32, i64, i64)> {
    let funding = world.get_mut::<TermFunding>();
    let mut out = Vec::new();
    for (r, principal, part) in payment_rows(funding, rows, paid) {
        funding.amount[r] -= principal;
        funding.due[r] -= part;
        out.push((funding.bucket[r], principal, part - principal));
    }
    let mut gone: Vec<usize> = rows
        .iter()
        .copied()
        .filter(|&r| funding.due[r] == 0)
        .collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    let mut closed = Vec::new();
    for r in gone {
        closed.push(funding.bucket[r] as usize);
        funding.remove(r);
    }
    let buckets = world.get_mut::<TermBuckets>();
    for bucket in closed {
        buckets.open_claims[bucket] -= 1;
    }
    out
}

/// Moves `paid`, what a borrower just paid toward the time-deposit part of a loan, out of the
/// bank's capital, where every repayment and recovery lands, into the loan's buckets.
pub(super) fn settle_loan(
    world: &mut WorldState,
    config: &SimulationConfig,
    (bank, borrower): (i32, i32),
    paid: i64,
) {
    if paid <= 0 {
        return;
    }
    let rows = world.get::<TermFunding>().rows_of(bank, borrower);
    let moved = transfer(
        world,
        Account::Group(bank),
        Account::BankTerm(bank),
        paid,
        TransferKind::Repay,
    );
    for (bucket, principal, interest) in take_off(world, &rows, moved) {
        repay(world, config, bucket, (principal, interest));
    }
}

/// Lends `amount` of `bank`'s eligible time deposits to `borrower`, the coins leaving `BankTerm`;
/// `due` (the amount and its interest) is owed back to the buckets. Returns what was lent.
pub(super) fn lend(
    world: &mut WorldState,
    config: &SimulationConfig,
    bank: i32,
    borrower: Account,
    last_instalment_week: Option<i32>,
    (amount, due): (i64, i64),
) -> i64 {
    if amount <= 0 {
        return 0;
    }
    let drawn = draw(world, config, bank, last_instalment_week, amount);
    let lent: i64 = drawn.iter().map(|&(_, x)| x).sum();
    let paid = transfer(
        world,
        Account::BankTerm(bank),
        borrower,
        lent,
        TransferKind::Loan,
    );
    assert_eq!(paid, lent, "time deposits hold their idle coins");
    let weights: Vec<i64> = drawn.iter().map(|&(_, x)| x).collect();
    let id = borrower_id(borrower);
    for (&(bucket, part), owed) in drawn.iter().zip(split(due, &weights)) {
        world
            .get_mut::<TermFunding>()
            .push(bank, id, bucket, part, owed);
        world.get_mut::<TermBuckets>().open_claims[bucket as usize] += 1;
    }
    lent
}

/// The time deposits' part of a loss: each bucket loses its principal in it. Returns the principal
/// lost, and by whom.
pub(super) fn book_term_loss(
    world: &mut WorldState,
    owed: Owed,
    borrower: Account,
) -> (i64, BTreeMap<Account, i64>) {
    let mut holders = BTreeMap::new();
    let Some(bank) = owed.lender.group() else {
        return (0, holders);
    };
    let lost = owed.balance - owed.capital_part;
    if lost <= 0 {
        return (0, holders);
    }
    let rows = world
        .get::<TermFunding>()
        .rows_of(bank, borrower_id(borrower));
    let mut principal = 0;
    for (bucket, part, _) in take_off(world, &rows, lost) {
        for (holder, share) in lose(world, bucket, part) {
            *holders.entry(holder).or_default() += share;
        }
        principal += part;
    }
    holders.retain(|_, share| *share > 0);
    (principal, holders)
}

/// The week of the time deposits: what matures, then new deposits.
pub(super) fn step(ctx: &mut SimContext) {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let turn = ctx.turn();
    let world = &mut ctx.world;
    if world.try_get::<TermBuckets>().is_none() {
        return;
    }
    mature(world, turn);
    record_history(world, &db.config);
    npc_deposits(world, &db.config);
}

/// Whether the loaded time deposits are whole: every index names a bank, a bucket or a term there
/// is, no amount is negative, and the coins, deposits and loans add up per bank and per bucket.
pub(super) fn terms_are_sound(
    world: &WorldState,
    config: &SimulationConfig,
    banks: &PrivateBanks,
) -> bool {
    let (Some(buckets), Some(deposits), Some(funding)) = (
        world.try_get::<TermBuckets>(),
        world.try_get::<TermDeposits>(),
        world.try_get::<TermFunding>(),
    ) else {
        return false;
    };
    let is_bank = |b: i32| banks.postal.contains(&b) || banks.trade.contains(&b);
    let count = buckets.count();
    let bucket_of = |b: i32| (0..count as i32).contains(&b).then_some(b as usize);
    let terms = config.bank_term_weeks.len();
    let buckets_hold = (0..count).all(|b| {
        is_bank(buckets.bank[b])
            && config.bank_term_weeks.contains(&buckets.term[b])
            && buckets.idle[b] >= 0
            && buckets.lent[b] >= 0
            && buckets.interest[b] >= 0
            && buckets.open_claims[b] >= 0
    }) && buckets.coins.len() == banks.start_capital.len()
        && buckets.history.len() == banks.postal.len() * 2 * terms * HISTORY_WEEKS
        && (0..HISTORY_WEEKS as i32).contains(&buckets.history_at)
        && buckets.history.iter().all(|&s| (-1..=1000).contains(&s));
    if !buckets_hold
        || deposits.bucket.iter().any(|&b| bucket_of(b).is_none())
        || deposits.principal.iter().any(|&p| p < 0)
        || (0..funding.count()).any(|r| {
            !is_bank(funding.bank[r])
                || bucket_of(funding.bucket[r]).is_none_or(|b| buckets.bank[b] != funding.bank[r])
                || funding.amount[r] < 0
                || funding.due[r] < 0
        })
    {
        return false;
    }
    let mut per_bank = vec![0i64; buckets.coins.len()];
    let (mut principal, mut lent, mut claims) =
        (vec![0i64; count], vec![0i64; count], vec![0i32; count]);
    for b in 0..count {
        per_bank[buckets.bank[b] as usize] += buckets.idle[b] + buckets.interest[b];
    }
    for r in 0..deposits.count() {
        principal[deposits.bucket[r] as usize] += deposits.principal[r];
    }
    for r in 0..funding.count() {
        lent[funding.bucket[r] as usize] += funding.amount[r];
        claims[funding.bucket[r] as usize] += 1;
    }
    per_bank == buckets.coins
        && (0..count).all(|b| {
            principal[b] == buckets.idle[b] + buckets.lent[b]
                && lent[b] == buckets.lent[b]
                && claims[b] == buckets.open_claims[b]
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::groups::{group_start_cash, KIND_COMPANY};
    use crate::agents::GroupTable;

    #[test]
    fn a_rest_that_custody_leaves_under_the_least_deposit_stays_in_the_purse() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let (world, config) = (&mut ctx.world, &ctx.services.database.config);
        let kept = i64::from(config.bond_group_keep_times) * group_start_cash(config, KIND_COMPANY);
        let groups = world.get_mut::<GroupTable>();
        let seat = groups.node[0];
        // Of 5 per mille of the spare coins, custody takes 4: 81 of 102, and 400 of 500.
        let savers =
            [20_400, 100_000].map(|spare| groups.add(KIND_COMPANY, seat, -1, kept + spare, false));
        let cred = world.get_mut::<Credibility>();
        cred.custody_share.fill(4);
        cred.behind_now.fill(0);
        npc_deposits(world, config);
        let groups = world.get::<GroupTable>();
        let left = savers.map(|group| groups.cash[group as usize] - kept);
        assert_eq!(left, [20_400 - 81, 100_000 - 500]);
        let deposits = world.get::<TermDeposits>();
        let rows = deposits.holder.iter().zip(&deposits.principal);
        let opened: Vec<_> = rows
            .filter(|(&holder, _)| savers.map(Account::Group).contains(&holder))
            .collect();
        assert_eq!(opened, [(&Account::Group(savers[1]), &LEAST_DEPOSIT)]);
    }
}
