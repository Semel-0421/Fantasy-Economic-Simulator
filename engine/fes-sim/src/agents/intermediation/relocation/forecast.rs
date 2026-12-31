//! Compare funded operations at the current and proposed headquarters before moving assets.
use crate::agents::intermediation::carriage::utilisation::group_headquarters;
use crate::agents::intermediation::expected_profit::{
    expected_profit, ExpectedProfit, ProfitForecast,
};
use crate::agents::intermediation::tax::{quarterly_taxpayer, NationalTaxRate, TaxAmount};
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::seeding::{OperatingRow, RelocationOpportunities};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::economy::CurrencyState;
use crate::stats::Account;
use crate::world::road_distance::DEFAULT_MAX_TURNS;
use crate::world::{node_currency, NodeBanks, NodeTable, RoadDistances};
use crate::SimContext;
use fes_core::WorldLevel;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub(super) struct MoveForecast<'a> {
    pub destination: i32,
    pub member_rows: &'a [i32],
    pub moving_rows: &'a [i32],
    pub committed_rows: &'a [i32],
    pub interrupted_weeks: i32,
    pub returning_weeks: i32,
    pub moving_cost: i64,
    pub returning_cost: i64,
    pub conversion_fee: i64,
    pub locked_group_cash: i64,
    pub locked_cash: &'a BTreeMap<i32, i64>,
    pub underway: bool,
}

/// Rule out destinations with no announced company-tax advantage in the forecast year.
pub(super) fn has_tax_saving(ctx: &SimContext, group: i32, destination: i32) -> bool {
    let Some(source) = group_headquarters(ctx, group) else {
        return false;
    };
    let (Some((source_rates, initial)), Some((destination_rates, _))) = (
        national_schedule(ctx, source),
        national_schedule(ctx, destination),
    ) else {
        return false;
    };
    let decision = ctx.turn();
    let horizon = decision.saturating_add(WEEKS_PER_YEAR);
    let mut week = decision;
    while week < horizon {
        let (source_rate, source_end) =
            announced_rate(source_rates, decision, week, initial, horizon);
        let (destination_rate, destination_end) =
            announced_rate(destination_rates, decision, week, initial, horizon);
        let end = source_end.min(destination_end);
        if source_rate > destination_rate
            && (week..end)
                .any(|week| quarterly_taxpayer(&ctx.world, Account::Group(group), week).is_some())
        {
            return true;
        }
        week = end;
    }
    false
}

pub(super) fn destinations(ctx: &SimContext, group: i32, member_rows: &[i32]) -> Vec<i32> {
    let Some(source) = group_headquarters(ctx, group) else {
        return Vec::new();
    };
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let roads = ctx.services.get::<RoadDistances>();
    let agents = ctx.world.get::<AgentTable>();
    let source_nation = banks.nation_of(nodes, source);
    let mut homes = BTreeMap::<i32, BTreeMap<i32, usize>>::new();
    for &row in member_rows {
        let home = agents.home[row as usize];
        *homes
            .entry(banks.nation_of(nodes, home))
            .or_default()
            .entry(home)
            .or_default() += 1;
    }
    let reachable = |from, to| {
        roads
            .turns(from, to)
            .is_some_and(|weeks| weeks <= DEFAULT_MAX_TURNS)
    };
    let mut result: Vec<_> = (0..nodes.level_count(WorldLevel::Nation))
        .filter(|&nation| nation != source_nation)
        .map(|nation| {
            homes
                .get(&nation)
                .and_then(|nodes| {
                    nodes
                        .iter()
                        .max_by_key(|&(&node, &count)| (count, Reverse(node)))
                        .map(|(&node, _)| node)
                })
                .unwrap_or_else(|| banks.nation_node(nodes, nation))
        })
        .filter(|&node| reachable(source, node) && reachable(node, source))
        .collect();
    result.sort_unstable();
    result
}

