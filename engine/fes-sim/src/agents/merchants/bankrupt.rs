//! A group that spent too many weeks below zero is replaced by a new one at its home (C#
//! `ArbitrageMerchantBehavior.GoBankrupt`, DEC-011).
use super::exits::liquidation::settle_bankruptcy;
use super::exits::{dormancy, waits, BankruptcyCause};
use super::{capital_start, AgentTable, NodeMemory};
use crate::agents::contract_system::close_supply_of;
use crate::agents::intermediation::custody;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::{
    ContractTable, GroupTable, IncomeTaxState, MerchantGenetics, MerchantTripStats,
};
use crate::context::SimContext;
use crate::probe::Counter;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::NodeTable;
use fes_core::det::det_hash;
use fes_core::DetRandom;
use std::sync::Arc;
use titles::BankruptTitles;

mod titles;

/// C# `CargoHolders.MerchantBase`.
pub const MERCHANT_HOLDER_BASE: i32 = 2 << 28;

/// A merchant group went bankrupt and was replaced (C# `MerchantBankrupt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MerchantBankrupt {
    pub merchant: i32,
    pub turn: i32,
}

/// The rows in order, sharing one walk of the shelf's merchant titles.
pub(crate) fn go_bankrupt_all(
    ctx: &mut SimContext,
    rows: impl IntoIterator<Item = (usize, BankruptcyCause)>,
) {
    let mut titles = BankruptTitles::default();
    for (a, cause) in rows {
        go_bankrupt_in(ctx, (a, cause), &mut titles);
    }
}

fn go_bankrupt_in(
    ctx: &mut SimContext,
    (a, cause): (usize, BankruptcyCause),
    titles: &mut BankruptTitles,
) {
    count(ctx, Counter::BankruptRows);
    // The old operator must receive its unsold inventory proceeds and settle its contracts.
    let merchant = a as i32;
    if ctx
        .world
        .get::<ContractTable>()
        .dismissals
        .get(&merchant)
        .is_some_and(|obligation| obligation.pending)
    {
        ctx.timed("merchants/bankruptcies/retry_returns", |ctx| {
            custody::retry_returns(ctx, merchant);
            if custody::company_estate_blocked(ctx, merchant) && !travels(ctx, a) {
                waits::custody_wait_ends(ctx, merchant);
            }
        });
        count(ctx, Counter::BankruptDismissal);
        return;
    }
    debug_assert!(
        payroll_employer(&ctx.world, merchant).is_none(),
        "a member's debts are its company's"
    );
    let turn = ctx.turn();
    if ctx
        .world
        .get::<ContractTable>()
        .custody
        .pending_rows
        .get(&merchant)
        == Some(&turn)
    {
        count(ctx, Counter::BankruptHeld);
        return;
    }
    ctx.timed("merchants/bankruptcies/end_lot", |ctx| {
        crate::agents::requests::settle::end_lot_of_bankrupt(&mut ctx.world, a)
    });
    ctx.timed("merchants/bankruptcies/cancel_orders", |ctx| {
        crate::agents::order_system::cancel_merchant_orders(&mut ctx.world, merchant)
    });
    ctx.timed("merchants/bankruptcies/close_supply", |ctx| {
        close_supply_of(ctx, merchant)
    });
    let returned = ctx.timed("merchants/bankruptcies/custody_close", |ctx| {
        custody::prepare_company_estate(ctx, merchant)
    });
    // Until it is settled, the row stays on the list.
    let custody = &mut ctx.world.get_mut::<ContractTable>().custody;
    custody.pending_rows.insert(merchant, turn);
    if travels(ctx, a) || !returned && !waits::custody_wait_ends(ctx, merchant) {
        count(ctx, Counter::BankruptUnsettled);
        return;
    }
    let titled = ctx.timed("merchants/bankruptcies/has_title", |ctx| {
        titles.has_title(ctx, merchant)
    });
    ctx.timed("merchants/bankruptcies/settle", |ctx| {
        settle_bankruptcy(ctx, merchant, titled)
    });
    ctx.timed("merchants/bankruptcies/recapitalize", |ctx| {
        MerchantExitStats::bankrupt(&mut ctx.world, cause);
        close_settled(ctx, a)
    });
}

