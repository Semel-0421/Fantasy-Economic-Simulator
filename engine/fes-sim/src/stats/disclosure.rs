use super::aggregate::{NodeFlows, QuarterStats};
use super::TransferKind;
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::credit_system::BOND_PLAYER_HOLDER;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::production::job::bill_holder_facility;
use crate::agents::{
    AgentTable, BillTable, BondTable, ContractTable, FacilityTable, GroupTable, InputStore,
    NpcLoanTable, PlayerState, PurseState, ShareTable,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::CurrencyState;
use crate::world::NodeTable;
use crate::{SimContext, WorldState};

/// Amounts use the group's seat currency at period-close exchange rates.
/// A missing amount means the underlying books do not record a valuation basis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Balance {
    pub cash: i64,
    pub inputs: Option<i64>,
    pub receivables: i64,
    pub ventures: Option<i64>,
    pub facilities: Option<i64>,
    pub bond_holdings: i64,
    pub contract_advances: i64,
    pub bonds: i64,
    pub loans: i64,
    pub claims_due: i64,
    pub advances_received: i64,
    pub equity: Option<i64>,
}

impl Balance {
    pub(super) fn net_assets(&self) -> Option<i64> {
        Some(
            self.cash
                + self.inputs?
                + self.receivables
                + self.ventures?
                + self.facilities?
                + self.bond_holdings
                + self.contract_advances
                - self.bonds
                - self.loans
                - self.claims_due
                - self.advances_received,
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RedFlags {
    pub receivables_outrun_revenue: Option<bool>,
    pub input_turnover_falling: Option<bool>,
    pub quarter_end_spike: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CashFlow {
    pub operating: i64,
    pub investing: i64,
    pub financing: i64,
    /// Generic transfers can cover either a purchase of assets or ordinary support.
    pub unclassified: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Statement {
    pub year: i32,
    pub quarter: u8,
    pub balance: Balance,
    /// External group postings by kind, including non-income financing and opening capital.
    pub income: NodeFlows,
    pub cash_flow: CashFlow,
    pub flags: RedFlags,
}

pub(super) fn disclosure_eligibility(world: &WorldState) -> Vec<bool> {
    let mut eligible = vec![false; world.get::<GroupTable>().count()];
    let facilities = world.get::<FacilityTable>();
    let shares = world.get::<ShareTable>();
    for (&f, &n) in shares.facility.iter().zip(&shares.count) {
        if n > 0 {
            if let Some(slot) = facilities
                .group
                .get(f as usize)
                .and_then(|&g| eligible.get_mut(g as usize))
            {
                *slot = true;
            }
        }
    }
    let bonds = world.get::<BondTable>();
    for (&g, &face) in bonds.issuer.iter().zip(&bonds.face) {
        if let Some(slot) = eligible.get_mut(g as usize) {
            *slot |= face > 0;
        }
    }
    eligible
}

pub fn must_disclose(world: &WorldState, group: usize) -> bool {
    disclosure_eligibility(world)
        .get(group)
        .copied()
        .unwrap_or(false)
}

/// Contact with a seat, an active facility or the permanent home of a group merchant.
pub(crate) fn contacted_groups(ctx: &SimContext) -> Vec<bool> {
    let world = &ctx.world;
    let groups = world.get::<GroupTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = world.get::<FacilityTable>();
    let merchants = world.get::<AgentTable>();
    let player = world.get::<PlayerState>();
    let settlement = |node: i32| {
        nodes
            .core
            .get(node as usize)
            .map(|&core| if nodes.absorbed() { core } else { node })
    };
    let mut contacts = std::collections::HashSet::new();
    if !player.is_travelling() {
        contacts.extend(settlement(player.node));
    }
    for f in 0..facilities.count() {
        if facilities.owner[f] == OWNER_PLAYER && facilities.level[f] > 0 {
            contacts.extend(settlement(facilities.node[f]));
        }
    }
    let contact = |node| settlement(node).is_some_and(|s| contacts.contains(&s));
    let mut visible: Vec<bool> = (0..groups.count())
        .map(|g| groups.is_player[g] != 0 || contact(groups.node[g]))
        .collect();
    let mut mark = |group: i32, node| {
        if let Some(seen) = visible.get_mut(group as usize) {
            *seen = *seen || contact(node);
        }
    };
    for f in 0..facilities.count() {
        if facilities.level[f] > 0 {
            mark(facilities.group[f], facilities.node[f]);
        }
    }
    for a in 0..merchants.count() {
        mark(merchants.group[a], merchants.home[a]);
    }
    visible
}

pub fn can_see_group(ctx: &SimContext, group: usize) -> bool {
    contacted_groups(ctx).get(group).copied().unwrap_or(false)
}

pub(super) fn balance_sheets(ctx: &SimContext) -> Vec<Balance> {
    balance_sheets_at(ctx, ctx.turn())
}

pub(super) fn balance_sheets_at(ctx: &SimContext, as_of_turn: i32) -> Vec<Balance> {
    let w = &ctx.world;
    let groups = w.get::<GroupTable>();
    let facilities = w.get::<FacilityTable>();
    let merchants = w.get::<AgentTable>();
    let stores = w.get::<InputStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let fx = w.get::<CurrencyState>();
    let purses = w.get::<PurseState>();
    let continent = |n: i32| nodes.continent[n as usize] as usize;
    let convert = |amount, from, g: usize| fx.convert(amount, from, continent(groups.node[g]));
    let mut out: Vec<_> = groups
        .cash
        .iter()
        .map(|&cash| Balance {
            cash,
            inputs: Some(0),
            facilities: Some(0),
            ventures: Some(0),
            ..Default::default()
        })
        .collect();
    for f in 0..facilities.count() {
        let g = facilities.group[f] as usize;
        if let Some(b) = out.get_mut(g) {
            b.cash += convert(facilities.cash[f], continent(facilities.node[f]), g);
            if facilities.level[f] > 0 {
                let value = w.facility_basis.value(
                    f,
                    as_of_turn,
                    ctx.services.database.config.statistics_facility_life_years,
                );
                b.facilities = b
                    .facilities
                    .zip(value)
                    .map(|(total, local)| total + convert(local, continent(facilities.node[f]), g));
            }
            if stores.slots(f).iter().any(|s| s.qty > 0) {
                b.inputs = None;
            }
        }
    }
    for a in 0..merchants.count() {
        let g = merchants.group[a] as usize;
        if let Some(b) = out.get_mut(g) {
            b.cash += convert(merchants.cash[a], continent(merchants.home[a]), g);
        }
    }
    add_credit_balances(w, &mut out, convert);
    add_contract_balances(w, nodes, &mut out, convert);
    let bonds = w.get::<BondTable>();
    for r in 0..bonds.count() {
        let issuer = bonds.issuer[r];
        if issuer >= 0 {
            out[issuer as usize].bonds += bonds.face[r] + bonds.interest[r];
        }
        if bonds.holder[r] < 0 && bonds.holder[r] != BOND_PLAYER_HOLDER {
            let g = (!bonds.holder[r]) as usize;
            let from = if issuer < 0 {
                purses.continent_of((!issuer) as usize) as usize
            } else {
                continent(groups.node[issuer as usize])
            };
            out[g].bond_holdings += convert(bonds.face[r] + bonds.interest[r], from, g);
        }
    }
    out
}

fn add_contract_balances(
    w: &WorldState,
    nodes: &NodeTable,
    out: &mut [Balance],
    convert: impl Fn(i64, usize, usize) -> i64,
) {
    let merchants = w.get::<AgentTable>();
    let contracts = w.get::<ContractTable>();
    let party = |id: i32| {
        if id >= 0 {
            id
        } else {
            merchants.group[(!id) as usize]
        }
    };
    for r in 0..contracts.count() {
        let from = nodes.continent[contracts.from_node[r] as usize] as usize;
        let seller = party(contracts.seller[r]) as usize;
        let buyer = party(contracts.buyer[r]) as usize;
        if let Some(b) = out.get_mut(seller) {
            b.advances_received += convert(contracts.prepaid[r], from, seller);
        }
        if let Some(b) = out.get_mut(buyer) {
            b.contract_advances += convert(contracts.prepaid[r], from, buyer);
        }
    }
}

fn add_credit_balances(
    w: &WorldState,
    out: &mut [Balance],
    convert: impl Fn(i64, usize, usize) -> i64,
) {
    let facilities = w.get::<FacilityTable>();
    let merchants = w.get::<AgentTable>();
    let purses = w.get::<PurseState>();
    let bills = w.get::<BillTable>();
    for r in 0..bills.count() {
        let holder = bills.holder[r];
        let group = if holder >= 0 {
            merchants.group.get(holder as usize)
        } else {
            facilities
                .group
                .get((bill_holder_facility(0) - holder) as usize)
        };
        if let Some(&g) = group.filter(|&&g| g >= 0) {
            out[g as usize].receivables += convert(
                bills.face[r],
                purses.continent_of(bills.purse[r] as usize) as usize,
                g as usize,
            );
        }
    }
    let loans = w.get::<NpcLoanTable>();
    for r in 0..loans.count() {
        let id = loans.borrower[r];
        let g = if id >= merchant_borrower(0) {
            merchants.group[(id - merchant_borrower(0)) as usize]
        } else {
            facilities.group[id as usize]
        };
        if g >= 0 {
            out[g as usize].loans += convert(
                loans.balance[r],
                purses.continent_of(loans.nation[r] as usize) as usize,
                g as usize,
            );
        }
    }
}

fn sales(income: &NodeFlows) -> i64 {
    income
        .cash_received
        .get(&TransferKind::Purchase)
        .copied()
        .unwrap_or_default()
        + income
            .accrued_income
            .get(&TransferKind::Purchase)
            .copied()
            .unwrap_or_default()
}

pub fn true_statement(
    ctx: &SimContext,
    group: usize,
    period: &QuarterStats,
    prior: Option<&Statement>,
    last_week_revenue: Option<i64>,
) -> Option<Statement> {
    ctx.world.get::<GroupTable>().node.get(group)?;
    let balance = balance_sheets(ctx).swap_remove(group);
    Some(statement_from_balance(
        ctx,
        group,
        period,
        prior,
        last_week_revenue,
        balance,
    ))
}

fn add_postings(
    income: &mut NodeFlows,
    postings: &NodeFlows,
    currency: &CurrencyState,
    from: usize,
    to: usize,
) {
    for (target, source) in [
        (&mut income.cash_received, &postings.cash_received),
        (&mut income.cash_paid, &postings.cash_paid),
        (&mut income.accrued_income, &postings.accrued_income),
        (&mut income.accrued_expense, &postings.accrued_expense),
    ] {
        for (&kind, &amount) in source {
            *target.entry(kind).or_default() += currency.convert(amount, from, to);
        }
    }
}

pub(super) fn statement_from_balance(
    ctx: &SimContext,
    group: usize,
    period: &QuarterStats,
    prior: Option<&Statement>,
    last_week_revenue: Option<i64>,
    mut balance: Balance,
) -> Statement {
    let groups = ctx.world.get::<GroupTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let currency = ctx.world.get::<CurrencyState>();
    let to = nodes.continent[groups.node[group] as usize] as usize;
    let mut income = NodeFlows::default();
    let mut domestic = true;
    if let Some(flows) = period.by_group.get(group) {
        for (&node, postings) in &flows.by_node {
            let from = nodes.continent[node as usize] as usize;
            domestic &= from == to;
            add_postings(&mut income, postings, currency, from, to);
        }
    }
    // Claim accruals record the unpaid remainder after immediate cash settlement.
    balance.claims_due = prior.map_or(0, |s| s.balance.claims_due)
        + income
            .accrued_expense
            .get(&TransferKind::Claim)
            .copied()
            .unwrap_or(0);
    balance.equity = balance.net_assets();
    let revenue = sales(&income);
    let mut cash_flow = CashFlow::default();
    use TransferKind::*;
    for (sign, entries) in [(1, &income.cash_received), (-1, &income.cash_paid)] {
        for (&kind, &amount) in entries {
            let target = match kind {
                ShareIssue | BondIssue | Loan if sign < 0 => &mut cash_flow.investing,
                Construction if sign < 0 => &mut cash_flow.investing,
                BondRedeem if sign > 0 => &mut cash_flow.investing,
                ShareIssue | BondIssue | BondRedeem | Loan | Repay | Seeding => {
                    &mut cash_flow.financing
                }
                Transfer | Deposit | Withdraw | WriteOff | Mint | Seizure => {
                    &mut cash_flow.unclassified
                }

                _ => &mut cash_flow.operating,
            };
            *target += sign * amount;
        }
    }
    let flags = RedFlags {
        receivables_outrun_revenue: prior.and_then(|s| {
            let previous_sales = sales(&s.income);
            (previous_sales > 0 && s.balance.receivables > 0).then(|| {
                i128::from(balance.receivables) * i128::from(previous_sales)
                    > i128::from(s.balance.receivables) * i128::from(revenue)
            })
        }),
        // No cost of inputs consumed is available from the period postings.
        input_turnover_falling: None,
        // A spike exceeds twice the average of the other twelve weeks.
        quarter_end_spike: last_week_revenue
            .filter(|_| domestic && period.quarter != 0 && revenue > 0)
            .map(|last| {
                i128::from(last) * i128::from(WEEKS_PER_QUARTER - 1)
                    > 2 * (i128::from(revenue) - i128::from(last))
            }),
    };
    Statement {
        year: period.year,
        quarter: period.quarter,
        balance,
        income,
        cash_flow,
        flags,
    }
}

#[cfg(test)]
#[path = "disclosure_tests.rs"]
mod tests;
