//! Demand deposits at the private banks, and the one account that takes or pays the player's
//! money in a nation, at a private bank or at the national bank.
use super::PrivateBanks;
use crate::agents::asset_prices::{short_required, Refs};
use crate::agents::banks::{change_deposit, pay_from_deposit, pay_into_deposit, BankState};
use crate::agents::columns::{read_list, write_col};
use crate::agents::purses::PurseState;
use crate::agents::receipts::reserved_deposit;
use crate::commands::support::player_has_company;
use crate::stats::bond_evidence::record_deposit;
use crate::stats::{read_account_code, transfer, write_account_code, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

/// Who may claim how many coins at which private bank, and the coins in each bank's vault
/// (`agents.custody`, version 1). The vault always holds exactly what may be claimed (rule F2).
/// Only the methods change the first three columns: they keep the index beside them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustodyTable {
    pub holder: Vec<Account>,
    /// The bank's group.
    pub bank: Vec<i32>,
    pub amount: Vec<i64>,
    /// Per group there was at the start: the customers' coins a bank keeps, else 0.
    pub vault: Vec<i64>,
    /// The row of each holder at each bank; not saved.
    index: BTreeMap<(Account, i32), usize>,
}

impl CustodyTable {
    pub(super) fn new(groups: usize) -> Self {
        Self {
            vault: vec![0; groups],
            ..Self::default()
        }
    }

    /// What `holder` may claim at `bank`.
    pub fn claim(&self, holder: Account, bank: i32) -> i64 {
        let row = self.index.get(&(holder, bank));
        row.map_or(0, |&row| self.amount[row])
    }

    /// The banks that keep coins of `holder`, with its claim at each.
    pub fn claims_of(&self, holder: Account) -> impl Iterator<Item = (i32, i64)> + '_ {
        let rows = self.index.range((holder, i32::MIN)..=(holder, i32::MAX));
        rows.map(|(&(_, bank), &row)| (bank, self.amount[row]))
    }

    /// Every claim there is: its holder, the bank and the coins.
    pub fn claims(&self) -> impl Iterator<Item = (Account, i32, i64)> + '_ {
        let rows = self.holder.iter().zip(&self.bank).zip(&self.amount);
        rows.map(|((&holder, &bank), &amount)| (holder, bank, amount))
    }

    fn change(&mut self, holder: Account, bank: i32, delta: i64) {
        match self.index.get(&(holder, bank)) {
            Some(&row) if self.amount[row] + delta != 0 => self.amount[row] += delta,
            Some(&row) => self.remove(row),
            None if delta != 0 => {
                self.index.insert((holder, bank), self.holder.len());
                self.holder.push(holder);
                self.bank.push(bank);
                self.amount.push(delta);
            }
            None => {}
        }
    }

    fn remove(&mut self, row: usize) {
        let gone = (self.holder.swap_remove(row), self.bank.swap_remove(row));
        self.amount.swap_remove(row);
        self.index.remove(&gone);
        if let Some(&holder) = self.holder.get(row) {
            self.index.insert((holder, self.bank[row]), row);
        }
    }

    /// Every claim is of a customer's one row at a bank (`is_customer`), and every vault holds its
    /// customers' coins.
    pub(super) fn is_full(&self, is_customer: impl Fn(Account, i32) -> bool) -> bool {
        let mut owed = vec![0i64; self.vault.len()];
        for (holder, bank, amount) in self.claims() {
            if amount < 0 || !is_customer(holder, bank) {
                return false;
            }
            let Some(sum) = owed[bank as usize].checked_add(amount) else {
                return false;
            };
            owed[bank as usize] = sum;
        }
        owed == self.vault && self.index.len() == self.holder.len()
    }
}

impl Component for CustodyTable {
    fn key(&self) -> &'static str {
        "agents.custody"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.vault);
        write_col(w, &self.bank);
        write_col(w, &self.amount);
        for &holder in &self.holder {
            write_account_code(holder, w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.vault)?;
        read_list(r, &mut self.bank)?;
        read_list(r, &mut self.amount)?;
        if self.bank.len() != self.amount.len() {
            return Err(IoError::InvalidLength);
        }
        self.holder = (0..self.bank.len())
            .map(|_| read_account_code(r))
            .collect::<Result<_, _>>()?;
        let keys = self.holder.iter().copied().zip(self.bank.iter().copied());
        self.index = keys.zip(0..).collect();
        Ok(())
    }
}

