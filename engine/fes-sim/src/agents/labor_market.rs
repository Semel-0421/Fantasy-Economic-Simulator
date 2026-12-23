//! `agents.labor` (C# `LaborMarketSystem`, `Agents/LaborMarket.cs`): merchant groups pay wages
//! from their cash above working capital; each quarter the employment rate follows real spending.
use super::facilities::OWNER_NPC;
use super::intermediation::hiring::{run_payroll, Conversion};
use super::labor::LaborState;
use super::merchants::{capital_start, AgentTable};
use super::money_ledger::{merchant_settles_at, nation_wage_weights};
use super::orders::MerchantTripStats;
use super::purses::PurseState;
use crate::agents::merchants::exits::dormancy::is_dormant;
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

/// `agents.labor`. `wages` and `people` are scratch, cleared after use.
#[derive(Default)]
pub struct LaborMarketSystem {
    wages: Vec<Vec<(i32, i64)>>,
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
        self.wages.resize_with(purses.nation_count, Vec::new);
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
        self.pay_wages(ctx);
        if ctx.clock().is_quarter_end() {
            self.update_employment(ctx);
        }
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        assert!(self.wages.iter().all(Vec::is_empty), "pending wage entries");
        vec![LiveValue::new(
            "LaborMarketSystem.people",
            Written::QuarterClose,
            self.people.clone(),
        )]
    }
}

impl LaborMarketSystem {
    fn pay_wages(&mut self, ctx: &mut SimContext) {
        let config = &ctx.services.database.config;
        // A zero rate levies nothing (merchant plan Task 3): skip the loop.
        if config.labor_merchant_wage == Fx::ZERO {
            return;
        }
        let seed = ctx.seed();
        let nodes = ctx.services.get::<NodeTable>();
        let count = ctx.world.get::<AgentTable>().count();
        let mut spent = 0i64;
        for a in 0..count {
            if super::intermediation::hiring::payroll_employer(&ctx.world, a as i32).is_some() {
                continue;
            }
            let (owner, cash, node, home) = {
                let agents = ctx.world.get::<AgentTable>();
                (
                    agents.owner[a],
                    agents.cash[a],
                    agents.node[a],
                    agents.home[a],
                )
            };
            if owner != OWNER_NPC || is_dormant(&ctx.world, a as i32) {
                continue;
            }
            let buffer = config
                .labor_merchant_buffer
                .mul_int(capital_start(config, seed, a as i32));
            let excess = cash - buffer;
            if excess <= 0 {
                continue;
            }
            let node = merchant_settles_at(nodes, node, home);
            let (purse, nation_count) = {
                let purses = ctx.world.get::<PurseState>();
                (
                    purses.node_float[node as usize] as usize,
                    purses.nation_count,
                )
            };
            let rate = ctx.world.get::<LaborState>().rate(purse);
            let wage = rate
                .mul_int(config.labor_merchant_wage.mul_int(excess))
                .min(cash.max(0));
            if wage <= 0 {
                continue;
            }
            if purse < nation_count {
                self.wages[purse].push((a as i32, wage));
            } else {
                spent += transfer(
                    &mut ctx.world,
                    Account::Merchant(a as i32),
                    Account::Households(node),
                    wage,
                    TransferKind::SurplusLevy,
                );
            }
        }
        for (nation, wages) in self.wages.iter_mut().enumerate() {
            if wages.is_empty() {
                continue;
            }
            let weights = nation_wage_weights(&ctx.world, nodes, config, nation as i32);
            spent += pay_pooled_wages(&mut ctx.world, wages, weights);
        }
        ctx.services.get_mut::<MerchantTripStats>().spent_wages += spent;
    }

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
