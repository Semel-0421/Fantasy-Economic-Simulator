//! A group that spent too many weeks below zero is replaced by a new one at its home (C#
//! `ArbitrageMerchantBehavior.GoBankrupt`, DEC-011).
use super::exits::liquidation::settle_bankruptcy;
use super::exits::BankruptcyCause;
use super::{capital_start, AgentTable, NodeMemory};
use crate::agents::contract_system::close_supply_of;
use crate::agents::intermediation::custody;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::{ContractTable, IncomeTaxState, MerchantGenetics, MerchantTripStats};
use crate::context::SimContext;
use crate::probe::Counter;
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
    for (a, _) in rows {
        go_bankrupt_in(ctx, a, &mut titles);
    }
}

fn go_bankrupt_in(ctx: &mut SimContext, a: usize, titles: &mut BankruptTitles) {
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
            custody::retry_returns(ctx, merchant)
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
    // Until its replacement starts, the row stays on the list.
    let custody = &mut ctx.world.get_mut::<ContractTable>().custody;
    custody.pending_rows.insert(merchant, turn);
    if !returned || ctx.world.get::<AgentTable>().destination[a] >= 0 {
        count(ctx, Counter::BankruptUnsettled);
        return;
    }
    let titled = ctx.timed("merchants/bankruptcies/has_title", |ctx| {
        titles.has_title(ctx, merchant)
    });
    ctx.timed("merchants/bankruptcies/settle", |ctx| {
        settle_bankruptcy(ctx, merchant, titled)
    });
    let replaced = ctx.timed("merchants/bankruptcies/recapitalize", |ctx| {
        recapitalize(ctx, a)
    });
    let outcome = if replaced {
        Counter::BankruptRecapitalized
    } else {
        Counter::BankruptCashShort
    };
    count(ctx, outcome);
}

fn count(ctx: &SimContext, counter: Counter) {
    ctx.world.probe().count(counter, 1);
}

fn recapitalize(ctx: &mut SimContext, a: usize) -> bool {
    let merchant = a as i32;
    let db = Arc::clone(&ctx.services.database);
    let config = &db.config;
    let (seed, turn) = (ctx.seed(), ctx.turn());
    let agents = ctx.world.get::<AgentTable>();
    let (group, home, old_cash) = (agents.group[a], agents.home[a], agents.cash[a]);
    let start = capital_start(config, seed, a as i32);
    let cash_needed = start.saturating_sub(old_cash).max(0);
    if group < 0 || ctx.world.get::<crate::agents::GroupTable>().cash[group as usize] < cash_needed
    {
        return false;
    }
    crate::stats::statement_history::force_discovery(&mut ctx.world, &mut ctx.events, group);
    let w = &mut ctx.world;
    crate::economy::MarketStore::close_market_fee_account(w, Account::Merchant(merchant));
    let agents = w.get_mut::<AgentTable>();
    let lost = agents.load_cost[a];
    agents.load_cost[a] = 0;
    agents.hedge_floor[a] = 0;
    agents.hedge_bank[a] = -1;
    agents.node[a] = agents.home[a];
    agents.destination[a] = -1;
    agents.arrival_turn[a] = -1;
    ctx.services.get_mut::<MerchantTripStats>().lost_with_groups += lost;
    let nodes = ctx.services.get::<NodeTable>();
    let owner = Account::Group(group);
    let operator = Account::Merchant(merchant);
    if cash_needed > 0 {
        assert_eq!(
            transfer(
                &mut ctx.world,
                owner,
                operator,
                cash_needed,
                TransferKind::Transfer
            ),
            cash_needed
        );
    } else if old_cash > start {
        let residual = old_cash - start;
        assert_eq!(
            transfer(
                &mut ctx.world,
                operator,
                owner,
                residual,
                TransferKind::Transfer
            ),
            residual
        );
    }
    ctx.world
        .get_mut::<IncomeTaxState>()
        .restart_merchant(a, start);
    ctx.world
        .get_mut::<ContractTable>()
        .custody
        .pending_rows
        .remove(&merchant);
    let continent = nodes.continent[home as usize];
    let (agents, genetics) = ctx.world.get2_mut::<AgentTable, MerchantGenetics>();
    agents.memory[a] = NodeMemory::EMPTY;
    if config.merchant_traits_enabled {
        // The replacement is a new generation: its trait follows what has been working.
        genetics.record_bankruptcy(continent, agents.trait_id[a]);
        let stream = det_hash::of("agents.merchant_bankrupt");
        let mut rng = DetRandom::for_key(seed, turn, stream, a as i32, 0);
        agents.trait_id[a] = genetics.draw(&mut rng, continent, config.merchant_mutation_share);
    }
    ctx.events.publish(MerchantBankrupt {
        merchant: a as i32,
        turn,
    });
    true
}

#[cfg(test)]
mod tax_tests;
