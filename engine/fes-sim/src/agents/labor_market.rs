//! `agents.labor` (C# `LaborMarketSystem`, `Agents/LaborMarket.cs`): merchant groups pay wages
//! from their cash above working capital; each quarter the employment rate follows real spending.
use super::facilities::OWNER_NPC;
use super::intermediation::hiring::{payroll_employer, run_payroll, Conversion};
use super::intermediation::partnership::assets::AssetReader;
use super::intermediation::partnership::figures::RowFigures;
use super::intermediation::partnership::purse::{book_move, Purpose};
use super::labor::LaborState;
use super::merchants::coins_at_bank::{draw, own_coins as coins_of, ready_coins};
use super::merchants::{capital_start, AgentTable};
use super::money_ledger::{merchant_settles_at, nation_wage_weights};
use super::orders::MerchantTripStats;
use super::purses::PurseState;
use crate::agents::merchants::exits::dormancy::is_dormant;
use crate::agents::ContractTable;
use crate::context::SimContext;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::{CurrencyState, HouseholdState};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;

/// C# `FinanceOrder.Labor`.
pub const ORDER: i32 = sim_order::LATE + 6;

/// `agents.labor`. `people` is scratch.
#[derive(Default)]
pub struct LaborMarketSystem {
    people: Vec<i64>,
}

impl System for LaborMarketSystem {
    fn id(&self) -> &'static str {
        "agents.labor"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let purses = ctx.world.get::<PurseState>();
        self.people.resize(purses.count(), 0);
        let config = &ctx.services.database.config;
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let mark = ctx.world.probe().timer();
        let paid = run_payroll(
            &mut ctx.world,
            ctx.services.get::<NodeTable>(),
            config.labor_weekly_wage,
            Some(&mut Conversion {
                budget: &mut budget,
                fee_rate: config.exchange_fee,
            }),
            Some(config.labor_forced_dismissal_weeks),
        );
        ctx.world.probe().stop("payroll/run_payroll", mark);
        budget.put_back(&mut ctx.world);
        ctx.services.get_mut::<MerchantTripStats>().spent_wages += paid;
        if ctx.clock().is_quarter_end() {
            self.update_employment(ctx);
        }
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        vec![LiveValue::new(
            "LaborMarketSystem.people",
            Written::QuarterClose,
            self.people.clone(),
        )]
    }
}

impl LaborMarketSystem {
    fn update_employment(&mut self, ctx: &mut SimContext) {
        let config = &ctx.services.database.config;
        self.people.fill(0);
        let purses = ctx.world.get::<PurseState>();
        let population = &ctx.world.get::<HouseholdState>().population;
        for (node, &p) in population.iter().enumerate() {
            self.people[purses.node_float[node] as usize] += p;
        }
        for p in 0..self.people.len() {
            let continent = ctx.world.get::<PurseState>().continent_of(p) as usize;
            let price_index = ctx.world.get::<CurrencyState>().price_index[continent];
            let labor = ctx.world.get_mut::<LaborState>();
            let spent = labor.quarter_spending[p];
            labor.quarter_spending[p] = 0;
            if self.people[p] <= 0 {
                continue;
            }
            let activity = Fx::from_ratio(spent, self.people[p]) / price_index;
            if labor.long_run_activity[p] <= 0 {
                labor.long_run_activity[p] = activity.raw();
                continue;
            }
            let long_run = Fx::from_raw(labor.long_run_activity[p]);
            let target = Fx::clamp(
                config.labor_base_employment * (activity / long_run),
                config.labor_min_employment,
                config.labor_max_employment,
            );
            let rate = labor.rate(p);
            labor.employment[p] = (rate + config.labor_response * (target - rate)).raw();
            labor.long_run_activity[p] =
                (long_run + config.labor_long_run_response * (activity - long_run)).raw();
        }
    }
}

/// The week's levy on merchants' own coins above a buffer, after every creditor's turn.
pub fn levy_surplus(ctx: &mut SimContext) {
    // A zero rate levies nothing (merchant plan Task 3): skip the loop.
    if ctx.services.database.config.labor_merchant_wage == Fx::ZERO
        || ctx.world.try_get::<LaborState>().is_none()
    {
        return;
    }
    let dues = list_levies(ctx);
    let config = &ctx.services.database.config;
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    for due in &dues {
        draw(world, due.row, due.coins);
    }
    let coins = |world: &WorldState, row: i32| world.get::<AgentTable>().cash[row as usize];
    let before: Vec<_> = dues.iter().map(|due| coins(world, due.row)).collect();
    let mut pooled = vec![vec![]; world.get::<PurseState>().nation_count];
    let mut spent = 0;
    for due in &dues {
        if let Some(wages) = pooled.get_mut(due.purse) {
            wages.push((due.row, due.coins));
            continue;
        }
        spent += transfer(
            world,
            Account::Merchant(due.row),
            Account::Households(due.node),
            due.coins,
            TransferKind::SurplusLevy,
        );
    }
    for (nation, wages) in pooled.iter_mut().enumerate() {
        if wages.is_empty() {
            continue;
        }
        let weights = nation_wage_weights(world, nodes, config, nation as i32);
        spent += pay_pooled_wages(world, wages, weights);
    }
    for (due, before) in dues.iter().zip(before) {
        if let Some(company) = due.company {
            let paid = before - coins(world, due.row);
            let book = &mut world.get_mut::<ContractTable>().partnership;
            book_move(book, company, due.row, paid, Purpose::Levy);
        }
    }
    ctx.services.get_mut::<MerchantTripStats>().spent_wages += spent;
}

