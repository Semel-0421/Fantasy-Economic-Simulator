//! What a merchant row owes itself: its age, its collection right after the row has acted, and
//! its write-off (merchant exits, design 6.1).
use super::estate::{is_estate, EstateClaim};
use super::liquidation::shares_of;
use super::{on_own_account, rank_of, PayRank};
use crate::agents::income_tax::pay_severance_tax_arrears;
use crate::agents::intermediation::arrears::{restore_linked_tolls, take_tolls};
use crate::agents::intermediation::creditor_payment::{pay_creditor, CreditorPayment};
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::partnership::call::Funding;
use crate::agents::intermediation::partnership::{assets::own_debts, CapitalDebt};
use crate::agents::intermediation::tax::pay_company_tax;
use crate::agents::intermediation::tax_books::purse_currency;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::merchants::coins_at_bank::top_up;
use crate::agents::{AgentTable, ContractTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::{Account, Accrual, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::{SimClock, SimContext};
use std::collections::BTreeMap;

/// Weeks since the oldest unpaid own debt of each row on its own account; 0 without one, and for
/// an employed row, which its debts cannot make bankrupt. A capital debt was not due before the
/// row took it over.
pub(crate) fn debt_ages(world: &WorldState) -> Vec<i32> {
    let mut ages = vec![0; world.get::<AgentTable>().count()];
    let Some(table) = world.try_get::<ContractTable>() else {
        return ages;
    };
    let turn = world.get::<SimClock>().turn;
    let mut note = |debtor, since: i32| {
        if let Some(row) = own_account_debtor(world, debtor) {
            let age = &mut ages[row as usize];
            *age = (turn - since).max(*age);
        }
    };
    let tolls = table.carriage_progress.values();
    let tolls = tolls.flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt));
    for debt in table.intermediation.debts.iter().chain(tolls) {
        note(debt.debtor, debt.accrual_turn);
    }
    for debt in &table.partnership.capital_debts {
        note(debt.debtor, debt.due_since());
    }
    ages
}

