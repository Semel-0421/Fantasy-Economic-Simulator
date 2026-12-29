//! The quarter opening: every member settles its profit, then the company pays what is left to
//! its partners (design 5.6 and 5.7).
use super::assets::{company_figures, working_cash, AssetReader};
use super::desk::Desk;
use super::figures::{RowAssets, RowFigures};
use super::purse::Purpose;
use super::split::split;
use super::week::{company_coins, weekly_wages};
use super::{Stake, WorkingAccount};
use crate::agents::intermediation::creditor_payment::CreditorPayment;
use crate::agents::merchants::exits::own_debts::pay_capital;
use crate::agents::ContractTable;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::Account;
use crate::SimContext;
use std::collections::BTreeSet;

/// Every row settles before a company pays, so none waits for the coins of a later row.
pub(crate) fn settle_members(ctx: &mut SimContext) {
    Desk::open(ctx, |desk| {
        let accounts = &desk.book().accounts;
        let owners = accounts.keys().copied().map(Account::Merchant);
        let assets = AssetReader::new(desk.world, desk.nodes(), &[], owners);
        let rows: Vec<_> = accounts.keys().map(|&row| (row, assets.row(row))).collect();
        for (row, assets) in rows {
            settle_row(desk, row, assets);
        }
        for company in companies(desk) {
            pay_held(desk, company);
        }
    });
}

/// After tax and spin-off service, each continuing company pays its members.
pub(crate) fn pay_out(ctx: &mut SimContext) {
    Desk::open(ctx, |desk| {
        for company in companies(desk) {
            if pay_held(desk, company) {
                pay_capital_debts(desk, company);
                pay_owed(desk, company);
                pay_profit(desk, company);
            }
        }
    });
}

fn companies(desk: &Desk) -> BTreeSet<i32> {
    let accounts = desk.book().accounts.values();
    let estates = &desk
        .world
        .get::<ContractTable>()
        .intermediation
        .company_estates;
    accounts
        .map(|account| account.company)
        .filter(|company| !estates.contains_key(company))
        .collect()
}

fn settle_row(desk: &mut Desk, row: i32, assets: RowAssets) {
    let account = &desk.book().accounts[&row];
    let company = account.company;
    let profit = RowFigures {
        account,
        assets: &assets,
    }
    .profit();
    let shared = (i128::from(profit.max(0)) * i128::from(account.share) / 1000) as i64;
    MerchantExitStats::shared(desk.world, company, profit.max(0) - shared);
    let account = account_mut(desk, row);
    if profit > 0 {
        account.own += profit - shared;
        account.lost = 0;
    }
    let returned = account.capital.min(account.held);
    account.capital -= returned;
    account.held -= returned;
    let kept = account.held.min(shared);
    account.held -= kept;
    let due = shared - kept;
    // What the exchange leaves in the row is the company's: capital from now on.
    let unpaid = due - desk.collect(company, row, due, Purpose::ProfitShare);
    account_mut(desk, row).capital += unpaid;

    let coins = desk.own_coins(row);
    let assets = RowAssets { coins, ..assets };
    let account = &desk.book().accounts[&row];
    let figures = RowFigures {
        account,
        assets: &assets,
    };
    let kept = working_cash(desk.world, desk.config(), row).max(figures.own_left());
    let spare = (coins - kept)
        .clamp(0, account.capital)
        .min(desk.coins(row));
    desk.collect(company, row, spare, Purpose::CapitalReturn);
}

fn account_mut<'a>(desk: &'a mut Desk, row: i32) -> &'a mut WorkingAccount {
    let book = &mut desk.world.get_mut::<ContractTable>().partnership;
    book.accounts.get_mut(&row).expect("a member's account")
}

/// Pays F in row order. Returns whether none is left open.
fn pay_held(desk: &mut Desk, company: i32) -> bool {
    let mut settled = true;
    for row in desk.book().members(company) {
        let held = desk.book().accounts[&row].held;
        if held > 0 {
            let payable = company_coins(desk.world, desk.services, company).payable;
            let pair = (desk.company_currency(company), desk.row_currency(row));
            let due = held.min(desk.reach(payable, pair.0, pair.1));
            settled &= desk.hand_out(company, row, due, Purpose::HeldPaid) == held;
        }
    }
    settled
}

/// Payable coins less a payout, what stays reserved for the rows after it and the wage reserve.
/// Negative when they do not cover the payout.
struct Distributable {
    payable: i64,
    reserve: i64,
    /// The stake of each member, and its coins below W in its currency and the company's rate.
    rows: Vec<Lack>,
}

