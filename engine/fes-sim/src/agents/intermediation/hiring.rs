//! Weekly group payroll, including claims retained after a row leaves employment.
mod employer_rows;
pub mod lifecycle;
mod scans;
pub(in crate::agents::intermediation) mod valuation;
use super::arrears::owed_on_own_account;
use super::partnership::call::{
    call_holders, call_members, callable, has_accounts, pay_from_holders, Funding,
};
use super::partnership::purse::{move_coins, Purpose, WorldPurse};
use super::{carriage, custody, Debt, DebtKind, Dismissal, DismissalCause, SettlementStatus};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::{AgentTable, ContractTable, GroupTable, RequestBoard};
use crate::economy::settlement::exchange::{
    reach, source_to_cover, CurrencyPair, ExchangeBudget, ExchangePayment, FeePayer,
};
use crate::economy::CurrencyState;
use crate::probe::Counter;
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::{SimClock, SimContext};
pub(crate) use employer_rows::{payroll_rows, EmployerRows};
use fes_core::Fx;
use std::collections::BTreeMap;

/// The turn's shared conversion budget and the configured exchange fee fraction.
pub(crate) struct Conversion<'a> {
    pub(crate) budget: &'a mut ExchangeBudget,
    pub(crate) fee_rate: Fx,
}

impl Conversion<'_> {
    /// What `coins` of the first currency pay in the second when the payer bears the fee.
    pub(crate) fn reach(&self, world: &WorldState, coins: i64, (from, to): (i32, i32)) -> i64 {
        if from == to {
            return coins;
        }
        let rates = world.get::<CurrencyState>();
        reach(coins, rates.rate(from as usize, to as usize), self.fee_rate)
    }

    /// The coins that buy `due` of the pair's second currency, as far as the budget goes.
    fn principal(&self, pair: CurrencyPair, rate: Fx, due: i64) -> i64 {
        source_to_cover(due, rate).min(self.budget.source_limit(pair, rate))
    }

    fn with_fee(&self, principal: i64) -> i64 {
        principal.saturating_add(self.fee_rate.mul_int(principal))
    }

    /// What `pay_from_unit` asks of a payer with coins of `from` for `dues`, each a currency and
    /// its coins, one after the other. Nothing moves.
    pub(crate) fn cost(
        &self,
        world: &WorldState,
        from: i32,
        dues: impl IntoIterator<Item = (i32, i64)>,
    ) -> i64 {
        let rates = world.get::<CurrencyState>();
        let mut budget = self.budget.clone();
        let later = Conversion {
            budget: &mut budget,
            fee_rate: self.fee_rate,
        };
        dues.into_iter().fold(0, |sum: i64, (to, due)| {
            if to == from {
                return sum.saturating_add(due);
            }
            let (pair, rate) = ((from, to), rates.rate(from as usize, to as usize));
            let principal = later.principal(pair, rate, due);
            later.budget.use_capacity(pair, rate.mul_int(principal));
            sum.saturating_add(later.with_fee(principal))
        })
    }
}

/// Explicit employment takes priority over the row's owning trading group.
pub(crate) fn payroll_employer(world: &WorldState, row: i32) -> Option<i32> {
    let agents = world.get::<AgentTable>();
    if *agents.owner.get(row as usize)? != OWNER_NPC {
        return None;
    }
    let state = &world.get::<ContractTable>().intermediation;
    if let Some(employment) = state.employment.get(&row) {
        return Some(employment.employer);
    }
    let group = *agents.group.get(row as usize)?;
    let kind = *world.get::<GroupTable>().kind.get(group as usize)?;
    matches!(kind, KIND_TRADING_COMPANY | KIND_CARRIER).then_some(group)
}

/// Check live client work and mandatory exits before the scheduler takes a vehicle.
pub(crate) fn row_ready_for_relocation(ctx: &SimContext, row: i32) -> bool {
    let world = &ctx.world;
    let table = world.get::<ContractTable>();
    world
        .get::<AgentTable>()
        .destination
        .get(row as usize)
        .is_some_and(|&destination| destination < 0)
        && world.get::<RequestBoard>().lot_of(row).is_none()
        && !table.custody.pending_rows.contains_key(&row)
        && !table
            .dismissals
            .get(&row)
            .and_then(|dismissal| dismissal.trigger)
            .is_some_and(|turn| turn < ctx.turn())
        && !custody::company_estate_blocked(ctx, row)
}

/// Make up a same-currency group cash shortfall for ordinary payroll or tax payments.
pub fn fund_group_cash(
    world: &mut WorldState,
    nodes: &NodeTable,
    group: i32,
    currency: i32,
    due: i64,
) -> i64 {
    fund_group_cash_from(world, nodes, Funding::ROWS, (group, currency, due))
}

