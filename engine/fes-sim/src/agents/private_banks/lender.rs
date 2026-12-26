//! Who lends (Plan 4a, rules L1 to L7): every nation has three lenders, its two private banks and
//! its national bank, each with money and a loan rate of its own.
use super::{invest, resolution, shares, term, PrivateBanks};
use crate::agents::asset_prices::Refs;
use crate::agents::banks::{AuctionTable, BankState, LoanTable};
use crate::agents::credit_system::BondRate;
use crate::agents::finance::{event_kind::CREDIT_CRUNCH, FinanceState};
use crate::agents::loans::{NpcLoanTable, UNKNOWN_RATE};
use crate::agents::money_ledger::state_excess;
use crate::agents::{BillRoom, GroupTable};
use crate::clock::SimClock;
use crate::context::SimContext;
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// Lenders of one nation, in the order ties go: postal bank, trade bank, national bank.
pub const PER_NATION: usize = 3;

/// A bank as a lender: the national bank of nation `id`, or the private bank of group `!id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LenderId(pub i32);

impl LenderId {
    pub fn national(nation: i32) -> Self {
        Self(nation)
    }

    pub fn bank(group: i32) -> Self {
        Self(!group)
    }

    /// The private bank's group; none for a national bank.
    pub fn group(self) -> Option<i32> {
        (self.0 < 0).then_some(!self.0)
    }

    pub fn nation(self, world: &WorldState) -> i32 {
        match self.group() {
            Some(group) => world.get::<PrivateBanks>().nation_of(group),
            None => self.0,
        }
    }

    /// Where the lender's own money is: what it lends comes out of it and goes back into it.
    pub fn capital_account(self) -> Account {
        match self.group() {
            Some(group) => Account::Group(group),
            None => Account::BankReserve(self.0),
        }
    }

    /// Where the interest on its loans goes: a private bank's own money, or the crown's purse.
    pub fn interest_account(self) -> Account {
        match self.group() {
            Some(group) => Account::Group(group),
            None => Account::CrownPurse(self.0),
        }
    }

    /// Where the lender keeps its customers' coins.
    pub fn custody_account(self) -> Account {
        match self.group() {
            Some(group) => Account::BankVault(group),
            None => Account::NationalCustody(self.0),
        }
    }
}

/// The three lenders of a nation, in the order ties go.
pub fn lenders_of(banks: &PrivateBanks, nation: i32) -> [LenderId; PER_NATION] {
    let [postal, trade] = banks.of_nation(nation);
    [
        LenderId::bank(postal),
        LenderId::bank(trade),
        LenderId::national(nation),
    ]
}

/// The lender's place in the per-lender columns of `FinanceState` and its records.
pub fn column(world: &WorldState, lender: LenderId) -> usize {
    let banks = world.get::<PrivateBanks>();
    let nation = lender.nation(world);
    let place = lenders_of(banks, nation).iter().position(|&l| l == lender);
    nation as usize * PER_NATION + place.expect("a lender of the nation")
}

/// What a borrower owes, or one payment on it, by who bears it and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owed {
    pub lender: LenderId,
    /// The borrower, as the time deposits' funding rows name it (`term::borrower_id`).
    pub borrower: i32,
    /// All of it, interest included.
    pub balance: i64,
    /// Lent from the lender's own money. The rest came from its time deposits.
    pub capital_part: i64,
    /// The interest in `balance`.
    pub interest: i64,
}

/// `of`'s share of `paid` in a debt of `due`, rounded down. Every payment is split by this one rule:
/// between the capital and the time deposits, and within each between interest and principal, so
/// that what does not divide evenly is principal.
pub fn share_in(paid: i64, due: i64, of: i64) -> i64 {
    (i128::from(paid) * i128::from(of) / i128::from(due.max(1))) as i64
}

