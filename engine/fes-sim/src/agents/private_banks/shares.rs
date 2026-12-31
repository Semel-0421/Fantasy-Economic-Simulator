//! The shares of a private bank, its dividends, and the policy its controlling owner sets (Plan 4a
//! Task 10, rules O1–O9, N7, N8, 5.2).
use super::fund::{fund_bank, fund_holder, FundTable};
use super::invest::liquidity_floor;
use super::lender::LenderId;
use super::types::fund_waits;
use super::PrivateBanks;
use crate::agents::asset_prices::{households_holder, share_fundamental, Refs, PLAYER_HOLDER};
use crate::agents::banks::LoanTable;
use crate::agents::bond_desk::{group_holder, offers_of, take_from_households};
use crate::agents::credit::BondOffers;
use crate::agents::credit::BondTable;
use crate::agents::loans::NpcLoanTable;
use crate::agents::money_ledger::{state_excess, transfer_to_nation_households};
use crate::agents::private_banks::deposits::pay_player;
use crate::agents::purses::PurseState;
use crate::agents::share_capital::{Desk, ShareCapital, ShareChange, ShareIssuer};
use crate::agents::share_income::{close, Holding};
use crate::agents::{AssetMarkets, BillRoom, GroupTable, ShareTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::SimContext;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::config::{INVEST_SHARE_BOUNDS, LOAN_OFFSET_BOUNDS, TERM_MARGIN_BOUNDS};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// Funds willing to subscribe now, largest purse first and lower bank id on ties.
pub(crate) fn subscribing_funds(
    world: &WorldState,
    config: &SimulationConfig,
    nation: i32,
) -> Vec<(i32, i64)> {
    let Some(funds) = world.try_get::<FundTable>() else {
        return Vec::new();
    };
    let banks = world.get::<PrivateBanks>();
    let mut rows: Vec<_> = funds
        .bank
        .iter()
        .copied()
        .filter(|&b| banks.nation_of(b) == nation && !fund_waits(world, config, b))
        .map(|b| (b, funds.coins[b as usize].max(0)))
        .collect();
    rows.sort_by_key(|&(bank, coins)| (std::cmp::Reverse(coins), bank));
    rows
}

/// The treasury as a holder of its postal bank's shares (rule 5.2).
pub const HOLDER_TREASURY: i32 = i32::MIN + 1;

crate::agents::columns::native_table! {
    /// Who holds each bank's shares (`agents.bank_shares`, version 1).
    BankShareTable, "agents.bank_shares", 1,
    {
        bank: i32,
        holder: i32,
        count: i64,
    }
}

impl BankShareTable {
    fn row(&self, bank: i32, holder: i32) -> Option<usize> {
        (0..self.count()).find(|&r| self.bank[r] == bank && self.holder[r] == holder)
    }

    pub fn held(&self, bank: i32, holder: i32) -> i64 {
        self.row(bank, holder).map_or(0, |r| self.count[r])
    }

    /// A row reaching zero is removed.
    pub fn add(&mut self, bank: i32, holder: i32, count: i64) {
        match self.row(bank, holder) {
            Some(r) => {
                self.count[r] += count;
                if self.count[r] == 0 {
                    self.remove_row_swap_back(r);
                }
            }
            None if count != 0 => {
                self.bank.push(bank);
                self.holder.push(holder);
                self.count.push(count);
            }
            None => {}
        }
    }

    /// Every holder of `bank`, in row order.
    pub fn holders(&self, bank: i32) -> Vec<(i32, i64)> {
        (0..self.count())
            .filter(|&r| self.bank[r] == bank)
            .map(|r| (self.holder[r], self.count[r]))
            .collect()
    }

    pub fn total(&self, bank: i32) -> i64 {
        self.holders(bank).iter().map(|h| h.1).sum()
    }
}

/// What the holder of more than half of a bank's shares decides, in permille.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankPolicy {
    pub term_margin_permille: i32,
    pub loan_rate_offset_permille: i32,
    pub dividend_permille: i32,
    pub invest_share_permille: i32,
}