struct Lack {
    row: i32,
    stake: Option<i64>,
    /// W less the coins, in the company's currency; negative above W.
    lack: i64,
    /// Coins of the company that wait for the row and will fill its lack.
    owed: i64,
}

impl Lack {
    fn reserve_after(&self, part: i64) -> i64 {
        (self.lack - part).max(self.owed)
    }
}

impl Distributable {
    fn of(desk: &Desk, company: i32) -> Self {
        let currency = desk.company_currency(company);
        let book = desk.book();
        let lack = |row: i32| {
            let lack = working_cash(desk.world, desk.config(), row) - desk.own_coins(row);
            let stake = book.stakes.get(&row);
            Lack {
                row,
                stake: stake.map(|stake| stake.stake),
                lack: desk.convert(lack, desk.row_currency(row), currency),
                owed: 0,
            }
        };
        let weeks = i64::from(desk.config().merchant_exits.partner_reserve_weeks);
        Self {
            payable: company_coins(desk.world, desk.services, company).payable,
            reserve: weeks * weekly_wages(desk.world, desk.services, company),
            rows: book.members(company).into_iter().map(lack).collect(),
        }
    }

    /// What is owed to partners is not for the others.
    fn for_profit(desk: &Desk, company: i32) -> Self {
        let mut coins = Self::of(desk, company);
        for row in &mut coins.rows {
            row.owed = desk.book().stakes.get(&row.row).map_or(0, |s| s.owed);
        }
        coins
    }

    /// The part of each partner by its stake.
    fn parts(&self, payout: i64) -> Vec<(i32, i64)> {
        let partners = self
            .rows
            .iter()
            .filter_map(|row| Some((row.row, row.stake?)));
        let (rows, stakes): (Vec<_>, Vec<_>) = partners.unzip();
        rows.into_iter().zip(split(payout, &stakes)).collect()
    }

    fn after(&self, payout: i64) -> i64 {
        self.left(self.parts(payout))
    }

    /// `parts` in row order.
    fn left(&self, parts: Vec<(i32, i64)>) -> i64 {
        let payout: i64 = parts.iter().map(|part| part.1).sum();
        let mut parts = parts.into_iter().peekable();
        let reserved = self.rows.iter().map(|row| {
            let part = parts.next_if(|part| part.0 == row.row);
            row.reserve_after(part.map_or(0, |part| part.1))
        });
        self.payable - payout - reserved.sum::<i64>() - self.reserve
    }
}

/// The oldest first, whether or not the company has earned anything.
fn pay_capital_debts(desk: &mut Desk, company: i32) {
    let debtor = Account::Group(company);
    let debts = desk.book().capital_debts.iter().enumerate();
    let owed = debts.filter(|(_, debt)| debt.debtor == debtor);
    let mut order: Vec<_> = owed.map(|(at, debt)| (debt.due_since(), at)).collect();
    order.sort_unstable();
    for (_, at) in order {
        let debt = desk.book().capital_debts[at].clone();
        let coins = Distributable::of(desk, company).after(0).max(0);
        let owed = (debt.outstanding, debt.currency);
        let payment = CreditorPayment::new(desk.world, desk.nodes(), debt.creditor, owed);
        let pay = |desk: &mut Desk| {
            let (nodes, budget) = (desk.services.get(), &mut desk.conversion);
            pay_capital(desk.world, nodes, budget, (&debt, payment, coins))
        };
        let paid = match debt.creditor {
            Account::Merchant(row) => desk.payout(row, pay),
            _ => pay(desk),
        };
        let book = &mut desk.world.get_mut::<ContractTable>().partnership;
        book.capital_debts[at].outstanding -= paid;
    }
    let book = &mut desk.world.get_mut::<ContractTable>().partnership;
    book.capital_debts.retain(|debt| debt.outstanding > 0);
}

fn stake_mut<'a>(desk: &'a mut Desk, row: i32) -> &'a mut Stake {
    let book = &mut desk.world.get_mut::<ContractTable>().partnership;
    book.stakes.get_mut(&row).expect("a partner's stake")
}

/// Earlier parts of the profit that the exchange could not change, in row order. As with new
/// profit, lost capital is earned back first.
fn pay_owed(desk: &mut Desk, company: i32) {
    let mut paid = 0;
    for row in desk.book().partners(company) {
        let owed = desk.book().stakes[&row].owed;
        if owed > 0 {
            let coins = Distributable::of(desk, company);
            let most = owed.min(above_stakes(desk, company));
            let due = largest_payout(|due| coins.left(vec![(row, due)]), most);
            if due > 0 {
                let moved = desk.distribute(company, row, due);
                stake_mut(desk, row).owed -= moved;
                paid += moved;
            }
        }
    }
    if paid > 0 {
        MerchantExitStats::distributed(desk.world, paid);
    }
}

