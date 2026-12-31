//! A member leaves its company with its part (design 5.8, steps 1 to 4, and section 16).
use super::assets::{company_figures, row_assets, AssetReader, Good};
use super::closing::{name_successor, uncovered};
use super::desk::Desk;
use super::entry::{brings_something, is_partnership, leave_book};
use super::figures::RowFigures;
use super::purse::{tagged_debt_paid, Purpose};
use super::week::company_coins;
use super::{CapitalDebt, PartnershipBook};
use crate::agents::balance_sheet::merchant_loan;
use crate::agents::intermediation::arrears::{
    attach_debts, restore_linked_tolls, take_tolls, LinkedDebt,
};
use crate::agents::intermediation::custody::settle_memberless_estate;
use crate::agents::intermediation::tax::{pass_company_tax_allotment, TaxAmount};
use crate::agents::intermediation::Debt;
use crate::agents::merchants::coins_at_bank::draw;
use crate::agents::merchants::exits::rank_of;
use crate::agents::ContractTable;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use crate::SimContext;

/// What a member owes after the hand-over and what it still holds, in the row's currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Leaving {
    pub excess: i64,
    pub holding: i64,
}

impl Leaving {
    /// The part of what the row holds that its receiver pays for.
    pub(crate) fn sold(&self) -> i64 {
        self.excess.min(self.holding).max(0)
    }

    pub(crate) fn sold_price(&self, market: i64) -> i64 {
        self.sold_part(i128::from(market)) as i64
    }

    pub(crate) fn sold_book(&self, book: TaxAmount) -> TaxAmount {
        TaxAmount::from_raw(self.sold_part(book.raw()))
    }

    /// The sold part of a value of the whole row, rounded down.
    fn sold_part(&self, value: i128) -> i128 {
        match self.sold() {
            0 => 0,
            sold => value * i128::from(sold) / i128::from(self.holding),
        }
    }
}

/// Member and company settle what each owes the other; the member's account and stake end.
pub(crate) fn settle_leaving(ctx: &mut SimContext, company: i32, row: i32) -> Leaving {
    return_capital(ctx, company, row);
    settle_memberless_estate(ctx, company);
    let due = entitlement(ctx, company, row) - holding(ctx, row);
    let mut excess = 0;
    if due > 0 {
        pay_part(ctx, company, row, due);
    } else {
        excess = pay_company(ctx, company, row, -due);
        if book(&ctx.world).stakes.contains_key(&row) {
            excess -= take_over_debts(ctx, company, row, excess);
        }
    }
    let leaving = Leaving {
        excess,
        holding: holding(ctx, row),
    };
    owe_shortfall(ctx, company, row, excess - leaving.sold());
    leave_book(&mut ctx.world, row);
    name_successor(ctx, company);
    leaving
}

/// The last member leaves a company that cannot close yet: what it owes stays there in coins and
/// lots. No debt passes and nothing is paid to it before the closure.
pub(crate) fn hand_over(ctx: &mut SimContext, company: i32, row: i32) -> Leaving {
    return_capital(ctx, company, row);
    let owed = holding(ctx, row) - entitlement(ctx, company, row);
    if owed > 0 {
        pay_in_kind(ctx, company, row, owed);
    }
    let holding = holding(ctx, row);
    leave_book(&mut ctx.world, row);
    Leaving { excess: 0, holding }
}

/// Whether the group takes in the leaver: a partnership wants no row that will owe more than it
/// has, which for a member of another one is C + K* below 0.
pub(crate) fn may_receive(ctx: &SimContext, (company, row): (i32, i32), group: i32) -> bool {
    if !is_partnership(&ctx.world, group) {
        return true;
    }
    if book(&ctx.world).accounts.contains_key(&row) {
        entitlement(ctx, company, row) >= 0
    } else {
        brings_something(ctx, row)
    }
}

fn book(world: &WorldState) -> &PartnershipBook {
    &world.get::<ContractTable>().partnership
}