/// The lowest and highest policy a controlling player may set.
pub const POLICY_MIN: BankPolicy = BankPolicy {
    term_margin_permille: TERM_MARGIN_BOUNDS.0,
    loan_rate_offset_permille: LOAN_OFFSET_BOUNDS.0,
    dividend_permille: 0,
    invest_share_permille: INVEST_SHARE_BOUNDS.0,
};
pub const POLICY_MAX: BankPolicy = BankPolicy {
    term_margin_permille: TERM_MARGIN_BOUNDS.1,
    loan_rate_offset_permille: LOAN_OFFSET_BOUNDS.1,
    dividend_permille: 1000,
    invest_share_permille: INVEST_SHARE_BOUNDS.1,
};

impl BankPolicy {
    pub fn defaults(config: &SimulationConfig) -> Self {
        Self {
            term_margin_permille: config.bank_term_margin_permille,
            loan_rate_offset_permille: 0,
            dividend_permille: config.bank_dividend_permille,
            invest_share_permille: config.bank_invest_share_permille,
        }
    }

    fn fields(self) -> [i32; 4] {
        [
            self.term_margin_permille,
            self.loan_rate_offset_permille,
            self.dividend_permille,
            self.invest_share_permille,
        ]
    }

    pub fn in_bounds(self) -> bool {
        let (low, high) = (POLICY_MIN.fields(), POLICY_MAX.fields());
        self.fields()
            .iter()
            .zip(low.iter().zip(high))
            .all(|(v, (lo, hi))| (*lo..=hi).contains(v))
    }
}

pub(super) fn policy_columns(rows: &[BankPolicy]) -> [Vec<i32>; 4] {
    let mut columns: [Vec<i32>; 4] = Default::default();
    for row in rows {
        for (column, v) in columns.iter_mut().zip(row.fields()) {
            column.push(v);
        }
    }
    columns
}

pub(super) fn policy_rows(columns: [Vec<i32>; 4]) -> Option<Vec<BankPolicy>> {
    let n = columns[0].len();
    columns.iter().all(|c| c.len() == n).then(|| {
        (0..n)
            .map(|i| BankPolicy {
                term_margin_permille: columns[0][i],
                loan_rate_offset_permille: columns[1][i],
                dividend_permille: columns[2][i],
                invest_share_permille: columns[3][i],
            })
            .collect()
    })
}

/// A trade bank's offset on its loan rate, in permille of it; 0 at the postal bank.
pub fn rate_offset(world: &WorldState, bank: i32) -> i32 {
    let banks = world.get::<PrivateBanks>();
    if banks.trade.contains(&bank) {
        banks.policy[bank as usize].loan_rate_offset_permille
    } else {
        0
    }
}

/// Coins for `count` shares at `price`, rounded down: what a seller is paid.
pub fn proceeds_of(price: Fx, count: i64) -> i64 {
    ((i128::from(count) * i128::from(price.raw())) >> Fx::FRACTION_BITS) as i64
}

/// Coins for `count` shares at `price`, rounded up: what the player pays.
pub fn cost_of(price: Fx, count: i64) -> i64 {
    let raw = i128::from(count) * i128::from(price.raw());
    ((raw + i128::from(Fx::ONE_RAW) - 1) >> Fx::FRACTION_BITS) as i64
}

/// The most shares a right of `bank` lets the player take up: at a postal bank no one may hold
/// more than half of the shares outstanding after the take-up (N7).
pub fn take_up_room(world: &WorldState, bank: i32) -> i64 {
    let banks = world.get::<PrivateBanks>();
    if !banks.postal.contains(&bank) {
        return i64::MAX;
    }
    let held = world.get::<BankShareTable>().held(bank, PLAYER_HOLDER);
    (banks.shares_outstanding[bank as usize] - 2 * held).max(0)
}

/// Whole shares `coins` pay for at `price`.
pub fn shares_for(price: Fx, coins: i64) -> i64 {
    if price.raw() <= 0 {
        return 0;
    }
    (i128::from(coins.max(0)) * i128::from(Fx::ONE_RAW) / i128::from(price.raw())) as i64
}

/// The most of `count` shares whose `cost_of` at `price` is within `coins`.
pub fn affordable(price: Fx, coins: i64, count: i64) -> i64 {
    if coins < 0 || count <= 0 {
        0
    } else if price.raw() <= 0 {
        count
    } else {
        let most = i128::from(coins) * i128::from(Fx::ONE_RAW) / i128::from(price.raw());
        most.min(i128::from(count)) as i64
    }
}

