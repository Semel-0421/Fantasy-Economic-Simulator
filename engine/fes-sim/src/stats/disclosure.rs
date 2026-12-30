use super::aggregate::{NodeFlows, QuarterStats};
use super::{Account, TransferKind};
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::bond_desk::holder_group;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::groups::KIND_GUILD;
use crate::agents::intermediation::DebtKind;
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::production::job::bill_holder_facility;
use crate::agents::regional_guilds::guild_region;
use crate::agents::share_capital::{outside_equity, wrote_off_lately};
use crate::agents::{
    AgentTable, BillRoom, BillTable, BondTable, ContractTable, FacilityTable, GroupTable,
    LoanTable, NpcLoanTable, PlayerState, PurseState, ShareTable,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::CurrencyState;
use crate::world::NodeTable;
use crate::{SimContext, WorldState};
use fes_core::Fx;

/// Amounts use the group's seat currency at period-close exchange rates.
/// A missing amount means incomplete valuation evidence or an unrepresentable amount.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Balance {
    pub cash: i64,
    /// Consolidated inventory at carrying cost. Older stored filings valued facility inputs only.
    pub inputs: Option<i64>,
    pub receivables: i64,
    pub ventures: Option<i64>,
    pub facilities: Option<i64>,
    pub bond_holdings: i64,
    pub contract_advances: i64,
    pub bonds: i64,
    /// Owed to lenders, and the storage fees owed to other groups, which hold them as receivables.
    pub loans: i64,
    /// Insurance claims owed as insurer, open in the debt table; the insured hold receivables.
    pub claims_due: i64,
    pub advances_received: i64,
    pub equity: Option<i64>,
    /// What holders outside the group own of its facilities, at the price without the premium,
    /// when the balance is made (K11); missing in filings stored before.
    pub outside_equity: Option<i64>,
}

