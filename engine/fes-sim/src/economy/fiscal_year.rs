//! The fiscal year end (Plan 4c, spec V0, V2, V2a): at the end of the year's last turn, after the
//! last wallet movement of week 51 (the company tax settled in `finish_turn`), the snapshot each
//! nation's credibility is stepped from at the new year, before that year's mint.
use super::credibility::Credibility;
use crate::agents::credit_system::{state_debt, state_debt_limit};
use crate::agents::money_ledger::state_excess;
use crate::agents::BankState;
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable};

/// Face of the state bonds over the limit, permille, at most 1000; 0 when the limit is 0 (V2).
pub fn debt_ratio(debt: i64, limit: i64) -> i64 {
    if limit <= 0 {
        return 0;
    }
    (i128::from(debt.max(0)) * 1000 / i128::from(limit)).min(1000) as i64
}

/// Takes the year-end snapshot in week 51; called by `finish_turn` once every wallet payment of
/// the turn is made.
pub(crate) fn snapshot_year_end(ctx: &mut SimContext) {
    if ctx.clock().week() != 51 || ctx.world.try_get::<Credibility>().is_none() {
        return;
    }
    let s = &ctx.services;
    let (Some(nodes), Some(banks)) = (s.try_get::<NodeTable>(), s.try_get::<NodeBanks>()) else {
        return;
    };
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
}