/// Cash, the guarantee reserve, what the bank lent from its own money, its bonds at remaining face
/// and its shares at their price without the premium (rule 5.2).
pub fn book_capital(world: &WorldState, r: Refs, bank: i32) -> i64 {
    Books::of(world, r, &[bank]).capital(world, bank)
}

/// The books of some banks from one pass over the tables: per bank what it holds beside its cash.
/// That stays right while the banks only pay and are paid coins.
pub(super) struct Books(BTreeMap<i32, i64>);

impl Books {
    pub(super) fn of(world: &WorldState, r: Refs, banks: &[i32]) -> Self {
        let start = |bank: i32| {
            let reserve = Account::BankGuarantee(bank).spendable(world).unwrap_or(0);
            reserve + margin_debt(world, r, bank)
        };
        let mut books = Self(banks.iter().map(|&bank| (bank, start(bank))).collect());
        let (player, npc) = (world.get::<LoanTable>(), world.get::<NpcLoanTable>());
        let player = player.lender.iter().zip(&player.capital_part);
        for (&lender, &lent) in player.chain(npc.lender.iter().zip(&npc.capital_part)) {
            if let Some(bank) = LenderId(lender).group() {
                books.add(bank, lent);
            }
        }
        for bill in &world.get::<BillRoom>().secured {
            if let Account::Group(bank) = bill.lender {
                books.add(bank, bill.balance);
            }
        }
        let bonds = world.get::<BondTable>();
        for (&holder, &face) in bonds.holder.iter().zip(&bonds.face) {
            books.add(group_holder(holder), face); // its own inverse
        }
        let shares = world.get::<ShareTable>();
        let mut prices = BTreeMap::new();
        for s in 0..shares.count() {
            let (bank, facility) = (shares.holder[s], shares.facility[s]);
            if books.0.contains_key(&bank) {
                let price = prices.entry(facility);
                let price =
                    *price.or_insert_with(|| share_fundamental(world, r, facility as usize));
                books.add(bank, i64::from(shares.count[s]) * price);
            }
        }
        books
    }

    fn add(&mut self, bank: i32, worth: i64) {
        if let Some(sum) = self.0.get_mut(&bank) {
            *sum += worth;
        }
    }

    /// The book capital of `bank` with the cash it has now.
    fn capital(&self, world: &WorldState, bank: i32) -> i64 {
        world.get::<GroupTable>().cash[bank as usize] + self.0[&bank]
    }
}

fn margin_debt(world: &WorldState, r: Refs, bank: i32) -> i64 {
    let banks = world.get::<PrivateBanks>();
    let nation = banks.nation_of(bank);
    let place = banks.of_nation(nation).iter().position(|&b| b == bank);
    place.map_or(0, |i| {
        world
            .get::<AssetMarkets>()
            .nation_debt_by_bank(nation, r.nodes, r.banks)[i]
    })
}

fn outstanding(world: &WorldState, bank: i32) -> i64 {
    world.get::<PrivateBanks>().shares_outstanding[bank as usize]
}

/// Book capital, at least 0, over the shares outstanding.
pub fn fundamental_price(world: &WorldState, r: Refs, bank: i32) -> Fx {
    price_at(world, bank, book_capital(world, r, bank))
}

fn price_at(world: &WorldState, bank: i32, book: i64) -> Fx {
    let count = outstanding(world, bank);
    if count <= 0 {
        return Fx::ZERO;
    }
    Fx::from_ratio(book.max(0), count)
}

/// The fundamental price times the premium of its continent's stock market (U2).
pub fn share_price(world: &WorldState, r: Refs, bank: i32) -> Fx {
    with_premium(world, bank, fundamental_price(world, r, bank))
}

fn with_premium(world: &WorldState, bank: i32, price: Fx) -> Fx {
    let nation = world.get::<PrivateBanks>().nation_of(bank);
    price.mul_wide(world.get::<AssetMarkets>().nation_premium(nation))
}

/// What one share was worth when the bank was founded.
pub fn founding_price(world: &WorldState, config: &SimulationConfig, bank: i32) -> Fx {
    let start = world.get::<PrivateBanks>().start_capital[bank as usize];
    Fx::from_ratio(start, i64::from(config.bank_shares))
}

