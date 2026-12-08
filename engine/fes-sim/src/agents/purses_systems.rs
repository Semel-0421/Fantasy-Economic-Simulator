//! `agents.household_spending` and `agents.home_surplus` (C# `HouseholdSpendingSystem` and
//! `HomeSurplusSystem`, `Agents/Purses.cs`): what households paid for consumption goes to the
//! traders' float of their nation, and what they made at home and did not eat goes to market.
use super::labor::LaborState;
use super::money_ledger::state_account;
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{
    record_goods, transfer, transfer_from_buffer, Account, GoodsRecord, Record, TransferKind,
};
use crate::world::{NodeBanks, NodeTable, WorldState};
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
        let turn = ctx.turn();
        let cash = ctx.world.get_mut::<HouseholdCash>();
        let mut spent = std::mem::take(&mut cash.spent);
        let sales = std::mem::take(&mut cash.consumption_sales);
        for (node, &amount) in spent.iter().enumerate() {
            cash.spent_year[node] += amount;
        }
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let opening = spent.clone();
        for sale in sales {
            settle_sale(&mut ctx.world, sale, turn, &mut spent);
        }
        for (node, amount) in spent.iter_mut().enumerate() {
            if *amount == 0 {
                continue;
            }
            let own = *amount;
            let desired = ctx.world.get::<HouseholdCash>().desired_necessity[node];
            let tax = luxury_tax(opening[node], desired, rate).min(own);
            let payer = Account::Households(node as i32);
            let payee = state_account(nodes, banks, node as i32);
            transfer_from_buffer(
                &mut ctx.world,
                Record {
                    payer,
                    payee,
                    amount: tax,
                    kind: TransferKind::Tax,
                    turn,
                },
                amount,
            );
            let purse = ctx.world.get::<PurseState>().node_float[node];
            transfer_from_buffer(
                &mut ctx.world,
                Record {
                    payer,
                    payee: Account::Float(purse),
                    amount: *amount,
                    kind: TransferKind::Purchase,
                    turn,
                },
                amount,
            );
            ctx.world.get_mut::<LaborState>().quarter_spending[purse as usize] += own;
        }
        let cash = ctx.world.get_mut::<HouseholdCash>();
        cash.spent = spent;
        cash.reach_in.fill(0);
        cash.reach_out.fill(0);
        Ok(())
    }
}

fn settle_sale(world: &mut WorldState, sale: ConsumptionSale, turn: i32, spent: &mut [i64]) {
    world
        .price_evidence
        .record_delivery(sale.buyer, sale.market, sale.good, sale.quantity);
    let purse = world.get::<PurseState>().node_float[sale.market as usize];
    let seller = Account::Float(purse);
    let buyer = Account::Households(sale.buyer);
    if sale.buyer != sale.market {
        let paid = transfer_from_buffer(
            world,
            Record {
                payer: buyer,
                payee: seller,
                amount: sale.value,
                kind: TransferKind::Purchase,
                turn,
            },
            &mut spent[sale.buyer as usize],
        );
        world.get_mut::<LaborState>().quarter_spending[purse as usize] += paid;
    }
    record_goods(
        world,
        GoodsRecord {
            seller,
            buyer,
            good: sale.good,
            qty: sale.quantity,
            value: sale.value,
            turn,
        },
    );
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
                consign_if_grown(ctx, node, cell);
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
    let purse = ctx.world.get::<PurseState>().node_float[node];
    let paid = transfer(
        &mut ctx.world,
        Account::Float(purse),
        Account::Households(node as i32),
        owed,
        TransferKind::Purchase,
    );
    ctx.world.get_mut::<MarketStore>().consigned_owed[cell] -= paid;
}

/// The surplus joins the market only up to `request.store_weeks` of the cell's weekly demand at
/// its last price step; the rest is eaten or spoiled at home: no goods are made, no coins move.
fn consign_if_grown(ctx: &mut SimContext, node: usize, cell: usize) {
    let grown = ctx.world.get::<HouseholdCash>().home_grown[cell];
    if grown <= 0 {
        return;
    }
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.home_grown[cell] = 0;
    let before_harvest = i64::from(cash.before_harvest.get(cell).copied().unwrap_or(grown));
    let weeks = i64::from(ctx.services.database.config.request_store_weeks);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cap = weeks * i64::from(markets.weekly_demand[cell]);
    let old = markets.consigned[cell];
    let room = (cap - old).max(0);
    let put = i64::from(grown).min(room);
    let good = markets.cell_good[cell];
    let price = markets.price[cell];
    if put > 0 {
        markets.consign(cell, put as i32);
        ctx.world
            .loss_evidence
            .consign(cell, old, put, before_harvest);
    }
    let left = i64::from(grown) - put;
    if left > 0 {
        let currency = ctx.services.get::<NodeTable>().continent[node] as usize;
        let rate = ctx.world.get::<CurrencyState>().exchange_rate[currency];
        ctx.world.loss_evidence.record(
            node as i32,
            good,
            crate::stats::losses::LossClass::UnclassifiedHomeSurplus,
            left,
            price,
            rate,
        );
    }
}