/// Changes a claim. What merchants keep at a bank is left out of the evidence of its nation's
/// credibility, as the savings of households are (MH4).
fn change_claim(world: &mut WorldState, holder: Account, bank: i32, delta: i64) {
    world.get_mut::<CustodyTable>().change(holder, bank, delta);
    if !matches!(holder, Account::Merchant(_)) {
        let nation = world.get::<PrivateBanks>().nation_of(bank);
        record_deposit(world, nation, delta);
    }
}

/// Puts `holder`'s own coins into `bank`'s vault; returns what was paid in.
pub fn deposit(world: &mut WorldState, holder: Account, bank: i32, amount: i64) -> i64 {
    pay_in(world, holder, bank, (holder, amount, TransferKind::Deposit))
}

/// Pays `holder` out of `bank`'s vault, as far as their claim goes; returns what was paid.
pub fn withdraw(world: &mut WorldState, holder: Account, bank: i32, amount: i64) -> i64 {
    pay_out(
        world,
        holder,
        bank,
        (holder, amount, TransferKind::Withdraw),
    )
}

fn pay_in(
    world: &mut WorldState,
    holder: Account,
    bank: i32,
    (payer, amount, kind): (Account, i64, TransferKind),
) -> i64 {
    let paid = transfer(world, payer, Account::BankVault(bank), amount, kind);
    change_claim(world, holder, bank, paid);
    paid
}

fn pay_out(
    world: &mut WorldState,
    holder: Account,
    bank: i32,
    (payee, amount, kind): (Account, i64, TransferKind),
) -> i64 {
    let amount = amount.min(world.get::<CustodyTable>().claim(holder, bank));
    let paid = transfer(world, Account::BankVault(bank), payee, amount, kind);
    change_claim(world, holder, bank, -paid);
    paid
}

/// The player's own purse in `nation`'s coin: the holder of their deposits there.
fn purse_in(world: &WorldState, nation: i32) -> Account {
    Account::Player(world.get::<PurseState>().continent_of(nation as usize))
}

fn purse_at(world: &WorldState, bank: i32) -> Account {
    purse_in(world, world.get::<PrivateBanks>().nation_of(bank))
}

/// In `player_main_bank`: the player's dealing bank in this nation is the national bank's custody.
pub const MAIN_NATIONAL: i32 = -2;

/// The fund the player's income in `nation` buys units of, when their dealing account is one.
fn main_fund(world: &WorldState, nation: i32) -> Option<usize> {
    let main = world.get::<PrivateBanks>().player_main_bank[nation as usize];
    let bank = super::fund::fund_bank(main)?;
    let funds = world.get::<super::fund::FundTable>();
    (0..funds.count()).find(|&f| funds.bank[f] == bank)
}

/// Where the player's income in `nation` goes (Change C): their dealing account there, a private
/// bank's vault with or without a company; the national custody (`MAIN_NATIONAL`) with a company,
/// else the postal bank's vault; their purse for a fund (the units are bought from it) or none.
pub fn player_account_in(world: &WorldState, nation: i32) -> Account {
    let banks = world.get::<PrivateBanks>();
    match banks.player_main_bank[nation as usize] {
        MAIN_NATIONAL if player_has_company(world) => Account::NationalCustody(nation),
        MAIN_NATIONAL => Account::BankVault(banks.of_nation(nation)[0]),
        bank if bank >= 0 => Account::BankVault(bank),
        _ => purse_in(world, nation),
    }
}

/// Pays the player's income in `nation` into the account it belongs in; returns what was paid.
pub(crate) fn pay_player(
    world: &mut WorldState,
    nation: i32,
    payer: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    route_player_payment(world, nation, payer, amount, kind).1
}