impl Owed {
    /// `amount` of this debt. The time deposits' part is split as their funding rows split it, the
    /// capital's part by the same rule on what the capital is owed, and the interest is the sum.
    pub fn part(self, world: &WorldState, amount: i64) -> Self {
        let term = share_in(amount, self.balance, self.balance - self.capital_part);
        let capital = amount - term;
        let (term_interest, term_interest_paid) = self.lender.group().map_or((0, 0), |bank| {
            term::interest_paid(world, (bank, self.borrower), term)
        });
        let capital_interest = (self.interest - term_interest).clamp(0, self.capital_part);
        Self {
            balance: amount,
            capital_part: capital,
            interest: term_interest_paid + share_in(capital, self.capital_part, capital_interest),
            ..self
        }
    }
}

macro_rules! loan_rows {
    ($table:ty) => {
        impl $table {
            pub fn owed(&self, row: usize) -> Owed {
                Owed {
                    lender: LenderId(self.lender[row]),
                    borrower: LoanRows::borrower_id(self, row),
                    balance: self.balance[row],
                    capital_part: self.capital_part[row],
                    interest: self.interest[row],
                }
            }

            /// What is due and not paid bears the loan's rate for one more week, as a claim of the
            /// lender's own; no coin moves. Returns the interest added.
            pub(crate) fn grow_overdue(&mut self, row: usize) -> i64 {
                let late = BondRate::agreed(self.rate[row]).weekly(self.due[row]);
                self.balance[row] += late;
                self.capital_part[row] += late;
                self.interest[row] += late;
                self.due[row] += late;
                late
            }

            /// Takes a payment off the row, off what is due now as far as that goes.
            fn reduce(&mut self, row: usize, paid: Owed) {
                self.balance[row] -= paid.balance;
                self.capital_part[row] -= paid.capital_part;
                self.interest[row] -= paid.interest;
                self.due[row] = (self.due[row] - paid.balance).max(0);
            }
        }
    };
}
loan_rows!(LoanTable);
loan_rows!(NpcLoanTable);

/// A loan table whose rows `reduce_loan` pays down.
pub trait LoanRows: crate::world::Component + 'static {
    fn borrower_id(&self, row: usize) -> i32;
    fn pay_down(&mut self, row: usize, paid: Owed);
}

impl LoanRows for LoanTable {
    fn borrower_id(&self, _row: usize) -> i32 {
        term::PLAYER_BORROWER
    }

    fn pay_down(&mut self, row: usize, paid: Owed) {
        self.reduce(row, paid);
    }
}

impl LoanRows for NpcLoanTable {
    fn borrower_id(&self, row: usize) -> i32 {
        self.borrower[row]
    }

    fn pay_down(&mut self, row: usize, paid: Owed) {
        self.reduce(row, paid);
    }
}

/// Takes `paid` off loan `row`; the part that was lent from time deposits leaves the bank's capital,
/// where every payment lands, for its buckets at once (rule F3).
pub fn reduce_loan<T: LoanRows>(
    world: &mut WorldState,
    config: &SimulationConfig,
    row: usize,
    paid: Owed,
) {
    let borrower = world.get::<T>().borrower_id(row);
    world.get_mut::<T>().pay_down(row, paid);
    if let Some(bank) = paid.lender.group() {
        term::settle_loan(
            world,
            config,
            (bank, borrower),
            paid.balance - paid.capital_part,
        );
    }
}

/// What every loan table row still owes.
fn all_owed(world: &WorldState) -> impl Iterator<Item = Owed> + '_ {
    let (player, npc) = (world.get::<LoanTable>(), world.get::<NpcLoanTable>());
    let player = (0..player.count()).map(|row| player.owed(row));
    player.chain((0..npc.count()).map(|row| npc.owed(row)))
}

/// A loan of a save older than the rates takes its lender's rate of today.
pub(crate) fn rate_older_loans(world: &mut WorldState) {
    let rates = |world: &WorldState, rates: &[Fx], lenders: &[i32]| -> Vec<Fx> {
        let rows = rates.iter().zip(lenders);
        let rate = |(&rate, &lender): (&Fx, &i32)| match rate {
            UNKNOWN_RATE => loan_rate(world, LenderId(lender)),
            known => known,
        };
        rows.map(rate).collect()
    };
    let (player, npc) = (world.get::<LoanTable>(), world.get::<NpcLoanTable>());
    let player = rates(world, &player.rate, &player.lender);
    let npc = rates(world, &npc.rate, &npc.lender);
    world.get_mut::<LoanTable>().rate = player;
    world.get_mut::<NpcLoanTable>().rate = npc;
}