/// With the pass's row index only the group's own rows are visited, in the same order. A company
/// with working accounts calls its members instead.
pub(super) fn fund_group_cash_from(
    world: &mut WorldState,
    nodes: &NodeTable,
    funding: Funding,
    (group, currency, due): (i32, i32, i64),
) -> i64 {
    let groups = world.get::<GroupTable>();
    world.probe().count(Counter::FundGroupCashCalls, 1);
    if node_currency(nodes, groups.node[group as usize]) != currency || due <= 0 {
        world.probe().count(Counter::FundGroupCashEarlyExits, 1);
        return 0;
    }
    let mut available = groups.cash[group as usize].max(0).min(due);
    let Funding::Rows { index: rows, .. } = funding else {
        return available;
    };
    if available < due && has_accounts(world, group) {
        let purse = &mut WorldPurse { world };
        return call_members(purse, nodes, funding, (group, currency), due);
    }
    world.probe().count(Counter::FundGroupCashScan, 1);
    let listed = rows.map(|rows| rows.of(world, group));
    let count = listed.map_or_else(|| world.get::<AgentTable>().count(), <[i32]>::len);
    let (mut visited, mut matched) = (0u64, 0u64);
    for at in 0..count {
        if available == due {
            break;
        }
        visited += 1;
        let row = match listed {
            Some(listed) => listed[at],
            None if payroll_employer(world, at as i32) == Some(group) => at as i32,
            None => continue,
        };
        matched += 1;
        let agents = world.get::<AgentTable>();
        if node_currency(nodes, agents.home[row as usize]) != currency {
            continue;
        }
        let purse = &mut WorldPurse { world };
        available += move_coins(purse, group, row, due - available, Purpose::CapitalReturn);
    }
    let probe = world.probe();
    let outcome = match visited {
        0 if listed.is_none() || available == due => Some(Counter::FundGroupCashEarlyExits),
        n if n == count as u64 => Some(Counter::FundGroupCashCompleteScans),
        _ => None,
    };
    outcome.into_iter().for_each(|c| probe.count(c, 1));
    probe.count(Counter::FundGroupCashRows, visited);
    probe.count(Counter::FundGroupCashMatched, matched);
    available
}

/// Pay up to the debt's outstanding coins in its currency from the debtor's tax unit (line 280):
/// a group's cash, then its eligible rows in the group's currency; a row pays only from its own
/// cash. A debt in another currency is converted through the shared budget; the debtor pays the
/// fee.
pub(crate) fn pay_from_unit(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: Option<&mut Conversion>,
    debt: &Debt,
    kind: TransferKind,
) -> i64 {
    pay_from_unit_with(world, nodes, conversion, debt, kind, Funding::ROWS)
}

/// `pay_from_unit` inside a payment pass, or from the group's own coins only.
pub(crate) fn pay_from_unit_with(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: Option<&mut Conversion>,
    debt: &Debt,
    kind: TransferKind,
    funding: Funding,
) -> i64 {
    let (debtor, payee, currency, due) =
        (debt.debtor, debt.creditor, debt.currency, debt.outstanding);
    let from = match debtor {
        Account::Group(group) => match world.get::<GroupTable>().node.get(group as usize) {
            Some(&node) => node_currency(nodes, node),
            None => return 0,
        },
        Account::Merchant(row) => match world.get::<AgentTable>().home.get(row as usize) {
            Some(&home) => node_currency(nodes, home),
            None => return 0,
        },
        Account::Facility(id) => match world
            .get::<crate::agents::FacilityTable>()
            .node
            .get(id as usize)
        {
            Some(&node) => node_currency(nodes, node),
            None => return 0,
        },
        Account::Households(node) if (node as usize) < nodes.count() => node_currency(nodes, node),
        Account::Player(currency) if (0..nodes.continent_count()).contains(&currency) => currency,
        _ => return 0,
    };
    if due <= 0 {
        return 0;
    }
    if from == currency {
        let available = match debtor {
            Account::Group(group) => {
                fund_group_cash_from(world, nodes, funding, (group, currency, due))
            }
            _ => due,
        };
        return transfer(world, debtor, payee, available, kind);
    }
    let Some(conversion) = conversion else {
        return 0;
    };
    let pair = (from, currency);
    let rate = world
        .get::<CurrencyState>()
        .rate(from as usize, currency as usize);
    let principal = conversion.principal(pair, rate, due);
    if principal <= 0 {
        return 0;
    }
    if let Account::Group(group) = debtor {
        let debit = conversion.with_fee(principal);
        fund_group_cash_from(world, nodes, funding, (group, from, debit));
    }
    let payment = ExchangePayment {
        pair,
        payer: debtor,
        payee: payee.canonical(world),
        amount: principal,
        destination_limit: due,
        rate,
        fee_rate: conversion.fee_rate,
        fee_payer: FeePayer::Payer,
        kind,
        turn: world.get::<SimClock>().turn,
    };
    conversion
        .budget
        .convert_and_pay(world, payment)
        .map_or(0, |fill| fill.destination)
}