fn travels(ctx: &SimContext, a: usize) -> bool {
    ctx.world.get::<AgentTable>().destination[a] >= 0
}

fn count(ctx: &SimContext, counter: Counter) {
    ctx.world.probe().count(counter, 1);
}

/// The settled row's debts have ended: it starts again, or rests until its group can pay for that.
fn close_settled(ctx: &mut SimContext, a: usize) {
    let merchant = a as i32;
    report_bankruptcy(ctx, a);
    let custody = &mut ctx.world.get_mut::<ContractTable>().custody;
    custody.pending_rows.remove(&merchant);
    waits::end_wait(&mut ctx.world, merchant);
    dormancy::note_bankruptcy(ctx, merchant);
    let outcome = if dormancy::try_restart(ctx, merchant) {
        Counter::BankruptRecapitalized
    } else {
        dormancy::enter_dormancy(ctx, merchant);
        Counter::BankruptCashShort
    };
    count(ctx, outcome);
}

/// What the failure means to others: its group's readers, the trip statistics and the traits.
fn report_bankruptcy(ctx: &mut SimContext, a: usize) {
    let (merchant, turn) = (a as i32, ctx.turn());
    let agents = ctx.world.get::<AgentTable>();
    let (group, home) = (agents.group[a], agents.home[a]);
    if group >= 0 {
        crate::stats::statement_history::force_discovery(&mut ctx.world, &mut ctx.events, group);
    }
    let w = &mut ctx.world;
    crate::economy::MarketStore::close_market_fee_account(w, Account::Merchant(merchant));
    let agents = w.get_mut::<AgentTable>();
    let lost = std::mem::take(&mut agents.load_cost[a]);
    agents.hedge_floor[a] = 0;
    agents.hedge_bank[a] = -1;
    ctx.services.get_mut::<MerchantTripStats>().lost_with_groups += lost;
    if ctx.services.database.config.merchant_traits_enabled {
        let continent = ctx.services.get::<NodeTable>().continent[home as usize];
        let (agents, genetics) = ctx.world.get2_mut::<AgentTable, MerchantGenetics>();
        genetics.record_bankruptcy(continent, agents.trait_id[a]);
    }
    ctx.events.publish(MerchantBankrupt { merchant, turn });
}

/// Starts the settled row again at home with its group's coins; false if the group is short of
/// them.
pub(super) fn restart(ctx: &mut SimContext, a: usize) -> bool {
    let db = Arc::clone(&ctx.services.database);
    let config = &db.config;
    let (seed, turn) = (ctx.seed(), ctx.turn());
    let agents = ctx.world.get::<AgentTable>();
    let (group, home, old_cash) = (agents.group[a], agents.home[a], agents.cash[a]);
    let start = capital_start(config, seed, a as i32);
    let needed = start.saturating_sub(old_cash);
    if group < 0 || ctx.world.get::<GroupTable>().cash[group as usize] < needed.max(0) {
        return false;
    }
    let (owner, operator) = (Account::Group(group), Account::Merchant(a as i32));
    let (payer, payee) = if needed > 0 {
        (owner, operator)
    } else {
        (operator, owner)
    };
    let amount = needed.abs();
    let paid = transfer(&mut ctx.world, payer, payee, amount, TransferKind::Transfer);
    assert_eq!(paid, amount, "the start of a merchant");
    let taxes = ctx.world.get_mut::<IncomeTaxState>();
    taxes.restart_merchant(a, start);
    let continent = ctx.services.get::<NodeTable>().continent[home as usize];
    let (agents, genetics) = ctx.world.get2_mut::<AgentTable, MerchantGenetics>();
    agents.send_home(a);
    agents.memory[a] = NodeMemory::EMPTY;
    if config.merchant_traits_enabled {
        // The replacement is a new generation: its trait follows what has been working.
        let stream = det_hash::of("agents.merchant_bankrupt");
        let mut rng = DetRandom::for_key(seed, turn, stream, a as i32, 0);
        agents.trait_id[a] = genetics.draw(&mut rng, continent, config.merchant_mutation_share);
    }
    true
}

#[cfg(test)]
mod tax_tests;