/// B by the stakes, once: what a row still lacks to W after it stays set aside in the company, and
/// what the exchange cannot change stays owed to its partner.
fn pay_profit(desk: &mut Desk, company: i32) {
    let coins = Distributable::for_profit(desk, company);
    if coins.payable == 0 {
        return;
    }
    let payout = largest_payout(|payout| coins.after(payout), surplus(desk, company));
    let mut paid = 0;
    for (row, part) in coins.parts(payout) {
        if part > 0 {
            let moved = desk.distribute(company, row, part);
            stake_mut(desk, row).owed += part - moved;
            paid += moved;
        }
    }
    if paid > 0 {
        MerchantExitStats::distributed(desk.world, paid);
    }
}

/// What the company has earned and not shared; 0 without a partner.
fn surplus(desk: &Desk, company: i32) -> i64 {
    (above_stakes(desk, company) - owed_to_partners(desk, company)).max(0)
}

/// E less the stakes, at least 0: what is owed to partners is in it.
fn above_stakes(desk: &Desk, company: i32) -> i64 {
    let book = desk.book();
    let partners = book.partners(company).into_iter();
    let stakes: Vec<_> = partners.map(|row| &book.stakes[&row]).collect();
    if stakes.is_empty() {
        return 0;
    }
    let figures = company_figures(desk.world, desk.nodes(), &[], company);
    (figures.gain(&stakes) + owed_to_partners(desk, company)).max(0)
}

fn owed_to_partners(desk: &Desk, company: i32) -> i64 {
    let book = desk.book();
    let partners = book.partners(company).into_iter();
    partners.map(|row| book.stakes[&row].owed).sum()
}

/// What a company could still pay after an opening, and to whom; moves nothing.
#[cfg(feature = "testing")]
pub(crate) fn unpaid_after_opening(ctx: &mut SimContext) -> Vec<(i32, &'static str, i64)> {
    Desk::open(ctx, |desk| {
        let mut unpaid = Vec::new();
        for company in companies(desk) {
            let coins = Distributable::of(desk, company);
            let held = desk.book().members(company).into_iter().map(|row| {
                let held = desk.book().accounts[&row].held;
                let pair = (desk.company_currency(company), desk.row_currency(row));
                held.min(desk.reach(coins.payable, pair.0, pair.1))
            });
            let owed = desk.book().capital_debts.iter();
            let owed = owed.filter(|debt| debt.debtor == Account::Group(company));
            let owed = owed.map(|debt| {
                let reach = coins.after(0).max(0);
                let currency = desk.company_currency(company);
                debt.outstanding
                    .min(desk.reach(reach, currency, debt.currency))
            });
            let shares = desk.book().partners(company).into_iter().map(|row| {
                let owed = desk.book().stakes[&row].owed;
                let payable = owed
                    .min(coins.after(0).max(0))
                    .min(above_stakes(desk, company));
                let pair = (desk.company_currency(company), desk.row_currency(row));
                desk.reach(payable, pair.0, pair.1)
            });
            let profit = Distributable::for_profit(desk, company).after(0);
            let profit = profit.min(surplus(desk, company));
            // Rounding leaves less than one coin a partner.
            let rounding = (desk.book().partners(company).len() as i64).max(2);
            let cases = [
                ("coins held for a row", held.max()),
                ("a capital debt", owed.max()),
                ("a share of an earlier profit", shares.max()),
                ("profit", Some(profit).filter(|&coins| coins >= rounding)),
            ];
            let open = cases.into_iter().filter_map(|(what, coins)| {
                let coins = coins.filter(|&coins| coins > 0)?;
                Some((company, what, coins))
            });
            unpaid.extend(open);
        }
        unpaid
    })
}

/// A payout up to `surplus` that the coins cover. The largest but for a coin that rounding moves
/// between the parts.
fn largest_payout(distributable: impl Fn(i64) -> i64, surplus: i64) -> i64 {
    let (mut covered, mut most) = (0, surplus);
    while covered < most {
        let middle = covered + (most - covered + 1) / 2;
        if distributable(middle) >= 0 {
            covered = middle;
        } else {
            most = middle - 1;
        }
    }
    covered
}

#[cfg(test)]
#[path = "quarter_tests.rs"]
mod tests;