/// What conversion leaves unpaid comes only from eligible rows already holding the wage currency;
/// the rest stays owed (line 286).
fn pay(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: Option<&mut Conversion>,
    debt: &Debt,
    funding: Funding,
) -> i64 {
    let (Account::Group(group), Account::Households(home)) = (debt.debtor, debt.creditor) else {
        return 0;
    };
    if node_currency(nodes, home) != debt.currency
        || node_currency(nodes, world.household_account_node(home)) != debt.currency
    {
        return 0;
    }
    let group_currency = node_currency(nodes, world.get::<GroupTable>().node[group as usize]);
    let kind = TransferKind::WeeklyWage;
    if group_currency == debt.currency || conversion.is_none() {
        return pay_from_unit_with(world, nodes, None, debt, kind, funding);
    }
    let converted = pay_from_unit_with(world, nodes, conversion, debt, kind, funding);
    let due = debt.outstanding - converted;
    converted + pay_from_holders(world, nodes, funding, (debt, due), kind)
}

fn pay_current_carriage_wage(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: Option<&mut Conversion>,
    (debt, carriages): (&Debt, &BTreeMap<i32, Vec<i32>>),
    funding: Funding,
) -> Option<i64> {
    let (Some(row), Account::Group(group)) = (debt.row, debt.debtor) else {
        return None;
    };
    let table = world.get::<ContractTable>();
    let carriages = carriages.get(&row);
    #[cfg(feature = "testing")]
    assert!(
        (table.carriage_progress.keys())
            .filter(|&id| table.detailed_carriage[id].row == row)
            .eq(carriages.into_iter().flatten()),
        "stale carriages of row {row}"
    );
    let carriages = carriages?;
    let detailed_travel = world.get::<AgentTable>().destination[row as usize] >= 0;
    let links: Vec<_> = carriages
        .iter()
        .filter(|&id| {
            let terms = &table.intermediation.carriage[id];
            terms.carrier == debt.debtor && terms.status != SettlementStatus::Closed
        })
        .filter_map(|&id| {
            let link = carriage::dispatch_evidence(id, &table.carriage_progress[&id])?;
            let traveling = table
                .aggregate_carriage
                .get(&id)
                .map_or(detailed_travel, |load| {
                    table
                        .intermediation
                        .shipments
                        .get(&link.1)
                        .is_some_and(|shipment| {
                            (shipment.dispatch_turn..shipment.arrival_turn)
                                .contains(&debt.accrual_turn)
                        })
                        || load
                            .replacement_ready
                            .is_some_and(|ready| debt.accrual_turn < ready)
                });
            traveling.then_some(link)
        })
        .collect();
    if links.is_empty() {
        return None;
    }
    Some(pay_linked_wage(
        world,
        nodes,
        conversion,
        debt,
        (row, group, funding),
        &links,
    ))
}

/// The wage of a row on a carriage passes through its hands, so its account shows only what it is
/// called for itself.
fn pay_linked_wage(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: Option<&mut Conversion>,
    debt: &Debt,
    (row, group, funding): (i32, i32, Funding),
    links: &[(i32, i32)],
) -> i64 {
    let first = world.journal.records().len();
    let worker = Account::Merchant(row);
    let grant = Debt {
        creditor: worker,
        ..debt.clone()
    };
    let funded = pay_from_unit_with(
        world,
        nodes,
        conversion,
        &grant,
        TransferKind::InternalFunding,
        funding,
    );
    let kind = TransferKind::WeeklyWage;
    let mut posted = transfer(world, worker, debt.creditor, funded, kind);
    let from = node_currency(nodes, world.get::<GroupTable>().node[group as usize]);
    if from != debt.currency {
        let due = debt.outstanding - funded;
        let extra = call_holders(world, nodes, funding, (debt, due), |world, payer, coins| {
            if payer == row {
                return coins;
            }
            let payer = Account::Merchant(payer);
            transfer(world, payer, worker, coins, TransferKind::InternalFunding)
        });
        posted += transfer(world, worker, debt.creditor, extra, kind);
    }
    let end = world.journal.records().len();
    world.journal.link_carriage(first..end, links);
    posted
}