/// Whether the player holds more than half of the bank's shares outstanding (rule O4).
pub fn controller_is_player(world: &WorldState, bank: i32) -> bool {
    let held = world.get::<BankShareTable>().held(bank, PLAYER_HOLDER);
    held > 0 && held * 2 > outstanding(world, bank)
}

/// The policy that holds at `bank`: at a trade bank its type's or the controlling player's, at the
/// postal bank the defaults (rules O4, N7).
pub fn policy(world: &WorldState, config: &SimulationConfig, bank: i32) -> BankPolicy {
    let Some(banks) = world.try_get::<PrivateBanks>() else {
        return BankPolicy::defaults(config);
    };
    if banks.trade.contains(&bank) {
        banks.policy[bank as usize]
    } else {
        BankPolicy::defaults(config)
    }
}

/// Every bank's group, postal banks first.
pub(crate) fn all_banks(world: &WorldState) -> Vec<i32> {
    let banks = world.get::<PrivateBanks>();
    banks.postal.iter().chain(&banks.trade).copied().collect()
}

/// What the nation's households offer this week from their idle money, as `bond_desk` counts it.
pub fn households_offer(
    world: &WorldState,
    config: &SimulationConfig,
    offers: &BondOffers,
    turn: i32,
    nation: i32,
) -> i64 {
    let mut offers = offers.clone();
    offers_of(&mut offers, world, config, turn);
    world.get::<PurseState>().nation_nodes[nation as usize]
        .iter()
        .map(|&n| offers.houses[n as usize])
        .sum()
}

/// The player buys `count` of the households' shares of `bank` at the price with the premium,
/// paid from `purse`; returns the coins paid.
pub fn buy_from_households(
    world: &mut WorldState,
    r: Refs,
    bank: i32,
    count: i64,
    purse: Account,
) -> i64 {
    let nation = world.get::<PrivateBanks>().nation_of(bank);
    let cost = cost_of(share_price(world, r, bank), count);
    let paid = transfer_to_nation_households(world, nation, purse, cost, TransferKind::Transfer);
    assert_eq!(paid, cost, "the purse holds the cost");
    let table = world.get_mut::<BankShareTable>();
    table.add(bank, households_holder(nation), -count);
    table.add(bank, PLAYER_HOLDER, count);
    paid
}