/// Policy loans may use the config share of what the state holds over its target. What is already
/// out counts against it, so a loan does not free room for the next.
fn policy_room(world: &WorldState, r: Refs, nation: i32) -> i64 {
    let excess = state_excess(world, r.nodes, r.banks, &r.db.config, nation).max(0);
    let national = all_owed(world).filter(|owed| owed.lender.0 == nation);
    let out: i64 = national.map(|owed| owed.balance).sum();
    let share = i64::from(r.db.config.bank_policy_loan_share_permille);
    ((excess + out) * share / 1000 - out).clamp(0, excess)
}

/// What `lender` can lend now to a loan whose last instalment is due in `last_instalment_week`:
/// a private bank its own capital, less what it holds for its time deposits, and the time deposits
/// that mature late enough (none for `None`).
pub fn lendable(
    world: &WorldState,
    r: Refs,
    lender: LenderId,
    last_instalment_week: Option<i32>,
) -> i64 {
    match lender.group() {
        Some(group) => {
            if resolution::resting(world, group) {
                return 0;
            }
            lendable_bill_coins(world, &r.db.config, lender)
                + term::eligible(world, &r.db.config, group, last_instalment_week, i64::MAX)
        }
        None => policy_room(world, r, lender.0),
    }
}

/// What `lender` can pay for bills now: a private bank's own free coins. The national bank
/// discounts none (rule L4).
pub fn lendable_bill_coins(world: &WorldState, config: &SimulationConfig, lender: LenderId) -> i64 {
    let cash = &world.get::<GroupTable>().cash;
    lender.group().map_or(0, |group| {
        if resolution::resting(world, group) {
            return 0;
        }
        (cash[group as usize] - invest::liquidity_floor(world, config, group)).max(0)
    })
}

/// The private bank that sells a merchant of its nation price cover: the lower-numbered one with
/// room this week (rule C1).
pub fn cover_seller(banks: [i32; 2], room: [i64; 2]) -> Option<i32> {
    let with_room = banks.into_iter().zip(room).filter(|&(_, room)| room > 0);
    with_room.map(|(bank, _)| bank).min()
}

/// Everything owed to each lender, by `column`: loans, bills it bought and margin debt.
pub(crate) fn lent_by_lender(world: &WorldState, nodes: &NodeTable, seats: &NodeBanks) -> Vec<i64> {
    let nations = seats.nation_count(nodes);
    let mut lent = vec![0; nations as usize * PER_NATION];
    for owed in all_owed(world) {
        lent[column(world, owed.lender)] += owed.balance;
    }
    for bill in &world.get::<BillRoom>().secured {
        if let Account::Group(group) = bill.lender {
            if world.get::<PrivateBanks>().nation_of(group) >= 0 {
                lent[column(world, LenderId::bank(group))] += bill.balance;
            }
        }
    }
    let markets = world.get::<crate::agents::AssetMarkets>();
    let banks = world.get::<PrivateBanks>();
    for nation in 0..nations {
        let debt = markets.nation_debt_by_bank(nation, nodes, seats);
        for (bank, debt) in banks.of_nation(nation).into_iter().zip(debt) {
            lent[column(world, LenderId::bank(bank))] += debt;
        }
    }
    lent
}

/// The lender's yearly loan rate, set every quarter.
/// The lender's rate this quarter; a controlling player's offset moves a trade bank's (rule O4).
pub fn loan_rate(world: &WorldState, lender: LenderId) -> Fx {
    let rate = world.get::<FinanceState>().lender_rate[column(world, lender)];
    let offset = lender
        .group()
        .map_or(0, |bank| shares::rate_offset(world, bank));
    Fx::from_raw((rate * i64::from(1000 + offset) / 1000).max(0))
}