struct LevyDue {
    row: i32,
    coins: i64,
    node: i32,
    purse: usize,
    /// Whose member pays it from its own capital.
    company: Option<i32>,
}

fn list_levies(ctx: &SimContext) -> Vec<LevyDue> {
    let (world, config) = (&ctx.world, &ctx.services.database.config);
    let nodes = ctx.services.get::<NodeTable>();
    let agents = world.get::<AgentTable>();
    let purses = world.get::<PurseState>();
    let labor = world.get::<LaborState>();
    let rich: Vec<_> = (0..agents.count())
        .zip(0..)
        .filter(|&(at, _)| agents.owner[at] == OWNER_NPC)
        .filter_map(|(at, row)| {
            let start = capital_start(config, ctx.seed(), row);
            let buffer = config.labor_merchant_buffer.mul_int(start);
            let above = coins_of(world, at) > buffer && !is_dormant(world, row);
            above.then(|| (at, row, buffer, payroll_employer(world, row)))
        })
        .collect();
    let members = rich.iter().filter(|(.., company)| company.is_some());
    let members = members.map(|&(_, row, ..)| Account::Merchant(row));
    let reader = AssetReader::new(world, nodes, &[], members);
    let mut dues = vec![];
    for (at, row, buffer, company) in rich {
        let own = match company {
            Some(_) => own_coins(world, &reader, row),
            None => coins_of(world, at),
        };
        let node = merchant_settles_at(nodes, agents.node[at], agents.home[at]);
        let purse = purses.node_float[node as usize] as usize;
        let due = config.labor_merchant_wage.mul_int((own - buffer).max(0));
        let coins = labor.rate(purse).mul_int(due).min(ready_coins(world, at));
        if coins > 0 {
            dues.push(LevyDue {
                row,
                coins,
                node,
                purse,
                company,
            });
        }
    }
    dues
}

/// A member's coins as far as they are its own capital; a direct hire has none.
fn own_coins(world: &WorldState, reader: &AssetReader, row: i32) -> i64 {
    let accounts = &world.get::<ContractTable>().partnership.accounts;
    accounts.get(&row).map_or(0, |account| {
        let assets = &reader.row(row);
        let figures = RowFigures { account, assets };
        figures.own_left().min(assets.coins)
    })
}

/// Match merchant contributions to the original pooled wage distribution in stable order.
fn pay_pooled_wages(
    world: &mut WorldState,
    wages: &mut Vec<(i32, i64)>,
    mut weights: Vec<(i32, i64)>,
) -> i64 {
    let total: i128 = weights.iter().map(|&(_, weight)| i128::from(weight)).sum();
    if total == 0 {
        wages.clear();
        return 0;
    }
    let budget: i64 = wages.iter().map(|&(_, amount)| amount).sum();
    let mut allocated = 0;
    for (_, weight) in &mut weights {
        *weight = (i128::from(budget) * i128::from(*weight) / total) as i64;
        allocated += *weight;
    }
    weights[0].1 += budget - allocated;

    let mut paid = 0;
    let mut payers = wages.drain(..).peekable();
    for (node, mut due) in weights {
        while due > 0 {
            let Some((merchant, left)) = payers.peek_mut() else {
                break;
            };
            let amount = due.min(*left);
            paid += transfer(
                world,
                Account::Merchant(*merchant),
                Account::Households(node),
                amount,
                TransferKind::SurplusLevy,
            );
            due -= amount;
            *left -= amount;
            if *left == 0 {
                payers.next();
            }
        }
    }
    paid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SimClock;
    use crate::economy::HouseholdCash;

    #[test]
    fn pooled_wages_keep_merchant_payers_and_original_rounding() {
        let mut world = WorldState::new();
        world.add(SimClock::new(42)).unwrap();
        world.add(HouseholdCash::new(2, 0)).unwrap();
        world
            .add(AgentTable {
                cash: vec![3, 2],
                ..Default::default()
            })
            .unwrap();
        let mut wages = vec![(0, 3), (1, 2)];

        assert_eq!(
            pay_pooled_wages(&mut world, &mut wages, vec![(0, 1), (1, 1)]),
            5
        );
        assert_eq!(world.get::<HouseholdCash>().cash, [3, 2]);
        assert_eq!(world.get::<AgentTable>().cash, [0, 0]);
        let records = world.journal.records();
        assert_eq!(records.len(), 2);
        assert_eq!(
            (records[0].payer, records[0].payee),
            (Account::Merchant(0), Account::Households(0))
        );
        assert_eq!(
            (records[1].payer, records[1].payee),
            (Account::Merchant(1), Account::Households(1))
        );
    }
}

#[cfg(test)]
#[path = "labor_market/levy_tests.rs"]
mod levy_tests;