impl Desk<'_> {
    /// The player sells up to `count` shares of `bank` to the households, as far as their idle
    /// money goes this week, paid into `purse`; returns the shares sold.
    pub fn sell_to_households(&mut self, bank: i32, count: i64, purse: Account) -> i64 {
        let nation = self.bank_nation(bank);
        let config = &self.r.db.config;
        let price = share_price(self.world, self.r, bank);
        let offered = households_offer(self.world, config, self.offers, self.turn, nation);
        let count = count.min(shares_for(price, offered));
        let want = proceeds_of(price, count);
        let kind = TransferKind::Transfer;
        let payment = (purse, want, 1);
        let taken = take_from_households(
            self.world,
            self.offers,
            config,
            self.turn,
            nation,
            payment,
            kind,
        );
        let sold = if taken >= want {
            count
        } else {
            shares_for(price, taken).min(count)
        };
        let back = taken - proceeds_of(price, sold);
        transfer_to_nation_households(self.world, nation, purse, back, kind);
        let table = self.world.get_mut::<BankShareTable>();
        table.add(bank, PLAYER_HOLDER, -sold);
        table.add(bank, households_holder(nation), sold);
        sold
    }

    fn bank_nation(&self, bank: i32) -> i32 {
        self.world.get::<PrivateBanks>().nation_of(bank)
    }

    fn set_outstanding(&mut self, bank: i32, count: i64) {
        self.world.get_mut::<PrivateBanks>().shares_outstanding[bank as usize] = count;
    }

    /// Pays `amount` of `bank`'s cash to `holder`; returns what was paid.
    fn pay_bank_holder(&mut self, bank: i32, holder: i32, amount: i64, kind: TransferKind) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let nation = self.bank_nation(bank);
        let payer = Account::Group(bank);
        if holder == PLAYER_HOLDER {
            pay_player(self.world, nation, payer, amount, kind)
        } else if holder == HOLDER_TREASURY {
            // What the crown's shares earn is the crown's; any other payment is the wallet's.
            let payee = if kind == TransferKind::Dividend {
                Account::CrownPurse(nation)
            } else {
                Account::BankReserve(nation)
            };
            transfer(self.world, payer, payee, amount, kind)
        } else if let Some(fund) = fund_bank(holder) {
            transfer(self.world, payer, Account::BankFund(fund), amount, kind)
        } else {
            transfer_to_nation_households(self.world, -1 - holder, payer, amount, kind)
        }
    }

    /// Paid issue (rule O7): the player's part is set aside as a right, a postal bank's treasury
    /// takes half of the rest as far as the wallet's excess goes, and the funds the rest as far as
    /// their coins go (P3b). Returns the shares placed.
    pub fn issue_shares(&mut self, bank: i32, count: i64, price: Fx) -> i64 {
        let held = self.world.get::<BankShareTable>().held(bank, PLAYER_HOLDER);
        let before = outstanding(self.world, bank);
        let right = self.set_aside_right(ShareIssuer::Bank(bank), (held, before), count, price);
        let rest = count - right;
        let postal = self.world.get::<PrivateBanks>().postal.contains(&bank);
        let treasury = if postal {
            self.sell_to_treasury(bank, rest / 2, price)
        } else {
            0
        };
        let funds = self.sell_to_funds(bank, rest - treasury, price);
        let placed = treasury + funds;
        let base = outstanding(self.world, bank);
        self.set_outstanding(bank, base + placed);
        self.announce(ShareIssuer::Bank(bank), ShareChange::PaidIssue, placed, 0);
        placed
    }

    fn sell_to_treasury(&mut self, bank: i32, count: i64, price: Fx) -> i64 {
        let nation = self.bank_nation(bank);
        let r = self.r;
        let excess = state_excess(self.world, r.nodes, r.banks, &r.db.config, nation);
        let count = count.min(shares_for(price, excess));
        let coins = proceeds_of(price, count);
        let wallet = Account::BankReserve(nation);
        let paid = transfer(
            self.world,
            wallet,
            Account::Group(bank),
            coins,
            TransferKind::ShareIssue,
        );
        assert_eq!(paid, coins, "the wallet has its excess");
        self.paid_in(bank, paid);
        self.world
            .get_mut::<BankShareTable>()
            .add(bank, HOLDER_TREASURY, count);
        count
    }

    /// The nation's funds, the one with more coins first, each as far as its coins go (P3b).
    fn sell_to_funds(&mut self, bank: i32, count: i64, price: Fx) -> i64 {
        let nation = self.bank_nation(bank);
        let mut left = count;
        for (fund, coins) in subscribing_funds(self.world, self.config(), nation) {
            let n = left.min(shares_for(price, coins));
            if n <= 0 {
                continue;
            }
            let cost = proceeds_of(price, n);
            let paid = transfer(
                self.world,
                Account::BankFund(fund),
                Account::Group(bank),
                cost,
                TransferKind::ShareIssue,
            );
            assert_eq!(paid, cost, "the fund has the coins");
            self.paid_in(bank, paid);
            self.world
                .get_mut::<BankShareTable>()
                .add(bank, fund_holder(fund), n);
            left -= n;
        }
        count - left
    }

    /// A right of the player's that lapsed goes to the funds at this week's price.
    pub fn sell_lapsed_bank_right(&mut self, bank: i32, count: i64) {
        let price = fundamental_price(self.world, self.r, bank);
        let placed = self.sell_to_funds(bank, count, price);
        let total = outstanding(self.world, bank) + placed;
        self.set_outstanding(bank, total);
        self.announce(ShareIssuer::Bank(bank), ShareChange::PaidIssue, placed, 0);
    }

    /// Takes up `count` of the player's right in `bank`, paid from `payer`; returns the shares.
    pub fn take_up_bank_right(&mut self, bank: i32, count: i64, payer: Account) -> i64 {
        let Some(right) = self
            .world
            .get::<ShareCapital>()
            .right(ShareIssuer::Bank(bank))
            .copied()
        else {
            return 0;
        };
        let coins = payer.spendable(self.world).unwrap_or(0);
        let count = count.min(right.count).min(take_up_room(self.world, bank));
        let count = affordable(right.price, coins, count);
        if count <= 0 {
            return 0;
        }
        let cost = cost_of(right.price, count);
        let paid = transfer(
            self.world,
            payer,
            Account::Group(bank),
            cost,
            TransferKind::ShareIssue,
        );
        self.paid_in(bank, paid);
        self.world
            .get_mut::<BankShareTable>()
            .add(bank, PLAYER_HOLDER, count);
        let total = outstanding(self.world, bank) + count;
        self.set_outstanding(bank, total);
        self.reduce_right(ShareIssuer::Bank(bank), count);
        self.announce(
            ShareIssuer::Bank(bank),
            ShareChange::PaidIssue,
            count,
            -cost,
        );
        count
    }

    /// Takes `count` off the player's right in `issuer` that lapses first; a right taken up in full
    /// is gone.
    pub(crate) fn reduce_right(&mut self, issuer: ShareIssuer, count: i64) {
        let rights = &mut self.world.get_mut::<ShareCapital>().rights;
        if let Some(r) = rights
            .iter_mut()
            .find(|r| (r.issuer_kind, r.issuer) == issuer.code())
        {
            r.count -= count;
        }
        rights.retain(|r| r.count > 0);
    }

    /// Bonus issue (rule O7a): every holding times `ratio`; no coin moves.
    pub fn bonus_issue_shares(&mut self, bank: i32, ratio: i64) {
        let table = self.world.get_mut::<BankShareTable>();
        for r in 0..table.count() {
            if table.bank[r] == bank {
                table.count[r] *= ratio;
            }
        }
        self.scale_rights(ShareIssuer::Bank(bank), true, ratio);
        let before = outstanding(self.world, bank);
        self.set_outstanding(bank, before * ratio);
        self.announce(
            ShareIssuer::Bank(bank),
            ShareChange::BonusIssue,
            before * (ratio - 1),
            0,
        );
    }

    /// Consolidation (rule O8): `ratio` shares become one for every holder; a remainder is paid in
    /// coins from the bank's capital at the price without the premium. Not carried out when the bank
    /// would keep no share.
    pub fn consolidate_shares(&mut self, bank: i32, ratio: i64) {
        let price = fundamental_price(self.world, self.r, bank);
        let before = outstanding(self.world, bank);
        let holders = self.world.get::<BankShareTable>().holders(bank);
        let after = holders.iter().map(|(_, count)| count / ratio).sum::<i64>();
        if after == 0 {
            return;
        }
        let mut player_coins = 0;
        for (holder, count) in holders {
            let (kept, rest) = (count / ratio, count % ratio);
            let paid = self.pay_bank_holder(
                bank,
                holder,
                proceeds_of(price, rest),
                TransferKind::Transfer,
            );
            if holder == PLAYER_HOLDER {
                player_coins = paid;
                let nation = self.bank_nation(bank);
                close(self.world, Holding::Bank(bank), (rest, count), paid, nation);
            }
            self.world
                .get_mut::<BankShareTable>()
                .add(bank, holder, kept - count);
        }
        self.set_outstanding(bank, after);
        self.scale_rights(ShareIssuer::Bank(bank), false, ratio);
        let change = ShareChange::Consolidation;
        self.announce(
            ShareIssuer::Bank(bank),
            change,
            after - before,
            player_coins,
        );
    }

    /// Cancels `count` of `holder`'s shares of `bank` (rule O9); the caller tells why.
    pub fn cancel_shares(&mut self, bank: i32, holder: i32, count: i64) {
        self.world
            .get_mut::<BankShareTable>()
            .add(bank, holder, -count);
        let total = outstanding(self.world, bank) - count;
        self.set_outstanding(bank, total);
    }

    /// Paid-in capital is not profit: the quarter's book rises with it.
    fn paid_in(&mut self, bank: i32, coins: i64) {
        self.world.get_mut::<PrivateBanks>().quarter_book[bank as usize] += coins;
    }

    /// The quarter's profit: book capital over what it was at the last quarter end.
    fn quarter_profit(&self, books: &Books, bank: i32) -> i64 {
        let book = self.world.get::<PrivateBanks>().quarter_book[bank as usize];
        self.book(books, bank) - book
    }

    pub(super) fn all_books(&self) -> Books {
        Books::of(self.world, self.r, &all_banks(self.world))
    }

    /// The book capital of `bank` by `books`.
    pub(super) fn book(&self, books: &Books, bank: i32) -> i64 {
        let book = books.capital(self.world, bank);
        #[cfg(feature = "testing")]
        assert_eq!(
            book,
            book_capital(self.world, self.r, bank),
            "the books of bank {bank} are out of date"
        );
        book
    }

    fn cash_above_floor(&self, bank: i32) -> i64 {
        let cash = self.world.get::<GroupTable>().cash[bank as usize];
        (cash - liquidity_floor(self.world, &self.r.db.config, bank)).max(0)
    }

    /// Quarter end: every bank pays its dividend share of the quarter's profit by share, as far as
    /// its cash above the liquidity floor goes (rule O3).
    pub fn pay_dividends(&mut self) {
        let books = self.all_books();
        for bank in all_banks(self.world) {
            let profit = self.quarter_profit(&books, bank);
            self.pay_dividend(bank, profit);
        }
    }

    fn pay_dividend(&mut self, bank: i32, profit: i64) {
        let permille = policy(self.world, &self.r.db.config, bank).dividend_permille;
        let amount = (profit.max(0) * i64::from(permille) / 1000).min(self.cash_above_floor(bank));
        let count = outstanding(self.world, bank);
        if amount <= 0 || count <= 0 {
            return;
        }
        let (mut paid, mut player) = (0, 0);
        for (holder, held) in self.world.get::<BankShareTable>().holders(bank) {
            let part = (i128::from(amount) * i128::from(held) / i128::from(count)) as i64;
            let got = self.pay_bank_holder(bank, holder, part, TransferKind::Dividend);
            paid += got;
            if holder == PLAYER_HOLDER {
                player = got;
            }
        }
        let banks = self.world.get_mut::<PrivateBanks>();
        banks.dividend[bank as usize] = (paid, self.turn);
        banks.player_dividend[bank as usize] = player;
    }

    /// Quarter end, after the dividends: trade banks well above their start capital buy the
    /// households' shares at the price with the premium and cancel them (rule O9).
    pub fn buy_back(&mut self) {
        let trade = self.world.get::<PrivateBanks>().trade.clone();
        let books = self.all_books();
        for bank in trade {
            let profit = self.quarter_profit(&books, bank);
            self.buy_back_bank(&books, bank, profit);
        }
    }

    fn buy_back_bank(&mut self, books: &Books, bank: i32, profit: i64) {
        let config = &self.r.db.config;
        let start = self.world.get::<PrivateBanks>().start_capital[bank as usize];
        let above = start * i64::from(config.bank_buyback_above_permille) / 1000;
        let book = self.book(books, bank);
        if profit <= 0 || book <= above {
            return;
        }
        let spend = (profit * i64::from(config.bank_buyback_permille) / 1000)
            .min(self.cash_above_floor(bank));
        let nation = self.bank_nation(bank);
        let holder = households_holder(nation);
        let price = with_premium(self.world, bank, price_at(self.world, bank, book));
        let held = self.world.get::<BankShareTable>().held(bank, holder);
        let count = held.min(shares_for(price, spend));
        let coins = proceeds_of(price, count);
        if count <= 0 || coins <= 0 {
            return;
        }
        let paid = transfer_to_nation_households(
            self.world,
            nation,
            Account::Group(bank),
            coins,
            TransferKind::Transfer,
        );
        if paid < coins {
            return;
        }
        self.cancel_shares(bank, holder, count);
        self.announce(ShareIssuer::Bank(bank), ShareChange::BuyBack, -count, 0);
    }

    /// The quarter's dividends and buy-backs, then the book capital the next quarter is measured
    /// from.
    fn quarter_end(&mut self, books: &Books) {
        for bank in all_banks(self.world) {
            let profit = self.quarter_profit(books, bank);
            self.pay_dividend(bank, profit);
            if self.world.get::<PrivateBanks>().trade.contains(&bank) {
                self.buy_back_bank(books, bank, profit);
            }
            self.mark_quarter(books, bank);
        }
    }

    /// Book capital as it is now becomes the reference for the quarter's profit.
    pub(super) fn mark_quarter(&mut self, books: &Books, bank: i32) {
        let book = self.book(books, bank);
        self.world.get_mut::<PrivateBanks>().quarter_book[bank as usize] = book;
    }

    /// A bank whose price reaches `share.regroup_ratio` times its founding price makes a bonus
    /// issue (rule O7a).
    fn bonus_due(&mut self, books: &Books) {
        let config = &self.r.db.config;
        let ratio = i64::from(config.share_regroup_ratio);
        for bank in all_banks(self.world) {
            let founding = founding_price(self.world, config, bank);
            let book = self.book(books, bank);
            let price = price_at(self.world, bank, book);
            if founding.raw() > 0 && price.raw() >= founding.raw().saturating_mul(ratio) {
                self.bonus_issue_shares(bank, ratio);
            }
        }
    }
}