pub(super) fn moving_rows(
    ctx: &SimContext,
    group: i32,
    destination: i32,
    eligible_rows: &[i32],
    interrupted_weeks: i32,
) -> Vec<i32> {
    let Some(source) = group_headquarters(ctx, group) else {
        return Vec::new();
    };
    let agents = ctx.world.get::<AgentTable>();
    let rows: BTreeSet<_> = eligible_rows
        .iter()
        .copied()
        .filter(|&row| agents.home[row as usize] != destination)
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let homes = rows
        .iter()
        .map(|&row| agents.home[row as usize])
        .chain([destination])
        .collect();
    let mut opportunities = RelocationOpportunities::new(ctx, group, homes);
    let pricing = Pricing::new(ctx, group, source);
    let arrival = pricing.boundary(interrupted_weeks.max(1));
    let group_balance = ctx.world.get::<GroupTable>().cash[group as usize]
        .saturating_sub(ctx.services.database.config.relocation_fixed_cost);
    let group_arrives = converted_cash(ctx, group_balance, source, destination).0;
    rows.into_iter()
        .filter(|&row| {
            let old_home = agents.home[row as usize];
            let cash = own_coins(&ctx.world, row as usize);
            let stays = OperatingRow {
                row,
                home: old_home,
                cash,
                projected_home: false,
            };
            let (cash, fee) = converted_cash(ctx, cash, old_home, destination);
            let moves = OperatingRow {
                row,
                home: destination,
                cash,
                projected_home: true,
            };
            let during = opportunities.quarter(source, 0, [stays]);
            let stay_quarter = opportunities.quarter(destination, group_arrives, [stays]);
            let move_quarter = opportunities.quarter(destination, group_arrives, [moves]);
            let staying = pricing
                .period(source, pricing.start..arrival, during, TaxAmount::default())
                .plus(pricing.period(
                    destination,
                    arrival..pricing.end,
                    stay_quarter,
                    TaxAmount::default(),
                ));
            let moving = pricing.period(
                destination,
                arrival..pricing.end,
                move_quarter,
                TaxAmount::from_coins(fee),
            );
            moving > staying
        })
        .collect()
}

pub(super) fn net_gain(ctx: &SimContext, group: i32, plan: &MoveForecast<'_>) -> ExpectedProfit {
    let Some(source) = group_headquarters(ctx, group) else {
        return ExpectedProfit::ZERO;
    };
    let agents = ctx.world.get::<AgentTable>();
    let rows: BTreeSet<_> = plan.member_rows.iter().copied().collect();
    let homes = rows
        .iter()
        .map(|&row| agents.home[row as usize])
        .chain([plan.destination])
        .collect();
    let mut opportunities = RelocationOpportunities::new(ctx, group, homes);
    let pricing = Pricing::new(ctx, group, source);
    let arrival = pricing.boundary(plan.interrupted_weeks.max(1));
    let returned = pricing.boundary(plan.returning_weeks.max(i32::from(plan.returning_cost > 0)));
    let group_live = ctx.world.get::<GroupTable>().cash[group as usize];
    let group_interrupted = if plan.underway { group_live } else { 0 };
    let group_recovered = group_live.saturating_add(plan.locked_group_cash);
    let group_arrives = converted_cash(
        ctx,
        group_recovered.saturating_sub(plan.moving_cost),
        source,
        plan.destination,
    )
    .0;
    let interrupted = opportunities.quarter(
        source,
        group_interrupted,
        rows.iter()
            .filter_map(|&row| interrupted_row(ctx, plan, row)),
    );
    let old_rows = rows.iter().map(|&row| OperatingRow {
        row,
        home: agents.home[row as usize],
        cash: own_coins(&ctx.world, row as usize)
            .saturating_add(*plan.locked_cash.get(&row).unwrap_or(&0)),
        projected_home: plan.underway && plan.committed_rows.contains(&row),
    });
    let staying = opportunities.quarter(
        source,
        group_recovered.saturating_sub(plan.returning_cost),
        old_rows.clone(),
    );
    let moved = opportunities.quarter(
        plan.destination,
        group_arrives,
        old_rows.map(|row| arrived_row(ctx, plan, row)),
    );
    let fx = ctx.world.get::<CurrencyState>();
    let fee = TaxAmount::from_raw(
        i128::from(plan.conversion_fee)
            * i128::from(
                fx.rate(pricing.currency, currency(ctx, plan.destination))
                    .raw(),
            ),
    );
    let stay_profit = pricing
        .period(
            source,
            pricing.start..returned,
            interrupted,
            TaxAmount::from_coins(plan.returning_cost),
        )
        .plus(pricing.period(source, returned..pricing.end, staying, TaxAmount::default()));
    let move_profit = pricing
        .period(
            source,
            pricing.start..arrival,
            interrupted,
            TaxAmount::from_coins(plan.moving_cost),
        )
        .plus(pricing.period(plan.destination, arrival..pricing.end, moved, fee));
    move_profit.net_of(stay_profit)
}

fn interrupted_row(ctx: &SimContext, plan: &MoveForecast<'_>, row: i32) -> Option<OperatingRow> {
    if plan.committed_rows.contains(&row) {
        return None;
    }
    let cash = if plan.moving_rows.contains(&row) {
        0
    } else {
        own_coins(&ctx.world, row as usize)
    };
    Some(OperatingRow {
        row,
        home: ctx.world.get::<AgentTable>().home[row as usize],
        cash,
        projected_home: false,
    })
}

fn arrived_row(ctx: &SimContext, plan: &MoveForecast<'_>, row: OperatingRow) -> OperatingRow {
    if plan.moving_rows.contains(&row.row) {
        return OperatingRow {
            cash: converted_cash(ctx, row.cash, row.home, plan.destination).0,
            home: plan.destination,
            projected_home: true,
            ..row
        };
    }
    OperatingRow {
        projected_home: row.projected_home || plan.committed_rows.contains(&row.row),
        ..row
    }
}