/// The nation's lenders that make loans now, with what each can lend. A credit crunch stops all.
pub(crate) fn open_lenders(
    world: &WorldState,
    r: Refs,
    nation: i32,
    allow_national: bool,
    last_instalment_week: Option<i32>,
) -> Vec<(LenderId, i64)> {
    if nation < 0 || world.get::<FinanceState>().event_of(nation as usize) == CREDIT_CRUNCH {
        return Vec::new();
    }
    lenders_of(world.get::<PrivateBanks>(), nation)
        .into_iter()
        .filter(|lender| allow_national || lender.group().is_some())
        .map(|lender| (lender, lendable(world, r, lender, last_instalment_week)))
        .collect()
}

/// Whether `lender` holds the coins that a loan of `amount` leaves it to pay after the time
/// deposits: a bank without a gold of its own can lack the last of them.
pub(crate) fn has_the_rest(
    world: &WorldState,
    config: &SimulationConfig,
    lender: LenderId,
    last_instalment_week: Option<i32>,
    amount: i64,
) -> bool {
    lender.group().is_none_or(|bank| {
        let from_term = term::eligible(world, config, bank, last_instalment_week, amount);
        amount - from_term <= world.get::<GroupTable>().cash[bank as usize].max(0)
    })
}

/// The cheapest of `lenders` with room for `amount`; a tie goes to the one named first.
pub(crate) fn cheapest(
    world: &WorldState,
    config: &SimulationConfig,
    lenders: &[(LenderId, i64)],
    last_instalment_week: Option<i32>,
    amount: i64,
) -> Option<LenderId> {
    let able = lenders.iter().filter(|&&(lender, room)| {
        room >= amount && has_the_rest(world, config, lender, last_instalment_week, amount)
    });
    able.map(|&(lender, _)| lender)
        .min_by_key(|&lender| loan_rate(world, lender))
}

/// The cheapest lender with `amount` to lend and a branch in the nation of `node` (rule L5).
pub fn choose_lender(
    world: &WorldState,
    r: Refs,
    node: i32,
    amount: i64,
    allow_national: bool,
    last_instalment_week: Option<i32>,
) -> Option<LenderId> {
    let nation = r.banks.nation_of(r.nodes, node);
    let lenders = open_lenders(world, r, nation, allow_national, last_instalment_week);
    cheapest(world, &r.db.config, &lenders, last_instalment_week, amount)
}

/// Lends `amount`, which the lender must have, from eligible time deposits first and then from
/// its capital (rule L2); returns the debt, with `interest` added and split as the money was.
pub fn pay_out_loan(
    world: &mut WorldState,
    config: &SimulationConfig,
    lender: LenderId,
    borrower: Account,
    (amount, interest): (i64, i64),
    last_instalment_week: Option<i32>,
) -> Owed {
    let from_term = lender.group().map_or(0, |bank| {
        term::eligible(world, config, bank, last_instalment_week, amount)
    });
    let term_due = from_term
        + (i128::from(interest) * i128::from(from_term) / i128::from(amount.max(1))) as i64;
    if let Some(bank) = lender.group() {
        let lent = term::lend(
            world,
            config,
            bank,
            borrower,
            last_instalment_week,
            (from_term, term_due),
        );
        assert_eq!(lent, from_term, "eligible time deposits are idle");
    }
    let capital = lender.capital_account();
    let rest = amount - from_term;
    let paid = transfer(world, capital, borrower, rest, TransferKind::Loan);
    assert_eq!(paid, rest, "the lender has the coins");
    Owed {
        lender,
        borrower: term::borrower_id(borrower),
        balance: amount + interest,
        capital_part: amount + interest - term_due,
        interest,
    }
}

/// Pays up to `amount` of a debt, its interest apart from its principal, as far as the payer's
/// coins go; returns what was paid.
pub fn take_repayment(world: &mut WorldState, owed: Owed, payer: Account, amount: i64) -> Owed {
    let can = payer.spendable(world).unwrap_or(0).max(0);
    let due = owed.part(world, amount.clamp(0, owed.balance).min(can));
    let lender = owed.lender.capital_account();
    let income = owed.lender.interest_account();
    let interest = transfer(world, payer, income, due.interest, TransferKind::Interest);
    let principal = transfer(
        world,
        payer,
        lender,
        due.balance - due.interest,
        TransferKind::Repay,
    );
    assert_eq!(interest + principal, due.balance, "the payer has the coins");
    due
}

