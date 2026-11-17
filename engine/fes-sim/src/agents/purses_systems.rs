//! `agents.household_spending` and `agents.home_surplus` (C# `HouseholdSpendingSystem` and
//! `HomeSurplusSystem`, `Agents/Purses.cs`): what households paid for consumption goes to the
//! traders' float of their nation, and what they made at home and did not eat goes to market.
use super::labor::LaborState;
use super::money_ledger::to_state;
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::{HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::world::{NodeBanks, NodeTable};
use fes_core::Fx;

/// C# `HouseholdCash.LuxuryTax`: what a node paid beyond the week's necessities, taxed.
fn luxury_tax(spent: i64, desired_necessity: i64, rate_raw: i64) -> i64 {
    Fx::mul_int_raw((spent - desired_necessity).max(0), rate_raw)
}

/// `agents.household_spending`.
pub struct HouseholdSpendingSystem;

impl System for HouseholdSpendingSystem {
    fn id(&self) -> &'static str {
        "agents.household_spending"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Markets
    }

    fn order(&self) -> i32 {
        sim_order::LATE + 1
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let rate = ctx.services.database.config.luxury_tax.raw();
        let node_count = ctx.world.get::<HouseholdCash>().spent.len();
        // What a market sold up the chain goes to that market's float (economy-flow 13.1).
        for node in 0..node_count {
            let sold = std::mem::take(&mut ctx.world.get_mut::<HouseholdCash>().reach_in[node]);
            if sold == 0 {
                continue;
            }
            let float = ctx.world.get::<PurseState>().node_float[node] as usize;
            ctx.world.get_mut::<PurseState>().float[float] += sold;
            ctx.world.get_mut::<LaborState>().quarter_spending[float] += sold;
        }
        for node in 0..node_count {
            let (spent, desired_necessity, reach) = {
                let cash = ctx.world.get_mut::<HouseholdCash>();
                (
                    cash.spent[node],
                    cash.desired_necessity[node],
                    std::mem::take(&mut cash.reach_out[node]),
                )
            };
            if spent == 0 {
                continue;
            }
            // The own cells' share is what the luxury tax and this node's float see.
            let own = spent - reach;
            let tax = luxury_tax(spent, desired_necessity, rate).min(own);
            if tax > 0 {
                let nodes = ctx.services.get::<NodeTable>();
                let banks = ctx.services.get::<NodeBanks>();
                to_state(&mut ctx.world, nodes, banks, node as i32, tax);
            }
            let float = ctx.world.get::<PurseState>().node_float[node] as usize;
            ctx.world.get_mut::<PurseState>().float[float] += own - tax;
            ctx.world.get_mut::<LaborState>().quarter_spending[float] += own;
            let cash = ctx.world.get_mut::<HouseholdCash>();
            cash.spent_year[node] += spent;
            cash.spent[node] = 0;
        }
        Ok(())
    }
}

/// `agents.home_surplus`: the traders' float pays the households what their consigned units earned
/// when they sold (as far as it holds), then the households' uneaten home-grown goods go to their
/// market on consignment (economy-flow spec 12.2): the float pays nothing for them now.
pub struct HomeSurplusSystem;

impl System for HomeSurplusSystem {
    fn id(&self) -> &'static str {
        "agents.home_surplus"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Markets
    }

    fn order(&self) -> i32 {
        sim_order::LATE + 2
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let markets = ctx.world.get::<MarketStore>().market_count();
        for node in 0..markets {
            let (start, count) = {
                let m = ctx.world.get::<MarketStore>();
                (
                    m.market_cell_start[node] as usize,
                    m.market_cell_count[node] as usize,
                )
            };
            for cell in start..start + count {
                pay_owed(ctx, node, cell);
                consign_if_grown(ctx, cell);
            }
        }
        Ok(())
    }
}

/// The float pays the owed coins of the cell's households, no more than it holds; the rest waits.
fn pay_owed(ctx: &mut SimContext, node: usize, cell: usize) {
    let owed = ctx.world.get::<MarketStore>().consigned_owed[cell];
    if owed <= 0 {
        return;
    }
    let purses = ctx.world.get_mut::<PurseState>();
    let float_index = purses.node_float[node] as usize;
    let paid = owed.min(purses.float[float_index].max(0));
    if paid == 0 {
        return;
    }
    purses.float[float_index] -= paid;
    ctx.world.get_mut::<MarketStore>().consigned_owed[cell] -= paid;
    let nodes = ctx.services.get::<NodeTable>();
    let at = if nodes.absorbed() {
        nodes.core[node] as usize
    } else {
        node
    };
    ctx.world.get_mut::<HouseholdCash>().cash[at] += paid;
}

/// The surplus joins the market only up to `request.store_weeks` of the cell's weekly demand at
/// its last price step; the rest is eaten or spoiled at home: no goods are made, no coins move.
fn consign_if_grown(ctx: &mut SimContext, cell: usize) {
    let grown = ctx.world.get::<HouseholdCash>().home_grown[cell];
    if grown <= 0 {
        return;
    }
    ctx.world.get_mut::<HouseholdCash>().home_grown[cell] = 0;
    let weeks = i64::from(ctx.services.database.config.request_store_weeks);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cap = weeks * i64::from(markets.weekly_demand[cell]);
    let room = (cap - markets.consigned[cell]).max(0);
    let put = i64::from(grown).min(room);
    if put > 0 {
        markets.consign(cell, put as i32);
    }
}