fn currency(ctx: &SimContext, node: i32) -> usize {
    node_currency(ctx.services.get::<NodeTable>(), node) as usize
}

fn converted_cash(ctx: &SimContext, balance: i64, from: i32, to: i32) -> (i64, i64) {
    let from = currency(ctx, from);
    let to = currency(ctx, to);
    if from == to || balance <= 0 {
        return (balance, 0);
    }
    let converted = ctx.world.get::<CurrencyState>().convert(balance, from, to);
    let fee = ctx.services.database.config.exchange_fee.mul_int(converted);
    (converted - fee, fee)
}

struct Pricing<'a> {
    ctx: &'a SimContext,
    group: i32,
    /// Compare every alternative in the currency of the existing headquarters.
    currency: usize,
    start: i32,
    end: i32,
}

impl<'a> Pricing<'a> {
    fn new(ctx: &'a SimContext, group: i32, source: i32) -> Self {
        let start = ctx.turn();
        Self {
            ctx,
            group,
            currency: currency(ctx, source),
            start,
            end: start.saturating_add(WEEKS_PER_YEAR),
        }
    }

    fn boundary(&self, weeks: i32) -> i32 {
        self.start.saturating_add(weeks.clamp(0, WEEKS_PER_YEAR))
    }

    fn period(
        &self,
        headquarters: i32,
        weeks: Range<i32>,
        quarter: ProfitForecast,
        expense: TaxAmount,
    ) -> ExpectedProfit {
        let (rates, initial) = national_schedule(self.ctx, headquarters).unwrap_or_default();
        let mut profit = ExpectedProfit::ZERO;
        let mut week = weeks.start;
        while week < weeks.end {
            let end_quarter =
                week.saturating_add(WEEKS_PER_QUARTER - week.rem_euclid(WEEKS_PER_QUARTER));
            let (mut rate, end) =
                announced_rate(rates, self.start, week, initial, end_quarter.min(weeks.end));
            if quarterly_taxpayer(&self.ctx.world, Account::Group(self.group), week).is_none() {
                rate = 0;
            }
            // Prorate the feasible quarter over each jurisdiction and rate interval.
            let scale = |amount: TaxAmount| {
                amount.raw() * i128::from(end - week) / i128::from(WEEKS_PER_QUARTER)
            };
            let expense = if week == weeks.start {
                expense.raw()
            } else {
                0
            };
            let earnings = ProfitForecast {
                revenue: TaxAmount::from_raw(scale(quarter.revenue)),
                purchase_cost: TaxAmount::from_raw(scale(quarter.purchase_cost)),
                operating_costs: TaxAmount::from_raw(scale(quarter.operating_costs) + expense),
                ..ProfitForecast::default()
            };
            profit = profit.plus(expected_profit(earnings, rate, ExpectedProfit::ZERO));
            week = end;
        }
        let fx = self.ctx.world.get::<CurrencyState>();
        profit.in_currency(fx.rate(currency(self.ctx, headquarters), self.currency))
    }
}

fn national_schedule(ctx: &SimContext, headquarters: i32) -> Option<(&[NationalTaxRate], i32)> {
    let nodes = ctx.services.get::<NodeTable>();
    if headquarters as usize >= nodes.count() {
        return None;
    }
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(nodes, headquarters);
    if nation < 0 {
        return None;
    }
    let ledger = &ctx.world.get::<ContractTable>().company_tax;
    let rates = ledger
        .national_rates()
        .get(&nation)
        .map_or(&[][..], Vec::as_slice);
    let initial = ctx.services.database.config.tax_company.mul_int(1_000) as i32;
    Some((rates, initial))
}

fn announced_rate(
    rates: &[NationalTaxRate],
    decision: i32,
    week: i32,
    initial: i32,
    limit: i32,
) -> (i32, i32) {
    let mut rate = initial;
    for announced in rates.iter().filter(|rate| rate.announced_turn <= decision) {
        if announced.effective_turn > week {
            return (rate, limit.min(announced.effective_turn));
        }
        rate = announced.rate_permille;
    }
    (rate, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_uses_only_rates_announced_at_the_decision() {
        let rates = [
            NationalTaxRate {
                announced_turn: 4,
                effective_turn: 16,
                rate_permille: 180,
            },
            NationalTaxRate {
                announced_turn: 14,
                effective_turn: 26,
                rate_permille: 100,
            },
        ];
        assert_eq!(announced_rate(&rates, 13, 13, 200, 26), (200, 16));
        assert_eq!(announced_rate(&rates, 13, 16, 200, 26), (180, 26));
        assert_eq!(announced_rate(&rates, 13, 26, 200, 39), (180, 39));
        assert_eq!(announced_rate(&rates, 14, 26, 200, 39), (100, 39));
    }
}