/// The lender gives up what is still `owed`. Its capital shrinks by the principal; interest that
/// never came was never its money. No coin moves. Returns what each bearer is owed of a later
/// recovery: together the whole claim.
pub fn book_loss(world: &mut WorldState, owed: Owed, borrower: Account) -> Vec<(Account, i64)> {
    let week = world.get::<SimClock>().turn;
    let (term_principal, holders) = term::book_term_loss(world, owed, borrower);
    world.journal.accrue(Accrual {
        week,
        payer: owed.lender.capital_account(),
        payee: borrower,
        amount: owed.balance - owed.interest - term_principal,
        kind: TransferKind::WriteOff,
    });
    let weights: Vec<i64> = holders.values().copied().collect();
    let deposits = term::split(owed.balance - owed.capital_part, &weights);
    let capital = owed.balance - deposits.iter().sum::<i64>();
    std::iter::once((owed.lender.capital_account(), capital))
        .chain(holders.into_keys().zip(deposits))
        .filter(|&(_, share)| share > 0)
        .collect()
}

/// A national bank bore the loss.
pub const BEARER_NATIONAL: u8 = 0;
/// A private bank's capital bore it, and so its shareholders.
pub const BEARER_BANK: u8 = 1;
/// The time depositors of a private bank bore it (rule T4).
pub const BEARER_DEPOSITORS: u8 = 2;

/// Principal given up in one week, by who bears it: one event a bearer and bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoanWrittenOff {
    /// `BEARER_NATIONAL`, `BEARER_BANK` or `BEARER_DEPOSITORS`.
    pub bearer: u8,
    pub nation: i32,
    /// The private bank, -1 for the national bank.
    pub bank: i32,
    pub amount: i64,
    pub turn: i32,
}

/// Who bears a write-off booked against `payer`, with its nation and bank; none for an account
/// that is no lender.
fn bearer_of(banks: &PrivateBanks, payer: Account) -> Option<(u8, i32, i32)> {
    let private = |bearer, bank| {
        Some(banks.nation_of(bank))
            .filter(|&n| n >= 0)
            .map(|n| (bearer, n, bank))
    };
    match payer {
        Account::BankReserve(nation) => Some((BEARER_NATIONAL, nation, -1)),
        Account::Group(bank) => private(BEARER_BANK, bank),
        Account::BankTerm(bank) => private(BEARER_DEPOSITORS, bank),
        _ => None,
    }
}

/// Tells the losses the lenders booked this week. Read from the week's journal when the turn ends,
/// so that no place that books a loss needs the event bus.
pub fn publish_write_offs(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let Some(banks) = ctx.world.try_get::<PrivateBanks>() else {
        return;
    };
    let mut lost: BTreeMap<(u8, i32, i32), i64> = BTreeMap::new();
    let booked = ctx.world.journal.accruals().iter();
    for a in booked.filter(|a| a.week == turn && a.kind == TransferKind::WriteOff && a.amount > 0) {
        if let Some(key) = bearer_of(banks, a.payer) {
            *lost.entry(key).or_default() += a.amount;
        }
    }
    for ((bearer, nation, bank), amount) in lost {
        ctx.events.publish(LoanWrittenOff {
            bearer,
            nation,
            bank,
            amount,
            turn,
        });
    }
}

/// Whether every loan, auction and repossessed ship names a lender there is, and the loans add up.
pub(super) fn lenders_are_sound(world: &WorldState, nations: i32) -> bool {
    let auctions = world.get::<AuctionTable>().lender.iter().copied();
    let ships = world.get::<BankState>().seized_ships.iter();
    let (player, npc) = (world.get::<LoanTable>(), world.get::<NpcLoanTable>());
    let mut rates = player.rate.iter().chain(&npc.rate);
    let known = |lender: LenderId| (0..nations).contains(&lender.nation(world));
    auctions
        .chain(ships.map(|ship| ship.lender))
        .all(|id| known(LenderId(id)))
        && rates.all(|&rate| rate >= UNKNOWN_RATE)
        && all_owed(world).all(|owed| {
            known(owed.lender)
                && (0..=owed.balance).contains(&owed.capital_part)
                && (0..=owed.balance).contains(&owed.interest)
        })
}