impl Balance {
    pub(super) fn net_assets(&self) -> Option<i64> {
        let assets = i128::from(self.cash)
            + i128::from(self.inputs?)
            + i128::from(self.receivables)
            + i128::from(self.ventures?)
            + i128::from(self.facilities?)
            + i128::from(self.bond_holdings)
            + i128::from(self.contract_advances);
        let liabilities = i128::from(self.bonds)
            + i128::from(self.loans)
            + i128::from(self.claims_due)
            + i128::from(self.advances_received);
        (assets - liabilities).try_into().ok()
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
    use crate::agents::companies::{Companies, CompanyKind};
    if let Some(book) = world.try_get::<Companies>() {
        for (group, firm) in book.iter() {
            if firm.kind == CompanyKind::JointStock {
                eligible[group as usize] = true;
            }
        }
    }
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
    if let Some(clock) = world.try_get::<crate::SimClock>() {
        for (g, slot) in eligible.iter_mut().enumerate() {
            *slot |= wrote_off_lately(world, g as i32, clock.turn);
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

/// Contact with a seat, an active facility or the permanent home of a group merchant. A guild is
/// met everywhere in its region.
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
    let regions = contacts.iter().map(|&node| guild_region(nodes, node));
    let regions: std::collections::HashSet<i32> = regions.collect();
    let seat = |g: usize| match groups.kind[g] {
        KIND_GUILD => regions.contains(&groups.node[g]),
        _ => contact(groups.node[g]),
    };
    let mut visible: Vec<bool> = (0..groups.count())
        .map(|g| groups.is_player[g] != 0 || seat(g))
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

/// Currency conversion between the continents of nodes and the groups that file there.
struct Rates<'a> {
    fx: &'a CurrencyState,
    nodes: &'a NodeTable,
    groups: &'a GroupTable,
}

impl Rates<'_> {
    fn continent(&self, node: i32) -> usize {
        self.nodes.continent[node as usize] as usize
    }

    fn convert(&self, amount: i64, from: usize, group: usize) -> i64 {
        let to = self.continent(self.groups.node[group]);
        self.fx.convert(amount, from, to)
    }
}

pub(super) fn balance_sheets_at(ctx: &SimContext, as_of_turn: i32) -> Vec<Balance> {
    let w = &ctx.world;
    let groups = w.get::<GroupTable>();
    let merchants = w.get::<AgentTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let rates = Rates {
        fx: w.get::<CurrencyState>(),
        nodes,
        groups,
    };
    let convert = |amount, from, g: usize| rates.convert(amount, from, g);
    let relocation_cash = |group| {
        w.try_get::<ContractTable>()
            .map_or(0, |table| table.relocations.locked_cash_for_group(group))
    };
    let mut out: Vec<_> = groups
        .cash
        .iter()
        .enumerate()
        .map(|(group, &cash)| Balance {
            cash: cash + w.reserved_group_cash(group) + relocation_cash(group as i32),
            inputs: Some(0),
            facilities: Some(0),
            ventures: Some(0),
            ..Default::default()
        })
        .collect();
    add_facility_balances(ctx, &rates, &mut out, as_of_turn);
    add_inventory_balances(w, &rates, &mut out);
    for (buyer, amount) in crate::agents::order_system::reserved_balances(w) {
        if let Account::Merchant(a) = buyer {
            let a = a as usize;
            let group = merchants.group[a] as usize;
            if let Some(balance) = out.get_mut(group) {
                balance.cash += convert(amount, rates.continent(merchants.home[a]), group);
            }
        }
    }
    add_storage_claims(w, &rates, &mut out);
    add_insurance_claims(w, &rates, &mut out);
    for (account, coins) in Account::kept_apart(w) {
        if let Account::BankGuarantee(bank) = account {
            out[bank as usize].cash += coins;
        }
    }
    for a in 0..merchants.count() {
        let g = merchants.group[a] as usize;
        if let Some(b) = out.get_mut(g) {
            b.cash += convert(own_coins(w, a), rates.continent(merchants.home[a]), g);
        }
    }
    add_credit_balances(w, nodes, &mut out, convert);
    add_contract_balances(w, nodes, &mut out, convert);
    add_bond_balances(w, &rates, &mut out);
    let r = crate::commands::support::refs(ctx);
    for (group, balance) in out.iter_mut().enumerate() {
        balance.outside_equity = Some(outside_equity(w, r, group as i32));
    }
    out
}

fn add_facility_balances(
    ctx: &SimContext,
    rates: &Rates<'_>,
    out: &mut [Balance],
    as_of_turn: i32,
) {
    let w = &ctx.world;
    let facilities = w.get::<FacilityTable>();
    let requests = w.try_get::<crate::agents::RequestBoard>();
    for f in 0..facilities.count() {
        let g = facilities.group[f] as usize;
        let Some(b) = out.get_mut(g) else {
            continue;
        };
        let node_continent = rates.continent(facilities.node[f]);
        let facility_funds =
            facilities.cash[f] + requests.map_or(0, |board| board.escrow_of(f as i32));
        b.cash += rates.convert(facility_funds, node_continent, g);
        if facilities.level[f] > 0 {
            let value = w.facility_basis.value(
                f,
                as_of_turn,
                ctx.services.database.config.statistics_facility_life_years,
            );
            b.facilities = b
                .facilities
                .zip(value)
                .map(|(total, local)| total + rates.convert(local, node_continent, g));
        }
    }
}

fn add_inventory_balances(w: &WorldState, rates: &Rates<'_>, out: &mut [Balance]) {
    for ((group, currency), inventory) in super::inventory::group_inventory(w, rates.nodes) {
        let group = group as usize;
        if let Some(balance) = out.get_mut(group) {
            let to = rates.continent(rates.groups.node[group]);
            balance.inputs = balance.inputs.and_then(|total| {
                inventory_total(total, &inventory, rates.fx, currency as usize, to)
            });
        }
    }
}

fn inventory_total(
    total: i64,
    inventory: &super::inventory::MarketInventory,
    fx: &CurrencyState,
    from: usize,
    to: usize,
) -> Option<i64> {
    if inventory.unknown_units > 0 {
        return None;
    }
    let converted = converted_cost(fx, inventory.group_cost, from, to)?;
    (i128::from(total) + converted).try_into().ok()
}

/// Match CurrencyState's rounding and retain a wide total until the filing.
fn converted_cost(fx: &CurrencyState, cost: i128, from: usize, to: usize) -> Option<i128> {
    if from == to {
        return Some(cost);
    }
    let rate = (fx.exchange_rate[from] / fx.exchange_rate[to]).raw();
    Some(
        cost.checked_mul(i128::from(rate))?
            .checked_add(i128::from(Fx::ONE_RAW / 2))?
            >> Fx::FRACTION_BITS,
    )
}

fn add_storage_claims(w: &WorldState, rates: &Rates<'_>, out: &mut [Balance]) {
    let claims = w.get::<crate::economy::MarketStore>().storage_claims();
    for (market, debtor, creditor, amount) in claims {
        let owed = (amount, rates.continent(market));
        add_claim(w, rates, out, (debtor, creditor), owed, |b| &mut b.loans);
    }
}

fn add_insurance_claims(w: &WorldState, rates: &Rates<'_>, out: &mut [Balance]) {
    let Some(table) = w.try_get::<ContractTable>() else {
        return;
    };
    let debts = table.intermediation.debts.iter();
    for debt in debts.filter(|debt| debt.kind == DebtKind::Claim) {
        let owed = (debt.outstanding, debt.currency as usize);
        let parties = (debt.debtor, debt.creditor);
        add_claim(w, rates, out, parties, owed, |b| &mut b.claims_due);
    }
}

/// Adds coins owed between two groups to the debtor's `liability` and the creditor's receivables.
fn add_claim(
    w: &WorldState,
    rates: &Rates<'_>,
    out: &mut [Balance],
    (debtor, creditor): (Account, Account),
    (amount, currency): (i64, usize),
    liability: fn(&mut Balance) -> &mut i64,
) {
    let [debtor, creditor] =
        [debtor, creditor].map(|account| super::inventory::owner_group(w, account));
    if debtor == creditor {
        return;
    }
    if let Some(group) = debtor.map(|g| g as usize).filter(|&g| g < out.len()) {
        *liability(&mut out[group]) += rates.convert(amount, currency, group);
    }
    if let Some(group) = creditor.map(|g| g as usize).filter(|&g| g < out.len()) {
        out[group].receivables += rates.convert(amount, currency, group);
    }
}

fn add_bond_balances(w: &WorldState, rates: &Rates<'_>, out: &mut [Balance]) {
    let bonds = w.get::<BondTable>();
    let purses = w.get::<PurseState>();
    for r in 0..bonds.count() {
        let issuer = bonds.issuer[r];
        if issuer >= 0 && bonds.holder[r] == !issuer {
            continue;
        }
        if issuer >= 0 {
            out[issuer as usize].bonds += bonds.face[r] + bonds.interest[r];
        }
        if let Some(group) = holder_group(bonds.holder[r]) {
            let g = group as usize;
            let from = if issuer < 0 {
                purses.continent_of((!issuer) as usize) as usize
            } else {
                rates.continent(rates.groups.node[issuer as usize])
            };
            out[g].bond_holdings += rates.convert(bonds.face[r] + bonds.interest[r], from, g);
        }
    }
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
        if seller == buyer {
            continue;
        }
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
    nodes: &NodeTable,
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
    for bill in &w.get::<BillRoom>().secured {
        let debtor = match bill.borrower {
            Account::Facility(f) => facilities.group[f as usize],
            Account::Merchant(a) => merchants.group[a as usize],
            _ => continue,
        };
        if bill.lender == Account::Group(debtor) {
            continue;
        }
        let currency = nodes.continent[bill.borrower.node(w) as usize] as usize;
        if let Some(company) = out.get_mut(debtor as usize) {
            company.loans += convert(bill.balance, currency, debtor as usize);
        }
        if let Account::Group(creditor) = bill.lender {
            out[creditor as usize].receivables +=
                convert(bill.balance, currency, creditor as usize);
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
        let owed = loans.owed(r);
        let currency = purses.continent_of(owed.lender.nation(w) as usize) as usize;
        if g >= 0 {
            out[g as usize].loans += convert(owed.balance, currency, g as usize);
        }
        if let Some(bank) = owed.lender.group() {
            out[bank as usize].receivables += convert(owed.balance, currency, bank as usize);
        }
    }
    let loans = w.get::<LoanTable>();
    for owed in (0..loans.count()).map(|r| loans.owed(r)) {
        if let Some(bank) = owed.lender.group() {
            let currency = purses.continent_of(owed.lender.nation(w) as usize) as usize;
            out[bank as usize].receivables += convert(owed.balance, currency, bank as usize);
        }
    }
}

/// How goods are paid for.
pub(super) const SALES: [TransferKind; 4] = [
    TransferKind::Purchase,
    TransferKind::MetalPurchase,
    TransferKind::SiteGoods,
    TransferKind::OwnerConsumption,
];

fn sales(income: &NodeFlows) -> i64 {
    SALES
        .iter()
        .filter_map(|kind| income.cash_received.get(kind))
        .sum::<i64>()
        + income
            .accrued_income
            .get(&TransferKind::Purchase)
            .copied()
            .unwrap_or_default()
        + income
            .accrued_income
            .get(&TransferKind::CarriageFreight)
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

fn add_native_cash(flow: &mut [i128; 4], postings: &NodeFlows) {
    use TransferKind::*;
    let [operating, investing, financing, unclassified] = flow;
    for (sign, entries) in [(1, &postings.cash_received), (-1, &postings.cash_paid)] {
        for (&kind, &amount) in entries {
            let target = match kind {
                ShareIssue | BondIssue | Loan | Construction | SiteGoods if sign < 0 => {
                    &mut *investing
                }
                BondRedeem if sign > 0 => &mut *investing,
                BondSale => &mut *investing,
                ShareIssue | BondIssue | BondRedeem | Loan | Repay | Seeding => &mut *financing,
                Transfer | Deposit | Withdraw | WriteOff | Mint | Seizure => &mut *unclassified,
                _ => &mut *operating,
            };
            *target += sign * i128::from(amount);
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
    let mut cash_by_currency = std::collections::BTreeMap::<usize, [i128; 4]>::new();
    let mut domestic = true;
    if let Some(flows) = period.by_group.get(group) {
        for (&node, postings) in &flows.by_node {
            let from = nodes.continent[node as usize] as usize;
            domestic &= from == to;
            add_postings(&mut income, postings, currency, from, to);
            add_native_cash(cash_by_currency.entry(from).or_default(), postings);
        }
    }
    balance.equity = balance.net_assets();
    let revenue = sales(&income);
    // Convert each net cash category once so a withheld fee cannot change the cash subtotal.
    let mut totals = [0i128; 4];
    for (from, flow) in cash_by_currency {
        let rate = i128::from(if from == to {
            Fx::ONE_RAW
        } else {
            (currency.exchange_rate[from] / currency.exchange_rate[to]).raw()
        });
        for (total, native) in totals.iter_mut().zip(flow) {
            let scaled = native.saturating_mul(rate);
            let rounded = scaled
                .saturating_abs()
                .saturating_add(i128::from(Fx::ONE_RAW / 2))
                >> Fx::FRACTION_BITS;
            *total = total.saturating_add(scaled.signum() * rounded);
        }
    }
    let [operating, investing, financing, unclassified] =
        totals.map(|total| total.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64);
    let cash_flow = CashFlow {
        operating,
        investing,
        financing,
        unclassified,
    };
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