/// Payroll without a conversion budget: wages in another currency stay owed.
#[cfg(test)]
pub(crate) fn pay_weekly_wages(world: &mut WorldState, nodes: &NodeTable, weekly_wage: i64) -> i64 {
    pay_weekly_wages_with(world, nodes, weekly_wage, None)
}

/// Accrue current obligations once per week and settle prior claims before new wages. With the
/// turn's budget, a group pays wages in another currency by conversion first.
#[cfg(test)]
pub(crate) fn pay_weekly_wages_with(
    world: &mut WorldState,
    nodes: &NodeTable,
    weekly_wage: i64,
    conversion: Option<&mut Conversion>,
) -> i64 {
    run_payroll(world, nodes, weekly_wage, conversion, None)
}

pub(crate) fn run_payroll(
    world: &mut WorldState,
    nodes: &NodeTable,
    weekly_wage: i64,
    mut conversion: Option<&mut Conversion>,
    dismissal_weeks: Option<i32>,
) -> i64 {
    let turn = world.get::<SimClock>().turn;
    if weekly_wage <= 0
        && !world
            .get::<ContractTable>()
            .intermediation
            .debts
            .iter()
            .any(|debt| debt.kind == DebtKind::Wage && debt.outstanding > 0)
    {
        return 0;
    }
    if world.get::<ContractTable>().intermediation.payroll_turn == Some(turn) {
        return 0;
    }
    world.get_mut::<ContractTable>().intermediation.payroll_turn = Some(turn);
    let mut debts = std::mem::take(&mut world.get_mut::<ContractTable>().intermediation.debts);
    let mut paid = 0;
    let mut missed = BTreeMap::new();
    let rows = EmployerRows::build(world);
    for index in wage_order(world, &debts) {
        let debt = &debts[index];
        let funding = Funding::indexed(&rows, &debts);
        let reserve_only = dismissal_weeks.is_some()
            && payable_without_reserve_limit(world, nodes, conversion.as_deref(), debt, funding);
        let payment = pay(world, nodes, conversion.as_deref_mut(), debt, funding);
        debts[index].outstanding -= payment;
        paid += payment;
        observe_missed(world, &debts[index], reserve_only, &mut missed);
    }
    if weekly_wage > 0 {
        let count = world.get::<AgentTable>().count();
        let table = world.get::<ContractTable>();
        let carriages =
            carriage::carriages_by_row(&table.carriage_progress, &table.detailed_carriage);
        for row in 0..count {
            let Some(group) = payroll_employer(world, row as i32) else {
                continue;
            };
            let home = world.get::<AgentTable>().home[row];
            let mut debt = Debt {
                debtor: Account::Group(group),
                creditor: Account::Households(home),
                currency: node_currency(nodes, home),
                kind: DebtKind::Wage,
                accrual_turn: turn,
                row: Some(row as i32),
                outstanding: weekly_wage,
            };
            let funding = Funding::indexed(&rows, &debts);
            let budget = conversion.as_deref();
            let reserve_only = dismissal_weeks.is_some()
                && payable_without_reserve_limit(world, nodes, budget, &debt, funding);
            let budget = conversion.as_deref_mut();
            let payment =
                pay_current_carriage_wage(world, nodes, budget, (&debt, &carriages), funding)
                    .unwrap_or_else(|| {
                        pay(world, nodes, conversion.as_deref_mut(), &debt, funding)
                    });
            paid += payment;
            debt.outstanding -= payment;
            if debt.outstanding > 0 {
                observe_missed(world, &debt, reserve_only, &mut missed);
                let payee = debt.creditor.canonical(world);
                world.journal.accrue(Accrual {
                    week: turn,
                    payer: debt.debtor,
                    payee,
                    amount: debt.outstanding,
                    kind: TransferKind::WeeklyWage,
                });
                debts.push(debt);
            }
        }
    }
    debts.retain(|debt| debt.outstanding > 0);
    world.get_mut::<ContractTable>().intermediation.debts = debts;
    if let Some(threshold) = dismissal_weeks {
        update_dismissals(world, turn, threshold, missed);
    }
    paid
}

/// The open wages by debtor, then the oldest first.
fn wage_order(world: &WorldState, debts: &[Debt]) -> Vec<usize> {
    let mut order: Vec<_> = debts
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            d.kind == DebtKind::Wage && d.outstanding > 0 && !owed_on_own_account(world, d)
        })
        .map(|(i, d)| (d.debtor, d.accrual_turn, d.row, i))
        .collect();
    order.sort();
    order.into_iter().map(|(_, _, _, index)| index).collect()
}

