//! A group that spent too many weeks below zero is replaced by a new one at its home (C#
//! `ArbitrageMerchantBehavior.GoBankrupt`, DEC-011).
use super::{capital_start, AgentTable, NodeMemory, VEHICLE_PACK};
use crate::agents::{
    BillTable, CargoTable, IncomeTaxState, MerchantGenetics, MerchantTripStats, NpcLoanTable,
};
use crate::context::SimContext;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::NodeTable;
use fes_core::det::det_hash;
use fes_core::DetRandom;
use std::sync::Arc;

/// C# `CargoHolders.MerchantBase`.
pub const MERCHANT_HOLDER_BASE: i32 = 2 << 28;
/// C# `NpcBorrowers.Merchant` base.
const MERCHANT_BORROWER_BASE: i32 = 1 << 28;

/// A merchant group went bankrupt and was replaced (C# `MerchantBankrupt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MerchantBankrupt {
    pub merchant: i32,
    pub turn: i32,
}

pub fn go_bankrupt(ctx: &mut SimContext, a: usize) {
    // The old operator must receive its unsold inventory proceeds and settle its contracts.
    let merchant = a as i32;
    crate::agents::requests::settle::end_lot_of_bankrupt(&mut ctx.world, a);
    crate::agents::order_system::cancel_merchant_orders(&mut ctx.world, merchant);
    if has_unsettled_business(ctx, merchant) {
        return;
    }
    if list_remaining_assets(ctx, a)
        || ctx
            .world
            .get::<crate::economy::MarketStore>()
            .has_title(Account::Merchant(merchant))
    {
        return;
    }
    let db = Arc::clone(&ctx.services.database);
    let config = &db.config;
    let (seed, turn) = (ctx.seed(), ctx.turn());
    let agents = ctx.world.get::<AgentTable>();
    let (group, home, old_cash) = (agents.group[a], agents.home[a], agents.cash[a]);
    let start = capital_start(config, seed, a as i32);
    let cash_needed = start.saturating_sub(old_cash).max(0);
    if group < 0 || ctx.world.get::<crate::agents::GroupTable>().cash[group as usize] < cash_needed
    {
        return;
    }
    crate::stats::statement_history::force_discovery(&mut ctx.world, &mut ctx.events, group);
    let w = &mut ctx.world;
    crate::economy::MarketStore::close_market_fee_account(w, Account::Merchant(merchant));
    let agents = w.get_mut::<AgentTable>();
    let lost = agents.load_cost[a];
    agents.load_cost[a] = 0;
    agents.hedge_floor[a] = 0;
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
    let continent = nodes.continent[home as usize];
    let (agents, genetics) = ctx.world.get2_mut::<AgentTable, MerchantGenetics>();
    agents.negative_cash_weeks[a] = 0;
    agents.memory[a] = NodeMemory::EMPTY;
    if config.merchant_traits_enabled {
        // The replacement is a new generation: its trait follows what has been working.
        genetics.record_bankruptcy(continent, agents.trait_id[a]);
        let stream = det_hash::of("agents.merchant_bankrupt");
        let mut rng = DetRandom::for_key(seed, turn, stream, a as i32, 0);
        agents.trait_id[a] = genetics.draw(&mut rng, continent, config.merchant_mutation_share);
    }
    agents.vehicle[a] = VEHICLE_PACK; // sold off with the old group
    ctx.events.publish(MerchantBankrupt {
        merchant: a as i32,
        turn,
    });
}

fn has_unsettled_business(ctx: &SimContext, merchant: i32) -> bool {
    let contracts = ctx.world.get::<crate::agents::ContractTable>();
    ctx.world
        .get::<NpcLoanTable>()
        .find(MERCHANT_BORROWER_BASE + merchant)
        .is_some()
        || ctx
            .world
            .get::<crate::agents::BillRoom>()
            .owes(Account::Merchant(merchant))
        || ctx.world.get::<BillTable>().holder.contains(&merchant)
        || contracts.buyer.contains(&!merchant)
        || contracts.seller.contains(&!merchant)
}

fn list_remaining_assets(ctx: &mut SimContext, a: usize) -> bool {
    let merchant = a as i32;
    let agents = ctx.world.get::<AgentTable>();
    let node = agents.node[a];
    let vehicle = agents.vehicle[a];
    let holder = MERCHANT_HOLDER_BASE + merchant;
    let cargo = ctx.world.get::<CargoTable>().collect(holder);
    if cargo.is_empty() && vehicle == VEHICLE_PACK {
        return false;
    }
    let home = agents.home[a];
    let nodes = ctx.services.get::<NodeTable>();
    if agents.destination[a] >= 0
        || nodes.continent[node as usize] != nodes.continent[home as usize]
    {
        return true;
    }
    let owner = Account::Merchant(merchant);
    let mut deliveries = Vec::new();
    for (good, _) in cargo {
        let (market, cargo) = ctx
            .world
            .get2_mut::<crate::economy::MarketStore, CargoTable>();
        let Some((sale_node, cell)) =
            crate::agents::production::lines::find_nearest_market(nodes, market, node, good)
        else {
            continue;
        };
        while let Some(lot) = cargo.first_lot(holder, good) {
            let units = lot.units.min(market.consign_room(cell));
            if units <= 0 {
                break;
            }
            let basis = lot
                .allocate(units)
                .basis
                .filter(|_| nodes.continent[sale_node] == nodes.continent[home as usize]);
            let listed = match basis {
                Some(basis) => market.consign_owned_with_basis(cell, owner, units, basis),
                None => market.consign_owned(cell, owner, units),
            };
            if !listed {
                break;
            }
            cargo.take_with_basis(holder, good, units);
            if let Some(source) = lot.freight_source().filter(|&source| {
                source == crate::stats::freight::UNKNOWN_SOURCE
                    || (source as usize) < market.market_count()
            }) {
                deliveries.push((source, sale_node as i32, good, i64::from(units)));
            }
        }
    }
    let turn = ctx.turn();
    for (source, destination, good, units) in deliveries {
        ctx.world
            .merchant_freight
            .record(turn, source, destination, good, units);
    }
    if let Some(good) =
        crate::agents::merchant_vehicles::vehicle_good(&ctx.services.database, vehicle)
    {
        let market = ctx.world.get_mut::<crate::economy::MarketStore>();
        let listed =
            crate::agents::production::lines::find_nearest_market(nodes, market, node, good)
                .is_some_and(|(_, cell)| market.consign_owned(cell, owner, 1));
        if listed {
            ctx.world.get_mut::<AgentTable>().vehicle[a] = VEHICLE_PACK;
        }
    }
    true
}