/// Each week: the bonus issues due, and at a quarter's end the dividends and buy-backs.
pub(super) fn step(ctx: &mut SimContext) {
    let quarter_end = ctx.turn() % WEEKS_PER_QUARTER == 0;
    crate::agents::share_capital::with_desk(ctx, |desk| {
        let books = desk.all_books();
        desk.bonus_due(&books);
        if quarter_end {
            desk.quarter_end(&books);
        }
    });
}

/// The shares every bank starts with: the households hold the trade bank's and half of the
/// postal bank's, the treasury the other half (rule 5.2).
pub(super) fn found(banks: &PrivateBanks, config: &SimulationConfig) -> (Vec<i64>, BankShareTable) {
    let count = i64::from(config.bank_shares);
    let mut outstanding = vec![0; banks.start_capital.len()];
    let mut table = BankShareTable::default();
    for nation in 0..banks.postal.len() as i32 {
        let [postal, trade] = banks.of_nation(nation);
        let households = households_holder(nation);
        table.add(postal, households, count - count / 2);
        table.add(postal, HOLDER_TREASURY, count / 2);
        table.add(trade, households, count);
        outstanding[postal as usize] = count;
        outstanding[trade as usize] = count;
    }
    (outstanding, table)
}

/// Whether every bank's holdings sum to its shares outstanding and name only holders there are.
pub(super) fn shares_are_sound(world: &WorldState, banks: &PrivateBanks) -> bool {
    let Some(table) = world.try_get::<BankShareTable>() else {
        return false;
    };
    let nations = banks.postal.len() as i32;
    let known = |holder: i32| {
        holder == PLAYER_HOLDER
            || holder == HOLDER_TREASURY
            || (-nations..0).contains(&holder)
            || fund_bank(holder).is_some_and(|b| banks.nation_of(b) >= 0)
    };
    banks.shares_outstanding.len() == banks.start_capital.len()
        && (0..table.count()).all(|r| {
            table.count[r] > 0 && known(table.holder[r]) && banks.nation_of(table.bank[r]) >= 0
        })
        && banks
            .shares_outstanding
            .iter()
            .enumerate()
            .all(|(g, &n)| n >= 0 && table.total(g as i32) == n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_core::DetRandom;

    /// The search `affordable` replaced.
    fn one_at_a_time(price: Fx, coins: i64, count: i64) -> i64 {
        (0..=count)
            .rev()
            .find(|&n| cost_of(price, n) <= coins)
            .unwrap_or(0)
    }

    fn assert_same(price: Fx, coins: i64, count: i64) {
        assert_eq!(
            affordable(price, coins, count),
            one_at_a_time(price, coins, count),
            "price {price:?}, {coins} coins, a right of {count}"
        );
    }

    #[test]
    fn affordable_counts_as_the_search_did() {
        let mut rng = DetRandom::new(11);
        let whole = Fx::ONE_RAW;
        for _ in 0..20_000 {
            let price = Fx::from_raw(match rng.next_int_range(0, 3) {
                0 => i64::from(rng.next_int_range(0, 4)),
                1 => i64::from(rng.next_int_range(0, 300)) * whole,
                _ => i64::from(rng.next_int_range(1, i32::MAX)),
            });
            let count = i64::from(rng.next_int_range(-2, 300));
            assert_same(price, i64::from(rng.next_int_range(-2, 5_000)), count);
            // At the edge: what some count costs, and a coin to each side.
            let cost = cost_of(price, i64::from(rng.next_int_range(0, 300)));
            for coins in cost - 1..=cost + 1 {
                assert_same(price, coins, count);
            }
        }
        for price in [Fx::ZERO, Fx::from_raw(1), Fx::ONE, Fx::from_raw(i64::MAX)] {
            for coins in [-1, 0, 1, i64::MAX] {
                assert_same(price, coins, 1_000);
            }
        }
        let right = 1_000_000;
        assert_eq!(affordable(Fx::from_int(100), 100_000, right), 1_000);
    }
}