/// The capital in coins above the row's own.
pub(crate) fn return_capital(ctx: &mut SimContext, company: i32, row: i32) {
    let nodes = ctx.services.get::<NodeTable>();
    let assets = &row_assets(&ctx.world, nodes, &[], row);
    let account = &book(&ctx.world).accounts[&row];
    let own = RowFigures { account, assets }.own_left();
    let spare = (assets.coins - own).clamp(0, account.capital);
    Desk::open(ctx, |desk| {
        desk.collect(company, row, spare, Purpose::CapitalReturn)
    });
}

/// C + K*: the partner's part of the equity and what is left of its own capital.
fn entitlement(ctx: &SimContext, company: i32, row: i32) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    let assets = &row_assets(&ctx.world, nodes, &[], row);
    let book = book(&ctx.world);
    let account = &book.accounts[&row];
    let own = RowFigures { account, assets }.own_left();
    let partners = book.partners(company);
    let Some(at) = partners.iter().position(|&partner| partner == row) else {
        return own;
    };
    let stakes: Vec<_> = partners.iter().map(|row| &book.stakes[row]).collect();
    let mut figures = company_figures(&ctx.world, nodes, &[], company);
    figures.capital_debts -= uncovered(ctx, company);
    let part = figures.parts(&stakes)[at];
    own + convert(&ctx.world, part, stakes[at].currency, account.currency)
}

/// h: what the row holds.
fn holding(ctx: &SimContext, row: i32) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    let assets = &row_assets(&ctx.world, nodes, &[], row);
    let account = &book(&ctx.world).accounts[&row];
    RowFigures { account, assets }.holding()
}

pub(crate) fn convert(world: &WorldState, coins: i64, from: i32, to: i32) -> i64 {
    let rates = world.get::<CurrencyState>();
    rates.convert(coins, from as usize, to as usize)
}

/// The company pays the leaver from payable coins and owes it the rest.
fn pay_part(ctx: &mut SimContext, company: i32, row: i32, due: i64) {
    let paid = Desk::open(ctx, |desk| {
        let payable = company_coins(desk.world, desk.services, company).payable;
        let pair = (desk.company_currency(company), desk.row_currency(row));
        let coins = due.min(desk.reach(payable, pair.0, pair.1));
        desk.hand_out(company, row, coins, Purpose::Payout)
    });
    owe_capital(ctx, company, row, due - paid);
}

/// The leaver pays in coins and goods; then what the company owes it is set off. Returns what it
/// still owes.
fn pay_company(ctx: &mut SimContext, company: i32, row: i32, owed: i64) -> i64 {
    let owed = pay_in_kind(ctx, company, row, owed);
    owed - set_off(&mut ctx.world, company, row, owed)
}

/// Coins first, then goods. Returns what the leaver still owes.
fn pay_in_kind(ctx: &mut SimContext, company: i32, row: i32, mut owed: i64) -> i64 {
    draw(&mut ctx.world, row, owed);
    owed -= Desk::open(ctx, |desk| {
        let coins = owed.min(desk.coins(row));
        desk.collect(company, row, coins, Purpose::CapitalReturn)
    });
    owed - give_lots(ctx, company, row, owed)
}

/// Free shelf goods at the lower of cost and market, by whole units. None while the row has a bank
/// loan, whose collateral they are. Goods aboard stay with the row.
fn give_lots(ctx: &mut SimContext, company: i32, row: i32, owed: i64) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    if owed <= 0 || merchant_loan(&ctx.world, nodes, row).is_some() {
        return 0;
    }
    MarketStore::index_shelf_owners(ctx);
    let owner = Account::Merchant(row);
    let cells = MarketStore::shelf_cells(ctx, owner);
    let markets = ctx.world.get::<MarketStore>();
    let reader = AssetReader::without_goods(&ctx.world, ctx.services.get::<NodeTable>());
    let (mut left, mut chosen) = (owed, vec![]);
    for (cell, lot) in markets.free_lots(owner, cells.as_ref()) {
        let worth = |units| {
            let lot = lot.allocate(units);
            let good = Good {
                good: markets.cell_good[cell],
                units,
                basis: lot.basis,
                currency: lot.basis_currency,
            };
            reader.lower_value(row, company, &good)
        };
        let whole = worth(lot.units);
        if whole == 0 {
            continue;
        }
        let units = i128::from(left) * i128::from(lot.units) / i128::from(whole);
        let units = units.min(i128::from(lot.units)) as i32;
        if units > 0 {
            left -= worth(units);
            chosen.push((cell, lot.sequence, units));
        }
    }
    MarketStore::move_titled(ctx, owner, Account::Group(company), &chosen);
    owed - left
}

