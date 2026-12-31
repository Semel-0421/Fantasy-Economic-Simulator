//! The end of a company's week: what it can give its members (design 5.5), and what a vehicle or a
//! new home changes in their accounts.
use super::assets::{working_cash, AssetReader};
use super::desk::Desk;
use super::marks::mark_members;
use super::purse::{book_move, Purpose};
use super::WorkingAccount;
use crate::agents::intermediation::hiring::payroll_rows;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::merchants::steps::{RowSteps, WorldSteps};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::settlement::exchange::{cost_with_fee, reach};
use crate::economy::CurrencyState;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::{Services, SimContext, SimError};
use fes_core::Fx;
use std::collections::BTreeMap;

/// After the operating arrears, before the week's statistics.
pub(crate) fn close_merchant_week(ctx: &mut SimContext) -> Result<(), SimError> {
    let plan = plan_top_ups(ctx);
    let marked = mark_members(ctx, &plan);
    // A marked row gets no coins, which leaves more for the other rows of its company.
    let plan = if marked.iter().any(|row| plan.contains_key(row)) {
        plan_top_ups(ctx)
    } else {
        plan
    };
    top_up(ctx, plan);
    Ok(())
}

/// Companies in group order fill their rows to W, in row order.
fn top_up(ctx: &mut SimContext, plan: BTreeMap<i32, i64>) {
    #[cfg(feature = "testing")]
    assert_eq!(plan, plan_top_ups(ctx), "the plan after the marks");
    Desk::open(ctx, |desk| {
        for (row, coins) in plan {
            let company = desk.book().accounts[&row].company;
            desk.hand_out(company, row, coins, Purpose::Capital);
        }
    });
}

/// What each row would get now, in its currency; moves nothing.
pub(crate) fn plan_top_ups(ctx: &SimContext) -> BTreeMap<i32, i64> {
    let (world, services) = (&ctx.world, &ctx.services);
    let table = world.get::<ContractTable>();
    let accounts = &table.partnership.accounts;
    let ceiling = services.database.config.merchant_exits.capital_ceiling;
    let steps = WorldSteps::new(ctx);
    let mut free = BTreeMap::new();
    let mut plan = BTreeMap::new();
    let mut order: Vec<_> = accounts
        .iter()
        .map(|(&row, account)| (account.company, row))
        .collect();
    order.sort_unstable();
    for (company, row) in order {
        let account = &accounts[&row];
        let working = working_cash(world, &services.database.config, row);
        let missing = working - own_coins(world, row as usize);
        let room = working.saturating_mul(ceiling) - account.capital;
        let most = missing.min(room);
        if most <= 0
            || table.intermediation.company_estates.contains_key(&company)
            || !may_get_coins(world, &steps, row)
        {
            continue;
        }
        let free = free
            .entry(company)
            .or_insert_with(|| company_coins(world, services, company).free);
        let price = Price::of(world, services, company, row);
        let coins = most.min(price.reach(*free));
        if coins > 0 {
            *free -= price.cost(coins);
            plan.insert(row, coins);
        }
    }
    plan
}

/// A member at a market that acts by itself and stays.
fn may_get_coins(world: &WorldState, steps: &WorldSteps, row: i32) -> bool {
    let marked = world.get::<ContractTable>().dismissals.get(&row);
    !steps.travels(row as usize)
        && steps.is_stepped(row as usize)
        && marked.is_none_or(|dismissal| dismissal.trigger.is_none())
        && !row_is_committed(world, row)
}

/// The exchange from a company to one of its rows; none in one currency.
struct Price(Option<(Fx, Fx)>);

impl Price {
    fn of(world: &WorldState, services: &Services, company: i32, row: i32) -> Self {
        let nodes = services.get::<NodeTable>();
        let from = node_currency(nodes, world.get::<GroupTable>().node[company as usize]);
        let to = node_currency(nodes, world.get::<AgentTable>().home[row as usize]);
        let rates = world.get::<CurrencyState>();
        Self((from != to).then(|| {
            let rate = rates.rate(from as usize, to as usize);
            (rate, services.database.config.exchange_fee)
        }))
    }