pub(crate) fn route_player_payment(
    world: &mut WorldState,
    nation: i32,
    payer: Account,
    amount: i64,
    kind: TransferKind,
) -> (Account, i64, Option<(i32, i64, i64)>) {
    let account = player_account_in(world, nation);
    let mut subscription = None;
    let paid = match account {
        Account::BankVault(bank) => {
            let holder = purse_in(world, nation);
            pay_in(world, holder, bank, (payer, amount, kind))
        }
        Account::NationalCustody(_) => pay_into_deposit(world, nation, payer, amount, kind),
        purse => {
            // A far sale settles into this very purse: the coins are there already.
            let paid = if payer == purse {
                amount
            } else {
                transfer(world, payer, purse, amount, kind)
            };
            if let Some(fund) = main_fund(world, nation) {
                // Coins that buy no whole unit stay in the purse (`subscribe`'s own rule).
                let (units, coins) = super::fund::subscribe_counted(world, fund, purse, paid);
                if units > 0 {
                    let bank = world.get::<super::fund::FundTable>().bank[fund];
                    subscription = Some((bank, units, coins));
                }
            }
            paid
        }
    };
    if kind == TransferKind::Dividend {
        crate::agents::share_income::with_income(world, |s| s.add_income(nation, paid));
    }
    (account, paid, subscription)
}

/// Pays `payee` from the player's deposit in `account`; returns what was paid.
pub(crate) fn pay_from(
    world: &mut WorldState,
    account: Account,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    match account {
        Account::NationalCustody(nation) => pay_from_deposit(world, nation, payee, amount, kind),
        Account::BankVault(bank) => {
            let holder = purse_at(world, bank);
            pay_out(world, holder, bank, (payee, amount, kind))
        }
        _ => 0,
    }
}

/// Takes `amount` off the player's claim on a custody account; the caller moves the coins.
pub(crate) fn take_claim(world: &mut WorldState, account: Account, amount: i64) {
    match account {
        Account::NationalCustody(nation) => change_deposit(world, nation, -amount),
        Account::BankVault(bank) => {
            let holder = purse_at(world, bank);
            change_claim(world, holder, bank, -amount);
        }
        _ => unreachable!("not a custody account: {account:?}"),
    }
}

/// The custody accounts the player can have in a nation, the national bank's first.
pub fn player_accounts(world: &WorldState, nation: i32) -> [Account; 3] {
    let [postal, trade] = world.get::<PrivateBanks>().of_nation(nation);
    [
        Account::NationalCustody(nation),
        Account::BankVault(postal),
        Account::BankVault(trade),
    ]
}

/// The player's deposit in a custody account.
pub fn player_deposit_in(world: &WorldState, account: Account) -> i64 {
    match account {
        Account::NationalCustody(nation) => {
            world.get::<BankState>().player_deposit[nation as usize]
        }
        Account::BankVault(bank) => world
            .get::<CustodyTable>()
            .claim(purse_at(world, bank), bank),
        _ => 0,
    }
}

/// What the player can still draw from `account`: the deposit less what open purchases reserved.
pub fn free_in(world: &WorldState, account: Account) -> i64 {
    (player_deposit_in(world, account) - reserved_deposit(world, account)).max(0)
}

/// What the player may spend from `account` at will: the free deposit less the margin it holds
/// on short sales. Covering a short and margin calls draw on `free_in`.
pub fn spendable_in(world: &WorldState, r: Refs, account: Account) -> i64 {
    let margin = match account {
        Account::BankVault(bank) => short_required(world, r, bank, r.db.config.short_open_share),
        _ => 0,
    };
    (free_in(world, account) - margin).max(0)
}

/// The custody accounts of the banks with a branch at `node`, the national bank's last.
pub(crate) fn custody_accounts(
    world: &WorldState,
    nodes: &NodeTable,
    seats: &NodeBanks,
    node: i32,
) -> Vec<Account> {
    let nation = seats.branch_nation(nodes, node);
    if nation < 0 {
        return Vec::new();
    }
    let [postal, trade] = world.get::<PrivateBanks>().of_nation(nation);
    vec![
        Account::BankVault(trade),
        Account::BankVault(postal),
        Account::NationalCustody(nation),
    ]
}

/// The deposit that pays for goods at `node` (rule D5): the one with the most free coins; on a
/// tie the national bank's, then the postal bank's.
pub fn paying_account(world: &WorldState, r: Refs, node: i32) -> Option<Account> {
    custody_accounts(world, r.nodes, r.banks, node)
        .into_iter()
        .filter(|&account| spendable_in(world, r, account) > 0)
        .max_by_key(|&account| spendable_in(world, r, account))
}