/// A capital debt of the company to the leaver ends as far as the leaver owes.
fn set_off(world: &mut WorldState, company: i32, row: i32, owed: i64) -> i64 {
    let parties = (Account::Group(company), Account::Merchant(row));
    let currency = book(world).accounts[&row].currency;
    let mut debts = std::mem::take(&mut book_mut(world).capital_debts);
    let mut reach = Reach::of(owed, currency);
    for debt in &mut debts {
        if (debt.debtor, debt.creditor) == parties {
            debt.outstanding -= reach.cover(world, (debt.outstanding, debt.currency));
        }
    }
    debts.retain(|debt| debt.outstanding > 0);
    book_mut(world).capital_debts = debts;
    owed - reach.left()
}

fn book_mut(world: &mut WorldState) -> &mut PartnershipBook {
    &mut world.get_mut::<ContractTable>().partnership
}

/// How much of the company's debts someone takes over: an amount in a currency of its own, or all.
pub(crate) struct Reach {
    left: Option<i64>,
    currency: i32,
}

impl Reach {
    fn of(amount: i64, currency: i32) -> Self {
        Self {
            left: Some(amount),
            currency,
        }
    }

    pub(crate) fn all() -> Self {
        Self {
            left: None,
            currency: 0,
        }
    }

    /// The part of an open debt that is covered, in the debt's currency.
    fn cover(&mut self, world: &WorldState, (open, owed_in): (i64, i32)) -> i64 {
        let Some(left) = &mut self.left else {
            return open;
        };
        let taken = open.min(convert(world, *left, self.currency, owed_in));
        *left -= convert(world, taken, owed_in, self.currency).min(*left);
        taken
    }

    fn left(&self) -> i64 {
        self.left.unwrap_or(0)
    }
}

/// A debt of the company in the detached lists of a takeover.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Claim {
    Debt(usize),
    Custody(usize),
}

/// The leaving partner becomes the debtor of the company's debts, by rank and age, then of its
/// capital debts. Each keeps its creditor, currency, week and row. Returns the amount taken.
pub(crate) fn take_over_debts(ctx: &mut SimContext, company: i32, row: i32, amount: i64) -> i64 {
    if amount <= 0 {
        return 0;
    }
    let world = &mut ctx.world;
    let mut reach = Reach::of(amount, book(world).accounts[&row].currency);
    let ranked = detach_ranked(world, company, &mut reach);
    attach_debts(world.get_mut(), ranked, Account::Merchant(row));
    take_capital(world, company, row, &mut reach);
    amount - reach.left()
}