    fn reach(&self, coins: i64) -> i64 {
        self.0.map_or(coins, |(rate, fee)| reach(coins, rate, fee))
    }

    fn cost(&self, coins: i64) -> i64 {
        self.0
            .map_or(coins, |(rate, fee)| cost_with_fee(coins, rate, fee))
    }
}

/// The company owns the vehicle: its capital in the row paid for it, and what that did not cover
/// it owes the row.
pub(crate) fn vehicle_delivered(world: &mut WorldState, row: i32, price: i64) {
    if let Some(account) = account_mut(world, row) {
        lower_capital(account, price);
    }
}

/// The price of the company's vehicle is in the row's coins.
pub(crate) fn vehicle_sold(world: &mut WorldState, row: i32, coins: i64) {
    let book = &mut world.get_mut::<ContractTable>().partnership;
    if let Some(company) = book.accounts.get(&row).map(|account| account.company) {
        book_move(book, company, row, coins, Purpose::Capital);
    }
}

/// The rows moved their homes to another currency with their company, each at the fee it bore,
/// which is the company's.
pub(crate) fn convert_accounts(
    world: &mut WorldState,
    company: i32,
    (rate, currency): (Fx, i32),
    fees: &[(i32, i64)],
) {
    let book = &mut world.get_mut::<ContractTable>().partnership;
    let stakes = book.stakes.values_mut();
    for stake in stakes.filter(|stake| stake.company == company) {
        stake.currency = currency;
        for sum in [&mut stake.stake, &mut stake.base, &mut stake.owed] {
            *sum = rate.mul_int(*sum);
        }
    }
    for &(row, fee) in fees {
        let account = book.accounts.get_mut(&row);
        let Some(account) =
            account.filter(|account| account.company == company && account.currency != currency)
        else {
            continue;
        };
        account.currency = currency;
        for sum in [
            &mut account.capital,
            &mut account.own,
            &mut account.held,
            &mut account.lost,
        ] {
            *sum = rate.mul_int(*sum);
        }
        lower_capital(account, fee);
    }
}

/// A falls as far as it goes; the rest is owed to the row.
fn lower_capital(account: &mut WorkingAccount, coins: i64) {
    let left = account.capital - coins;
    account.capital = left.max(0);
    account.held += (-left).max(0);
}

fn account_mut(world: &mut WorldState, row: i32) -> Option<&mut WorkingAccount> {
    let book = &mut world.get_mut::<ContractTable>().partnership;
    book.accounts.get_mut(&row)
}

/// Coins of a company, in its currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CompanyCoins {
    /// Above the next payroll and its debts, capital debts and the spin-off claim apart.
    pub free: i64,
    /// Free, and neither a deposit nor tax to come: what may leave for good.
    pub payable: i64,
}

pub(crate) fn company_coins(world: &WorldState, services: &Services, company: i32) -> CompanyCoins {
    let nodes = services.get::<NodeTable>();
    let senior = AssetReader::without_goods(world, nodes).senior(company);
    let coins = world.get::<GroupTable>().cash[company as usize];
    let free = (coins - weekly_wages(world, services, company) - senior.debts).max(0);
    let payable = (free - senior.deposits - senior.tax_due.max(0)).max(0);
    CompanyCoins { free, payable }
}

/// One week of wages for all rows of the company.
pub(crate) fn weekly_wages(world: &WorldState, services: &Services, company: i32) -> i64 {
    let nodes = services.get::<NodeTable>();
    let wage = services.database.config.labor_weekly_wage;
    let homes = &world.get::<AgentTable>().home;
    let currency = node_currency(nodes, world.get::<GroupTable>().node[company as usize]);
    let rates = world.get::<CurrencyState>();
    let rows = payroll_rows(world, company).into_iter();
    let wages = rows.map(|row| {
        let paid_in = node_currency(nodes, homes[row as usize]);
        rates.convert(wage, paid_in as usize, currency as usize)
    });
    wages.sum()
}

#[cfg(test)]
#[path = "week_tests.rs"]
mod tests;