fn own_account_debtor(world: &WorldState, debtor: Account) -> Option<i32> {
    match debtor {
        Account::Merchant(row) if on_own_account(world, row) => Some(row),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn oldest_age(world: &WorldState, row: i32) -> i32 {
    debt_ages(world)[row as usize]
}

/// A claim on a row, in the detached lists of a collection.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Claim {
    Debt(usize),
    Capital(usize),
}

/// Whether the pass after the job serves the debt. The coins of a member serve its older debts
/// through the weekly passes; those know no kind that only a row on its own account has.
fn served_here(world: &WorldState, debt: &Debt) -> bool {
    let Account::Merchant(row) = debt.debtor else {
        return false;
    };
    let only_here = matches!(
        debt.kind,
        DebtKind::OwnUpkeep
            | DebtKind::OwnRouteFee
            | DebtKind::Shipper
            | DebtKind::Consignor
            | DebtKind::AdvanceRefund
    );
    only_here || on_own_account(world, row)
}

/// The rows pay their own debts, in row order: the oldest week first, at the same age by rank,
/// then by creditor.
pub(crate) fn collect_own_debts(ctx: &mut SimContext, budget: &mut ExchangeBudget) {
    let fee_rate = ctx.services.database.config.exchange_fee;
    let nodes = ctx.services.get::<NodeTable>();
    collect_from_rows(&mut ctx.world, nodes, &mut Conversion { budget, fee_rate });
}

/// Returns the principal discharged, in the obligations' currencies.
pub(crate) fn collect_from_rows(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
) -> i64 {
    collect_debts(world, nodes, conversion, served_here, |_| true)
}

/// Pays the debts the two tests choose, each row's oldest first.
fn collect_debts(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    serves: impl Fn(&WorldState, &Debt) -> bool,
    serves_capital: impl Fn(&CapitalDebt) -> bool,
) -> i64 {
    let mut discharged = 0;
    let table = world.get_mut::<ContractTable>();
    let mut capital = std::mem::take(&mut table.partnership.capital_debts);
    let (mut debts, links) = take_tolls(table);
    let ordinary = debts.len() - links.len();
    let own = debts.iter().enumerate();
    let own = own
        .filter(|(_, debt)| serves(world, debt))
        .map(|(at, debt)| {
            let order = (debt.accrual_turn, rank_of(debt.kind), debt.creditor);
            (debt.debtor, order, Claim::Debt(at))
        });
    let owed = capital.iter().enumerate();
    let owed = owed
        .filter(|(_, debt)| matches!(debt.debtor, Account::Merchant(_)) && serves_capital(debt))
        .map(|(at, debt)| {
            let order = (debt.due_since(), PayRank::Capital, debt.creditor);
            (debt.debtor, order, Claim::Capital(at))
        });
    let mut order: Vec<_> = own.chain(owed).collect();
    order.sort();
    for (_, _, claim) in order {
        match claim {
            Claim::Debt(at) => {
                let link = at.checked_sub(ordinary).map(|at| links[at]);
                let due = CreditorPayment::new(
                    world,
                    nodes,
                    debts[at].creditor,
                    (debts[at].outstanding, debts[at].currency),
                );
                fetch_coins(world, nodes, conversion, (debts[at].debtor, due));
                let first = world.journal.records().len();
                let paid = pay_own_debt(world, nodes, conversion, &debts[at], link.is_some());
                if let Some(link) = link {
                    let end = world.journal.records().len();
                    world.journal.link_carriage(first..end, &[link]);
                }
                debts[at].outstanding -= paid;
                discharged += paid;
            }
            Claim::Capital(at) => {
                let payment = capital_due(world, nodes, &capital[at]);
                fetch_coins(world, nodes, conversion, (capital[at].debtor, payment));
                let paid = pay_capital(world, nodes, conversion, (&capital[at], payment, i64::MAX));
                capital[at].outstanding -= paid;
                discharged += paid;
            }
        }
    }
    let tolls = debts.split_off(ordinary);
    debts.retain(|debt| debt.outstanding > 0);
    capital.retain(|debt| debt.outstanding > 0);
    let table = world.get_mut::<ContractTable>();
    table.intermediation.debts = debts;
    table.partnership.capital_debts = capital;
    restore_linked_tolls(table, tolls, links);
    discharged
}

/// A debtor away from a branch has its bank pay what its hands lack.
fn fetch_coins(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &Conversion,
    (debtor, due): (Account, CreditorPayment),
) {
    if let Some(from) = purse_currency(world, nodes, debtor) {
        let cost = due.cost_now(world, conversion, from);
        top_up(world, debtor, cost);
    }
}

fn pay_own_debt(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    debt: &Debt,
    linked_toll: bool,
) -> i64 {
    let kind = match debt.kind {
        DebtKind::SeveranceTax => {
            return pay_severance_tax_arrears(world, nodes, conversion, debt);
        }
        DebtKind::Tax | DebtKind::AnnualTax => {
            return pay_company_tax(world, nodes, conversion, debt, Funding::ROWS)
        }
        DebtKind::Wage => TransferKind::WeeklyWage,
        DebtKind::OwnUpkeep => TransferKind::Wage,
        DebtKind::EmployerUpkeep => TransferKind::Upkeep,
        DebtKind::OwnRouteFee | DebtKind::EmployerRouteFee => TransferKind::RouteFee,
        DebtKind::Toll if linked_toll => TransferKind::ShipperToll,
        DebtKind::Toll => TransferKind::RoadToll,
        DebtKind::Shipper => TransferKind::CarriageDamages,
        DebtKind::Consignor => TransferKind::AgencyPenalty,
        DebtKind::AdvanceRefund => TransferKind::Withdraw,
        DebtKind::Claim => TransferKind::Claim,
        DebtKind::Commission => TransferKind::AgencyCommission,
        DebtKind::SpinOff | DebtKind::TaxRefund => unreachable!("no merchant owes these"),
    };
    pay_creditor(world, nodes, conversion, (debt, kind))
}

/// The payment of a capital debt: capital into the company it is owed to, or equity returned to a
/// former partner or its estate.
pub(crate) fn capital_payment(world: &WorldState, owed: &CapitalDebt) -> (Debt, TransferKind) {
    let kind = match owed.creditor {
        Account::Group(group) if !is_estate(world, group) => TransferKind::InternalFunding,
        _ => TransferKind::PartnerDistribution,
    };
    let debt = Debt {
        debtor: owed.debtor,
        creditor: owed.creditor,
        currency: owed.currency,
        kind: DebtKind::SpinOff,
        accrual_turn: owed.made,
        row: None,
        outstanding: owed.outstanding,
    };
    (debt, kind)
}

/// Pays a capital debt with at most `limit` coins of the debtor and returns what it discharges. Coins for a former partner that works for
/// another company now are its own there.
pub(crate) fn pay_capital(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (owed, payment, limit): (&CapitalDebt, CreditorPayment, i64),
) -> i64 {
    let (_, kind) = capital_payment(world, owed);
    let paid = payment.pay(world, nodes, conversion, (owed.debtor, kind), limit);
    credit_capital(world, owed.creditor, paid.received);
    paid.discharged
}

pub(crate) fn credit_capital(world: &mut WorldState, creditor: Account, coins: i64) {
    if let Account::Merchant(row) = creditor {
        let accounts = &mut world.get_mut::<ContractTable>().partnership.accounts;
        if let Some(account) = accounts.get_mut(&row) {
            account.own += coins;
        }
    }
}

fn capital_due(world: &WorldState, nodes: &NodeTable, owed: &CapitalDebt) -> CreditorPayment {
    let coins = (owed.outstanding, owed.currency);
    CreditorPayment::new(world, nodes, owed.creditor, coins)
}

/// Pays what a bankrupt row owes itself at one rank: the oldest first, capital debts by what is
/// owed.
pub(super) fn pay_rank(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (row, rank): (i32, PayRank),
) {
    let debtor = Account::Merchant(row);
    if rank == PayRank::Capital {
        return pay_capital_debts(world, nodes, conversion, (row, |_: &CapitalDebt| true));
    }
    let of_rank = |_: &WorldState, debt: &Debt| debt.debtor == debtor && rank_of(debt.kind) == rank;
    collect_debts(world, nodes, conversion, of_rank, |_| false);
}

/// The capital debts of the row that `keep` accepts share its coins by what is owed.
pub(crate) fn pay_capital_debts(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    (row, keep): (i32, impl Fn(&CapitalDebt) -> bool),
) {
    let agents = world.get::<AgentTable>();
    let (cash, home) = (agents.cash[row as usize], agents.home[row as usize]);
    let from = node_currency(nodes, home);
    let owed = &world.get::<ContractTable>().partnership.capital_debts;
    let own = |debt: &CapitalDebt| debt.debtor == Account::Merchant(row) && keep(debt);
    let owed: Vec<_> = owed.iter().filter(|debt| own(debt)).cloned().collect();
    let due = owed.iter().map(|debt| capital_due(world, nodes, debt));
    let due: Vec<_> = due.collect();
    let costs = due.iter();
    let costs: Vec<i64> = costs
        .map(|payment| payment.cost(world, conversion.fee_rate, from))
        .collect();
    let shares = shares_of(cash.max(0), &costs);
    let mut paid = Vec::new();
    for ((debt, payment), share) in owed.iter().zip(due).zip(shares) {
        let share = (debt, payment, share);
        paid.push(pay_capital(world, nodes, conversion, share));
    }
    let owed = &mut world.get_mut::<ContractTable>().partnership.capital_debts;
    for (debt, paid) in owed.iter_mut().filter(|debt| own(debt)).zip(paid) {
        debt.outstanding -= paid;
    }
    owed.retain(|debt| debt.outstanding > 0);
}

/// What a bankrupt row still owes itself at one rank, in the order it is paid.
pub(super) fn open_claims(world: &WorldState, row: i32, rank: PayRank) -> Vec<EstateClaim> {
    let capital = &world.get::<ContractTable>().partnership.capital_debts;
    let capital = capital
        .iter()
        .filter(|debt| rank == PayRank::Capital && debt.debtor == Account::Merchant(row))
        .map(|debt| (debt.made, debt.creditor, (debt.outstanding, debt.currency)));
    let own = own_debts(world, &[], row)
        .filter(|debt| rank_of(debt.kind) == rank)
        .map(|debt| {
            let owed = (debt.outstanding, debt.currency);
            (debt.accrual_turn, debt.creditor, owed)
        });
    let mut open: Vec<_> = own.chain(capital).collect();
    open.sort();
    let open = open.into_iter();
    open.map(|(_, creditor, owed)| EstateClaim::new(rank, creditor, owed))
        .collect()
}

/// Ends every own debt of a bankrupt row, once by creditor and currency. No coin moves.
pub(crate) fn write_off_own_debts(world: &mut WorldState, row: i32) {
    let debtor = Account::Merchant(row);
    let mut lost = BTreeMap::<_, i64>::new();
    let book = &world.get::<ContractTable>().partnership;
    let capital = book.capital_debts.iter();
    let capital = capital
        .filter(|debt| debt.debtor == debtor)
        .map(|debt| (debt.creditor, debt.currency, debt.outstanding));
    let own = own_debts(world, &[], row);
    let own = own.map(|debt| (debt.creditor, debt.currency, debt.outstanding));
    for (creditor, currency, amount) in own.chain(capital) {
        *lost.entry((creditor, currency)).or_default() += amount;
    }
    if lost.is_empty() {
        return;
    }
    let table = world.get_mut::<ContractTable>();
    let state = &mut table.intermediation;
    state.debts.retain(|debt| debt.debtor != debtor);
    for progress in table.carriage_progress.values_mut() {
        let tolls = &mut progress.toll_arrears;
        tolls.retain(|arrear| arrear.debt.debtor != debtor);
    }
    let owed = &mut table.partnership.capital_debts;
    owed.retain(|debt| debt.debtor != debtor);
    let week = world.get::<SimClock>().turn;
    for ((payee, _), amount) in lost {
        world.journal.accrue(Accrual {
            week,
            payer: debtor,
            payee,
            amount,
            kind: TransferKind::WriteOff,
        });
    }
}

#[cfg(test)]
mod tests;
