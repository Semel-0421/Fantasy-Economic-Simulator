//! `economy.fiscal_year_end` (Plan 4c, spec V0, V2, V2a): in the year's last week, after every
//! system that pays from the wallet, the snapshot each nation's credibility is stepped from at the
//! new year, before that year's mint.
use super::credibility::Credibility;
use crate::agents::credit_system::{state_debt, state_debt_limit};
use crate::agents::money_ledger::state_excess;
use crate::agents::BankState;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::world::{NodeBanks, NodeTable};

/// After the credit system (`LATE + 28`), the policy system and merchant generation.
pub const ORDER: i32 = sim_order::LATE + 90;

/// Face of the state bonds over the limit, permille, at most 1000; 0 when the limit is 0 (V2).
pub fn debt_ratio(debt: i64, limit: i64) -> i64 {
    if limit <= 0 {
        return 0;
    }
    (i128::from(debt.max(0)) * 1000 / i128::from(limit)).min(1000) as i64
}

pub struct FiscalYearEndSystem;

impl System for FiscalYearEndSystem {
    fn id(&self) -> &'static str {
        "economy.fiscal_year_end"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.clock().week() != 51 || ctx.world.try_get::<Credibility>().is_none() {
            return Ok(());
        }
        let s = &ctx.services;
        let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
        let db = &s.database;
        let nations = ctx.world.get::<Credibility>().nation_count();
        for n in 0..nations {
            let nation = n as i32;
            let excess = state_excess(&ctx.world, nodes, banks, &db.config, nation);
            let wallet = ctx.world.get::<BankState>().reserve[n];
            let limit = state_debt_limit(&ctx.world, db, nodes, banks, nation);
            let ratio = debt_ratio(state_debt(&ctx.world, nation), limit);
            let cred = ctx.world.get_mut::<Credibility>();
            cred.year_end_excess[n] = excess;
            cred.year_end_target[n] = wallet - excess;
            cred.year_end_debt_ratio[n] = ratio;
            cred.behind_at_year_end[n] = cred.behind_now[n];
        }
        Ok(())
    }
}