/// All coins of a group and its rows in its currency, and of its rows in the other.
fn rows_cash(
    world: &WorldState,
    nodes: &NodeTable,
    group: i32,
    (currency, other): (i32, i32),
) -> (i64, i64) {
    let probe = world.probe();
    let groups = world.get::<GroupTable>();
    let agents = world.get::<AgentTable>();
    let mut source_cash = groups.cash[group as usize].max(0);
    let mut local_cash = 0i64;
    let mut matched = 0u64;
    for row in 0..agents.count() {
        if payroll_employer(world, row as i32) != Some(group) {
            continue;
        }
        matched += 1;
        let current = node_currency(nodes, agents.home[row]);
        if current == currency {
            source_cash = source_cash.saturating_add(agents.cash[row].max(0));
        } else if current == other {
            local_cash = local_cash.saturating_add(agents.cash[row].max(0));
        }
    }
    probe.count(Counter::PayableFullScans, 1);
    probe.count(Counter::PayableRows, agents.count() as u64);
    probe.count(Counter::PayableMatched, matched);
    (source_cash, local_cash)
}

fn payable_without_reserve_limit(
    world: &WorldState,
    nodes: &NodeTable,
    conversion: Option<&Conversion>,
    debt: &Debt,
    funding: Funding,
) -> bool {
    let probe = world.probe();
    probe.count(Counter::PayableCalls, 1);
    let (Some(conversion), Account::Group(group), Account::Households(node)) =
        (conversion, debt.debtor, debt.creditor)
    else {
        probe.count(Counter::PayableEarlyExits, 1);
        return false;
    };
    probe.count(Counter::PayableWithoutReserveScan, 1);
    let groups = world.get::<GroupTable>();
    let currency = node_currency(nodes, groups.node[group as usize]);
    let pair = (currency, debt.currency);
    if currency == debt.currency
        || node_currency(nodes, world.household_account_node(node)) != debt.currency
    {
        probe.count(Counter::PayableEarlyExits, 1);
        return false;
    }
    let rate = world
        .get::<CurrencyState>()
        .rate(currency as usize, debt.currency as usize);
    let (source_cash, local_cash) = if has_accounts(world, group) {
        let of = |currency| callable(world, nodes, funding, (group, currency));
        (of(currency), of(debt.currency))
    } else {
        rows_cash(world, nodes, group, pair)
    };
    let due = debt.outstanding.saturating_sub(local_cash);
    let principal = source_to_cover(due, rate);
    due > 0
        && rate > Fx::ZERO
        && principal > conversion.budget.source_limit(pair, rate)
        && conversion.with_fee(principal) <= source_cash
}

fn observe_missed(
    world: &WorldState,
    debt: &Debt,
    reserve_only: bool,
    missed: &mut BTreeMap<i32, (i32, bool)>,
) {
    if debt.outstanding > 0 {
        if let (Some(row), Account::Group(group)) = (debt.row, debt.debtor) {
            if payroll_employer(world, row) == Some(group) {
                missed
                    .entry(row)
                    .and_modify(|(_, blocked)| *blocked &= reserve_only)
                    .or_insert((group, reserve_only));
            }
        }
    }
}

