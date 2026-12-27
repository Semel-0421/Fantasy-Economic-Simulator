//! The fiscal year end (Plan 4c, spec V0, V2, V2a): at the end of the year's last turn, after the
//! last wallet movement of week 51 (the company tax settled in `finish_turn`), the snapshot each
//! nation's credibility is stepped from at the new year, before that year's mint.
use super::credibility::Credibility;
use super::fiscal::Fiscal;
use super::fiscal_math::debt_ratio;
use crate::agents::credit_system::state_service_due;
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::BankState;
use crate::context::SimContext;
use crate::world::{NodeBanks, NodeTable};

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
        // V0 measures the wallet as it is, held or not.
        let excess = raw_state_excess(&ctx.world, nodes, banks, &db.config, nation);
        let wallet = ctx.world.get::<BankState>().reserve[n];
        // A7: yearly service over the pledged part of the `E` fixed at this year's end.
        let ratio = ctx.world.try_get::<Fiscal>().map_or(0, |fiscal| {
            let due = state_service_due(&ctx.world, &db.config, nation, &[]);
            debt_ratio(due, fiscal.expected[n], db.config.fiscal.pledge_permille)
        });
        let cred = ctx.world.get_mut::<Credibility>();
        cred.year_end_excess[n] = excess;
        cred.year_end_target[n] = wallet - excess;
        cred.year_end_debt_ratio[n] = ratio;
        cred.behind_at_year_end[n] = cred.behind_now[n];
    }
}