/// Takes debts off the company by rank and age, as far as `reach` goes; a toll with its dispatch.
/// They still name the company as debtor.
pub(crate) fn detach_ranked(
    world: &mut WorldState,
    company: i32,
    reach: &mut Reach,
) -> Vec<LinkedDebt> {
    let debtor = Account::Group(company);
    let table = world.get_mut::<ContractTable>();
    let mut claims = std::mem::take(&mut table.custody.claims);
    let (mut debts, links) = take_tolls(table);
    let ordinary = debts.len() - links.len();
    let of = |debt: &Debt, claim| (rank_of(debt.kind), debt.accrual_turn, debt.creditor, claim);
    let owed = |debt: &Debt| debt.debtor == debtor;
    let open = debts.iter().enumerate().filter(|(_, debt)| owed(debt));
    let open = open.map(|(at, debt)| of(debt, Claim::Debt(at)));
    let held = claims.iter().enumerate();
    let held = held.filter(|(_, claim)| owed(&claim.debt) && claim.remaining() > 0);
    let held = held.map(|(at, claim)| of(&claim.debt, Claim::Custody(at)));
    let mut order: Vec<_> = open.chain(held).collect();
    order.sort();
    let mut detached = vec![];
    for (.., claim) in order {
        let (debt, link) = match claim {
            Claim::Debt(at) => {
                let link = at.checked_sub(ordinary).map(|at| links[at]);
                (debts[at].clone(), link)
            }
            Claim::Custody(at) => (claims[at].open_debt(), None),
        };
        let taken = reach.cover(world, (debt.outstanding, debt.currency));
        if taken == 0 {
            continue;
        }
        match claim {
            Claim::Debt(at) => {
                if link.is_none() {
                    pass_company_tax_allotment(world, &debt, taken);
                }
                debts[at].outstanding -= taken;
            }
            Claim::Custody(at) => claims[at].passed += taken,
        }
        let part = Debt {
            outstanding: taken,
            ..debt
        };
        detached.push((part, link));
    }
    let tolls = debts.split_off(ordinary);
    debts.retain(|debt| debt.outstanding > 0);
    let table = world.get_mut::<ContractTable>();
    table.intermediation.debts = debts;
    table.custody.claims = claims;
    restore_linked_tolls(table, tolls, links);
    // For a row that stays, the company has paid what names it.
    for (debt, _) in &detached {
        tagged_debt_paid(world, debt, debt.outstanding);
    }
    detached
}

/// A successor takes no capital debt older than itself.
fn take_capital(world: &mut WorldState, company: i32, row: i32, reach: &mut Reach) {
    let (debtor, heir) = (Account::Group(company), Account::Merchant(row));
    let turn = world.get::<crate::SimClock>().turn;
    let mut debts = std::mem::take(&mut book_mut(world).capital_debts);
    let own = |debt: &CapitalDebt| {
        debt.debtor == debtor && debt.creditor != heir && !debt.before_successor
    };
    let open = debts.iter().enumerate().filter(|(_, debt)| own(debt));
    let mut order: Vec<_> = open.map(|(at, debt)| (debt.due_since(), at)).collect();
    order.sort_unstable();
    for (_, at) in order {
        let debt = &mut debts[at];
        let taken = reach.cover(world, (debt.outstanding, debt.currency));
        if taken == 0 {
            continue;
        }
        debt.outstanding -= taken;
        let passed = CapitalDebt {
            debtor: heir,
            taken_over: Some(turn),
            outstanding: taken,
            ..debt.clone()
        };
        debts.push(passed);
    }
    debts.retain(|debt| debt.outstanding > 0);
    book_mut(world).capital_debts = debts;
}

/// What the company could not pay a leaver, in the row's currency.
pub(crate) fn owe_capital(ctx: &mut SimContext, company: i32, row: i32, amount: i64) {
    let parties = (Account::Group(company), Account::Merchant(row));
    add_capital_debt(ctx, (company, row), parties, amount);
}

/// What a leaver owes beyond what it holds, in its currency (F15).
pub(crate) fn owe_shortfall(ctx: &mut SimContext, company: i32, row: i32, amount: i64) {
    let parties = (Account::Merchant(row), Account::Group(company));
    add_capital_debt(ctx, (company, row), parties, amount);
}

/// The debt is kept in the currency of the company.
fn add_capital_debt(
    ctx: &mut SimContext,
    (company, row): (i32, i32),
    (debtor, creditor): (Account, Account),
    amount: i64,
) {
    let made = ctx.turn();
    let (outstanding, currency) = Desk::open(ctx, |desk| {
        let pair = (desk.row_currency(row), desk.company_currency(company));
        (desk.convert(amount, pair.0, pair.1), pair.1)
    });
    if outstanding > 0 {
        book_mut(&mut ctx.world).capital_debts.push(CapitalDebt {
            debtor,
            creditor,
            currency,
            made,
            taken_over: None,
            before_successor: false,
            outstanding,
        });
    }
}

#[cfg(test)]
#[path = "leaving_tests.rs"]
pub(crate) mod tests;
