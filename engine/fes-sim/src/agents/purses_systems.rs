//! `agents.household_spending` and `agents.home_surplus` (C# `HouseholdSpendingSystem` and
//! `HomeSurplusSystem`, `Agents/Purses.cs`): what households paid for consumption goes to the
//! actual sellers, and what they made at home and did not eat goes to market.
use super::labor::LaborState;
use super::money_ledger::state_account;
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::pricing::MarketReservations;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{
    record_goods, transfer_from_buffer, Account, GoodsRecord, Record, TransferKind,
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
        settle_spending(ctx, None);
        let cash = ctx.world.get_mut::<HouseholdCash>();
        cash.reach_in.fill(0);
        cash.reach_out.fill(0);
        Ok(())
    }
}

pub(crate) fn settle_spending(
    ctx: &mut SimContext,
    mut reservations: Option<&mut MarketReservations>,
) {
    let turn = ctx.turn();
    let rate = ctx.services.database.config.luxury_tax.raw();
    let cash = ctx.world.get_mut::<HouseholdCash>();
    if cash.consumption_sales.is_empty() {
        return;
    }
    let mut spent = std::mem::take(&mut cash.spent);
    let sales = std::mem::take(&mut cash.consumption_sales);
    let mut local = Vec::with_capacity(spent.len());
    let mut tax = Vec::with_capacity(spent.len());
    for (node, &amount) in spent.iter().enumerate() {
        cash.spent_year[node] += amount;
        let own = (amount - cash.reach_out[node]).max(0);
        local.push(own);
        tax.push(luxury_tax(amount, cash.desired_necessity[node], rate).clamp(0, own));
    }
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let mut domestic_tax = tax.clone();
    let sales: Vec<_> = sales
        .into_iter()
        .map(|sale| {
            let node = ctx.world.household_account_node(sale.buyer) as usize;
            let withheld = apportion_tax(sale, &mut local[node], &mut tax[node]);
            if sale.exchange.is_some() {
                domestic_tax[node] -= withheld;
            }
            (sale, node, withheld)
        })
        .collect();
    for (node, amount) in domestic_tax.into_iter().enumerate() {
        if amount > 0 {
            transfer_from_buffer(
                &mut ctx.world,
                Record {
                    payer: Account::Households(node as i32),
                    payee: state_account(nodes, banks, node as i32),
                    amount,
                    kind: TransferKind::Tax,
                    turn,
                },
                &mut spent[node],
            );
        }
    }
    for (sale, node, withheld) in sales {
        if sale.exchange.is_some() {
            reservations
                .as_deref_mut()
                .expect("cleared household FX reservations")
                .settle(
                    ctx,
                    sale,
                    Account::Households(node as i32),
                    &mut spent[node],
                    withheld,
                );
        } else {
            let continent = ctx.services.get::<NodeTable>().continent[sale.market as usize];
            settle_sale(
                &mut ctx.world,
                sale,
                turn,
                &mut spent[node],
                withheld,
                continent,
            );
        }
    }
    assert!(
        spent.iter().all(|&amount| amount == 0),
        "unsettled household sale"
    );
    ctx.world.get_mut::<HouseholdCash>().spent = spent;
}

/// Withhold from local receipts, carrying rounding remainders to the last sale.
fn apportion_tax(sale: ConsumptionSale, local: &mut i64, tax: &mut i64) -> i64 {
    if sale.buyer != sale.market || *local <= 0 {
        return 0;
    }
    let part = (i128::from(*tax) * i128::from(sale.value) / i128::from(*local)) as i64;
    *tax -= part;
    *local -= sale.value;
    part
}

fn settle_sale(
    world: &mut WorldState,
    sale: ConsumptionSale,
    turn: i32,
    reserve: &mut i64,
    tax: i64,
    continent: i32,
) {
    let purse = world.get::<PurseState>().node_float[sale.market as usize];
    let seller = sale.seller;
    let buyer = Account::Households(sale.buyer);
    let untaxed = sale.value - tax;
    let markets = world.get::<MarketStore>();
    let goods = GoodsRecord {
        seller,
        buyer,
        good: sale.good,
        qty: sale.quantity,
        value: sale.value,
        turn,
    };
    let paid = if markets.commission_enabled() || markets.has_storage_charges() {
        let cell = markets
            .try_find_cell(sale.market as usize, sale.good)
            .expect("cleared consumption market");
        crate::economy::settlement::cash_market_sale(
            world,
            cell,
            GoodsRecord {
                value: untaxed,
                ..goods
            },
            Some(reserve),
        )
    } else {
        let paid = transfer_from_buffer(
            world,
            Record {
                payer: buyer,
                payee: seller,
                amount: untaxed,
                kind: TransferKind::Purchase,
                turn,
            },
            reserve,
        );
        assert_eq!(paid, untaxed, "household purchase was fully reserved");
        paid
    };
    world.get_mut::<LaborState>().quarter_spending[purse as usize] += sale.value;
    world
        .price_evidence
        .record_delivery(sale.buyer, sale.market, sale.good, sale.quantity);
    world
        .journal
        .record_consignment_sale(sale.market, goods, paid, untaxed - paid);
    if let Some(group) = crate::stats::inventory::owner_group(world, seller) {
        world
            .journal
            .note_external_inventory(group, continent, sale.basis);
    }
    record_goods(world, goods);
    if matches!(seller, Account::Player(_)) && goods.value > 0 {
        world.journal.note_player_sale_costs([(
            goods.qty,
            sale.basis_currency
                .zip(sale.basis.and_then(|basis| basis.book_cost())),
        )]);
    }
}

/// Lists uneaten household produce under its owner's title.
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
                consign_if_grown(ctx, node, cell);
            }
        }
        Ok(())
    }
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
    let owner = Account::Households(ctx.world.household_account_node(node as i32));
    let markets = ctx.world.get_mut::<MarketStore>();
    let cap = weeks * i64::from(markets.weekly_demand[cell]);
    let old = i64::from(markets.owned_by(cell, owner)) + i64::from(markets.held_by(cell, owner));
    let room = (cap - old).clamp(0, i64::from(markets.consign_room(cell)));
    let put = i64::from(grown).min(room);
    let good = markets.cell_good[cell];
    let price = markets.price[cell];
    if put > 0 {
        assert!(markets.consign_owned(cell, owner, put as i32));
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
