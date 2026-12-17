//! A group that spent too many weeks below zero is replaced by a new one at its home (C#
//! `ArbitrageMerchantBehavior.GoBankrupt`, DEC-011).
use super::{capital_start, AgentTable, NodeMemory, VEHICLE_PACK};
use crate::agents::bank_seizure::{dealer_bid, DealerBid};
use crate::agents::intermediation::{custody, tax_books};
use crate::agents::{
    BillTable, CargoTable, ContractTable, IncomeTaxState, MerchantGenetics, MerchantTripStats,
    NpcLoanTable,
};
use crate::context::SimContext;
use crate::economy::settlement::{
    acquisition_basis, note_inventory_sale_cost, settle_funded_purchase,
};
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::{transfer, Account, GoodsRecord, TransferKind};
use crate::world::NodeTable;
use fes_core::det::det_hash;
use fes_core::DetRandom;
use std::sync::Arc;
use titles::PassTitles;

mod titles;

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

/// One row on its own (tests); a pass over many rows goes through `go_bankrupt_all`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn go_bankrupt(ctx: &mut SimContext, a: usize) {
    go_bankrupt_in(ctx, a, &mut PassTitles::default());
}

/// The rows in order, sharing one walk of the shelf's merchant titles.
pub(super) fn go_bankrupt_all(ctx: &mut SimContext, rows: impl IntoIterator<Item = usize>) {
    let mut titles = PassTitles::default();
    for a in rows {
        go_bankrupt_in(ctx, a, &mut titles);
    }
}

fn go_bankrupt_in(ctx: &mut SimContext, a: usize, titles: &mut PassTitles) {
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
    let unsettled = |ctx: &mut SimContext| {
        ctx.timed("merchants/bankruptcies/unsettled", |ctx| {
            has_unsettled_business(ctx, merchant)
        })
    };
    if unsettled(ctx)
        || !ctx.timed("merchants/bankruptcies/custody_close", |ctx| {
            custody::close(ctx, merchant)
        })
    {
        count(ctx, Counter::BankruptUnsettled);
        return;
    }
    if unsettled(ctx)
        || ctx.timed("merchants/bankruptcies/remaining_assets", |ctx| {
            list_remaining_assets(ctx, a)
        })
        || ctx.timed("merchants/bankruptcies/has_title", |ctx| {
            titles.has_title(ctx, merchant)
        })
    {
        count(ctx, Counter::BankruptAssets);
        return;
    }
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
    let nodes = ctx.services.get::<NodeTable>();
    tax_books::dispose_vehicle(&mut ctx.world, nodes, merchant);
    ctx.events.publish(MerchantBankrupt {
        merchant: a as i32,
        turn,
    });
    true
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
        || contracts.intermediation.shipments.values().any(|shipment| {
            shipment.carrying_row == merchant && shipment.direct_facility().is_some()
        })
}

fn list_remaining_assets(ctx: &mut SimContext, a: usize) -> bool {
    let merchant = a as i32;
    let agents = ctx.world.get::<AgentTable>();
    let node = agents.node[a];
    let vehicle = agents.vehicle[a];
    let holder = MERCHANT_HOLDER_BASE + merchant;
    let cargo = ctx.world.get::<CargoTable>().probed(ctx.world.probe());
    let cargo = cargo.collect(holder);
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
    let cargo = ctx.world.get::<CargoTable>().probed(ctx.world.probe());
    for (good, quantity) in cargo.collect_owned(holder) {
        list_cargo(ctx, a, good, quantity);
    }
    let nodes = ctx.services.get::<NodeTable>();
    if let Some(good) =
        crate::agents::merchant_vehicles::vehicle_good(&ctx.services.database, vehicle)
    {
        let market = ctx.world.get_mut::<crate::economy::MarketStore>();
        let listed =
            crate::agents::production::lines::find_nearest_market(nodes, market, node, good)
                .is_some_and(|(_, cell)| market.consign_owned(cell, owner, 1));
        if listed {
            ctx.world.get_mut::<AgentTable>().vehicle[a] = VEHICLE_PACK;
            // R7: listed at zero lot cost, the vehicle leaves the company-tax book here.
            tax_books::dispose_vehicle(&mut ctx.world, nodes, merchant);
        }
    }
    true
}

fn list_cargo(ctx: &mut SimContext, a: usize, good: i32, quantity: i32) {
    let nodes = ctx.services.get::<NodeTable>();
    let agents = ctx.world.get::<AgentTable>();
    let owner = Account::Merchant(a as i32);
    let holder = MERCHANT_HOLDER_BASE + a as i32;
    let node = agents.node[a];
    let home_currency = nodes.continent[agents.home[a] as usize];
    let Some((sale_node, cell)) = crate::agents::production::lines::find_nearest_market(
        nodes,
        ctx.world.get::<MarketStore>(),
        node,
        good,
    ) else {
        return;
    };
    let mut bid = (sale_node == node as usize)
        .then(|| estate_bid(ctx, a, cell, quantity))
        .flatten();
    let turn = ctx.turn();
    let same_currency = nodes.continent[sale_node] == home_currency;
    while let Some(lot) = ctx
        .world
        .get::<CargoTable>()
        .probed(ctx.world.probe())
        .first_lot(holder, good)
    {
        let mut units = lot
            .units
            .min(ctx.world.get::<MarketStore>().consign_room(cell));
        if units <= 0 {
            break;
        }
        let sale = bid.as_mut().filter(|bid| bid.units > 0).map(|bid| {
            units = units.min(bid.units);
            bid.units -= units;
            GoodsRecord {
                seller: owner,
                buyer: bid.buyer,
                good,
                qty: i64::from(units),
                value: i64::from(units) * bid.price,
                turn,
            }
        });
        let source_basis = lot.allocate(units).basis;
        let (title, basis) = match sale {
            Some(sale) => (
                sale.buyer,
                acquisition_basis(&ctx.world, sale, source_basis),
            ),
            None => (owner, source_basis.filter(|_| same_currency)),
        };
        let market = ctx.world.get_mut::<MarketStore>();
        if !market.consign_owned_at(cell, title, units, basis, None) {
            break;
        }
        if let Some(source) = lot.freight_source().filter(|&source| {
            source == crate::stats::freight::UNKNOWN_SOURCE
                || (source as usize) < market.market_count()
        }) {
            ctx.world.merchant_freight.record(
                turn,
                source,
                sale_node as i32,
                good,
                i64::from(units),
            );
        }
        ctx.world
            .get_mut::<CargoTable>()
            .take_with_basis(holder, good, units);
        if let Some(sale) = sale {
            note_inventory_sale_cost(&mut ctx.world, sale, home_currency, source_basis);
            settle_funded_purchase(&mut ctx.world, sale);
        }
    }
}

fn estate_bid(ctx: &SimContext, a: usize, cell: usize, quantity: i32) -> Option<DealerBid> {
    let agents = ctx.world.get::<AgentTable>();
    let mut bid = dealer_bid(
        &ctx.world,
        &ctx.services,
        &ctx.schedule,
        agents.node[a],
        cell,
        quantity,
    )?;
    let receivable = i64::MAX.saturating_sub(agents.cash[a]) / bid.price;
    bid.units = i64::from(bid.units).min(receivable) as i32;
    Some(bid)
}

#[cfg(test)]
mod tax_tests;