fn update_dismissals(
    world: &mut WorldState,
    turn: i32,
    threshold: i32,
    missed: BTreeMap<i32, (i32, bool)>,
) {
    let dismissals = &mut world.get_mut::<ContractTable>().dismissals;
    dismissals.retain(|row, state| {
        if missed.contains_key(row) {
            return true;
        }
        if state.trigger.is_some() {
            state.weeks = 0;
            state.reserve_only_weeks = 0;
            state.last_week = turn;
            return true;
        }
        false
    });
    for (row, (employer, reserve_only)) in missed {
        let initial = Dismissal {
            cause: DismissalCause::Wage,
            employer,
            weeks: 0,
            last_week: turn - 1,
            reserve_only_weeks: 0,
            trigger: None,
            pending: false,
        };
        let state = dismissals.entry(row).or_insert_with(|| initial.clone());
        if state.employer != employer {
            *state = initial;
        } else if state.last_week + 1 != turn {
            // A mark stays through a gap; only the count starts again.
            (state.weeks, state.reserve_only_weeks) = (0, 0);
        }
        state.weeks = state.weeks.saturating_add(1);
        state.reserve_only_weeks += i32::from(reserve_only);
        state.last_week = turn;
        if state.weeks > threshold {
            state.trigger.get_or_insert(turn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::partnership::{marks::mark, rig::Firm};
    use super::super::Employment;
    use super::*;
    use crate::agents::groups::KIND_COMPANY;
    use crate::economy::HouseholdCash;
    use fes_core::{testing::flat_free_data_dir, WorldLevel};
    use fes_data::{FileDataSource, MapDef, SimulationConfig};

    pub(super) fn rig(kind: u8, cash: i64, row_cash: &[i64]) -> (WorldState, NodeTable, i32) {
        let source = FileDataSource::new(flat_free_data_dir());
        let nodes = crate::world::build_nodes(
            &MapDef::load(&source).unwrap(),
            &SimulationConfig::defaults(),
        )
        .unwrap();
        let home = nodes.level_start(WorldLevel::City);
        let mut groups = GroupTable::default();
        groups.add(kind, home, -1, cash, false);
        let rows = row_cash.len();
        let agents = AgentTable {
            owner: vec![OWNER_NPC; rows],
            home: vec![home; rows],
            node: vec![home; rows],
            group: vec![0; rows],
            cash: row_cash.to_vec(),
            ..Default::default()
        };
        let mut world = WorldState::new();
        world.add(SimClock::default()).unwrap();
        world.add(groups).unwrap();
        world.add(agents).unwrap();
        world.add(ContractTable::default()).unwrap();
        world.add(HouseholdCash::new(nodes.count(), 0)).unwrap();
        (world, nodes, home)
    }

    #[test]
    fn dues_in_one_foreign_currency_cost_no_more_than_its_reserve_pays() {
        let mut world = WorldState::new();
        world.add(CurrencyState::new(2)).unwrap();
        let budget = &mut ExchangeBudget::new(&[0, 10]);
        let conversion = Conversion {
            budget,
            fee_rate: Fx::ZERO,
        };
        assert_eq!(conversion.cost(&world, 0, [(1, 8), (1, 8), (0, 3)]), 13);
        assert_eq!(conversion.budget.available((0, 1)), 10);
    }

    #[test]
    fn facility_payroll_uses_only_hired_rows_and_accrues_once() {
        let (mut world, nodes, home) = rig(KIND_COMPANY, 4, &[100, 3]);
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                1,
                Employment {
                    employer: 0,
                    pre_hire_group: None,
                },
            );
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 7);
        assert_eq!(world.get::<AgentTable>().cash, [100, 0]);
        assert_eq!(world.get::<HouseholdCash>().cash[home as usize], 7);
        assert_eq!(
            world.get::<ContractTable>().intermediation.debts[0].outstanding,
            3
        );
        assert_eq!(world.journal.accruals()[0].amount, 3);
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 0);
        assert_eq!(world.get::<ContractTable>().intermediation.debts.len(), 1);
    }

    #[test]
    fn dismissed_claim_is_paid_before_idle_rows_current_wage() {
        let (mut world, nodes, home) = rig(KIND_COMPANY, 4, &[0, 0]);
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        state.employment.insert(
            1,
            Employment {
                employer: 0,
                pre_hire_group: None,
            },
        );
        state.debts.push(Debt {
            debtor: Account::Group(0),
            creditor: Account::Households(home),
            currency: node_currency(&nodes, home),
            kind: DebtKind::Wage,
            accrual_turn: -1,
            row: Some(0),
            outstanding: 3,
        });
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 4);
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(debts.len(), 1);
        assert_eq!((debts[0].row, debts[0].outstanding), (Some(1), 9));
        assert_eq!(world.get::<HouseholdCash>().cash[home as usize], 4);
        assert_eq!(
            world
                .journal
                .accruals()
                .iter()
                .map(|a| a.amount)
                .sum::<i64>(),
            9
        );
    }

    #[test]
    fn member_funding_uses_stable_row_order_and_preserves_wage_identity() {
        let (mut world, nodes, home) = rig(KIND_TRADING_COMPANY, 4, &[3, 5]);
        let debt = Debt {
            debtor: Account::Group(0),
            creditor: Account::Households(home),
            currency: node_currency(&nodes, home),
            kind: DebtKind::Wage,
            accrual_turn: 0,
            row: Some(0),
            outstanding: 10,
        };
        let rows = EmployerRows::build(&world);
        let funding = Funding::indexed(&rows, &[]);
        assert_eq!(pay(&mut world, &nodes, None, &debt, funding), 10);
        assert_eq!(world.get::<AgentTable>().cash, [0, 2]);
        let funding: Vec<_> = world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::InternalFunding)
            .map(|record| (record.payer, record.amount))
            .collect();
        assert_eq!(
            funding,
            [(Account::Merchant(0), 3), (Account::Merchant(1), 3)]
        );
        assert!(world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::WeeklyWage)
            .all(|record| (record.payer, record.payee)
                == (Account::Group(0), Account::Households(home))));
    }

    #[test]
    fn arrears_use_accrual_turn_then_row_even_without_active_payroll() {
        let (mut world, nodes, home) = rig(KIND_COMPANY, 4, &[0, 0, 0]);
        let debts = &mut world.get_mut::<ContractTable>().intermediation.debts;
        for (turn, row) in [(1, 0), (0, 2), (0, 1)] {
            debts.push(Debt {
                debtor: Account::Group(0),
                creditor: Account::Households(home),
                currency: node_currency(&nodes, home),
                kind: DebtKind::Wage,
                accrual_turn: turn,
                row: Some(row),
                outstanding: 3,
            });
        }
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 0), 4);
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(
            debts
                .iter()
                .map(|debt| debt.outstanding)
                .collect::<Vec<_>>(),
            [3, 2]
        );
        assert_eq!(world.get::<HouseholdCash>().cash[home as usize], 4);
        assert!(world.journal.accruals().is_empty());
    }

    #[test]
    fn foreign_home_accrues_once_and_retains_its_original_currency() {
        let (mut world, mut nodes, home) = rig(KIND_COMPANY, 100, &[100]);
        let foreign = (home + 1) as usize;
        nodes.continent[foreign] = nodes.continent[home as usize] + 1;
        world.get_mut::<AgentTable>().home[0] = foreign as i32;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                0,
                Employment {
                    employer: 0,
                    pre_hire_group: None,
                },
            );
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 0);
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 10), 0);
        assert_eq!(world.get::<GroupTable>().cash[0], 100);
        assert_eq!(world.get::<AgentTable>().cash[0], 100);
        assert_eq!(world.journal.accruals().len(), 1);
        let state = &world.get::<ContractTable>().intermediation;
        assert_eq!(state.payroll_turn, Some(0));
        assert_eq!(state.debts.len(), 1);
        assert_eq!(state.debts[0].outstanding, 10);
        assert_eq!(state.debts[0].currency, nodes.continent[foreign]);
        assert_eq!(state.debts[0].creditor, Account::Households(foreign as i32));
        world.get_mut::<AgentTable>().home[0] = home;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .clear();
        world.get_mut::<SimClock>().turn = 1;
        assert_eq!(pay_weekly_wages(&mut world, &nodes, 0), 0);
        assert_eq!(
            world.get::<ContractTable>().intermediation.debts[0].currency,
            nodes.continent[foreign]
        );
        assert_eq!(world.journal.accruals().len(), 1);
    }

    #[test]
    fn reserve_blocked_payroll_falls_back_to_wage_currency_rows_and_keeps_the_rest_owed() {
        use crate::agents::BankState;
        use crate::economy::settlement::exchange::ExchangeBudget;
        let (mut world, mut nodes, home) = rig(KIND_COMPANY, 100, &[3, 5, 50]);
        let foreign = home + 1;
        let (domestic, abroad) = (
            nodes.continent[home as usize],
            nodes.continent[home as usize] + 1,
        );
        nodes.continent[foreign as usize] = abroad;
        world.get_mut::<AgentTable>().home = vec![foreign; 3];
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        for row in [0, 1] {
            state.employment.insert(
                row,
                Employment {
                    employer: 0,
                    pre_hire_group: None,
                },
            );
        }
        let currencies = abroad as usize + 1;
        world.add(CurrencyState::new(currencies)).unwrap();
        let mut banks = BankState::new(0, currencies);
        banks.international_reserve[abroad as usize] = 4;
        world.add(banks).unwrap();
        let mut budget = ExchangeBudget::new(&world.get::<BankState>().international_reserve);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };

        // Row 0's wage: 4 converted from group cash, then rows 0 and 1 in stable order. Row 1's
        // wage: the reserve is spent, row 1's last 2 coins pay, 8 stays owed. Row 2 is unhired.
        let paid = pay_weekly_wages_with(&mut world, &nodes, 10, Some(&mut conversion));
        assert_eq!(paid, 12);
        assert_eq!(world.get::<GroupTable>().cash[0], 96);
        assert_eq!(world.get::<AgentTable>().cash, [0, 0, 50]);
        assert_eq!(world.get::<HouseholdCash>().cash[foreign as usize], 12);
        let reserves = &world.get::<BankState>().international_reserve;
        assert_eq!(
            (reserves[domestic as usize], reserves[abroad as usize]),
            (4, 0)
        );
        let debts = &world.get::<ContractTable>().intermediation.debts;
        assert_eq!(
            debts
                .iter()
                .map(|debt| (debt.row, debt.currency, debt.outstanding))
                .collect::<Vec<_>>(),
            [(Some(1), abroad, 8)]
        );
        assert_eq!(world.journal.accruals().len(), 1);
        assert_eq!(world.journal.accruals()[0].amount, 8);
        let row_wages: Vec<_> = world
            .journal
            .records()
            .iter()
            .filter(|record| matches!(record.payer, Account::Merchant(_)))
            .map(|record| (record.payer, record.amount, record.kind))
            .collect();
        assert_eq!(
            row_wages,
            [
                (Account::Merchant(0), 3, TransferKind::WeeklyWage),
                (Account::Merchant(1), 3, TransferKind::WeeklyWage),
                (Account::Merchant(1), 2, TransferKind::WeeklyWage),
            ]
        );
        assert_eq!(world.journal.foreign_flows().len(), 1);
    }

    #[test]
    fn group_funded_conversion_pays_a_foreign_wage_and_the_group_bears_the_fee() {
        use crate::agents::BankState;
        use crate::economy::settlement::exchange::ExchangeBudget;
        let (mut world, mut nodes, home) = rig(KIND_TRADING_COMPANY, 6, &[20]);
        let foreign = home + 1;
        let (domestic, abroad) = (
            nodes.continent[home as usize],
            nodes.continent[home as usize] + 1,
        );
        nodes.continent[foreign as usize] = abroad;
        world.get_mut::<AgentTable>().home[0] = foreign;
        let currencies = abroad as usize + 1;
        let mut currency = CurrencyState::new(currencies);
        currency.exchange_rate[domestic as usize] = Fx::from_int(2);
        world.add(currency).unwrap();
        let mut banks = BankState::new(0, currencies);
        banks.international_reserve[abroad as usize] = 100;
        world.add(banks).unwrap();
        let mut budget = ExchangeBudget::new(&world.get::<BankState>().international_reserve);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::from_ratio(1, 5),
        };
        // 10 foreign coins cost 5 at home plus a fee of 1: group cash 6 covers it exactly.
        assert_eq!(
            pay_weekly_wages_with(&mut world, &nodes, 10, Some(&mut conversion)),
            10
        );
        assert_eq!(world.get::<GroupTable>().cash[0], 0);
        assert_eq!(world.get::<AgentTable>().cash[0], 20);
        assert_eq!(world.get::<HouseholdCash>().cash[foreign as usize], 10);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
        let fee: Vec<_> = world
            .journal
            .records()
            .iter()
            .filter(|record| record.kind == TransferKind::FxFee)
            .map(|record| (record.payer, record.amount))
            .collect();
        assert_eq!(fee, [(Account::Group(0), 1)]);
        assert_eq!(budget.available((domestic, abroad)), 90);
    }

    /// The wage of a row on a carriage passes through its hands: it gives the coins of the call,
    /// and no coin of the company is booked to it.
    #[test]
    fn a_wage_on_a_carriage_is_a_plain_call() {
        let firm = || {
            Firm::trading()
                .company_coins(20)
                .partner(150, 300, 100, 50)
                .partner(130, 100, 100, 30)
                .wages(280)
        };
        let state = |firm: &Firm| {
            let member = |row| {
                (
                    firm.cash(row),
                    firm.account(row).clone(),
                    firm.stake(row).clone(),
                )
            };
            (member(0), member(1), firm.company_cash())
        };
        let (mut plain, mut linked) = (firm(), firm());
        let debt = plain.table().intermediation.debts[0].clone();
        let (row, company) = (linked.rows[0], linked.company);
        let ctx = plain.ctx_mut();
        let nodes = ctx.services.get::<NodeTable>();
        assert_eq!(pay(&mut ctx.world, nodes, None, &debt, Funding::ROWS), 280);
        let ctx = linked.ctx_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let worker = (row, company, Funding::ROWS);
        let paid = pay_linked_wage(&mut ctx.world, nodes, None, &debt, worker, &[(1, 1)]);
        assert_eq!(paid, 280);
        assert_eq!(state(&linked), state(&plain));
    }

    #[test]
    fn a_missed_wage_after_a_gap_keeps_the_mark() {
        let mut firm = Firm::trading().hire(0, 0, 0);
        let (row, company) = (firm.rows[0], firm.company);
        let cause = DismissalCause::Stall;
        mark(firm.table_mut(), row, company, 10, cause);
        let missed = BTreeMap::from([(row, (company, false))]);
        update_dismissals(firm.world_mut(), 14, 3, missed);
        let state = &firm.table().dismissals[&row];
        assert_eq!((state.trigger, state.cause), (Some(10), cause));
        assert_eq!((state.weeks, state.last_week), (1, 14));
    }
}
