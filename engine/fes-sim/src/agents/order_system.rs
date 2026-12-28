//! `agents.orders` (C# `OrderSystem`, DEC-085): weekly the order book reserves what markets hold,
//! hands over what is due and drops orders too long unfilled; quarterly households order the
//! made-to-order luxuries they can afford.
use super::merchants::AgentTable;
use super::orders::{Funding, MerchantTripStats, OrderTable};
use crate::agents::intermediation::partnership::week::vehicle_delivered;
use crate::context::SimContext;
use crate::economy::pricing::demand::{cell_base, weekly, DemandParams};
use crate::economy::settlement::{
    check_market_receipts, clear_market_order, quote_with_funds, settle_market_purchase,
    MarketOrder,
};
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketStore};
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{release_order_cash, reserve_order_cash, Account, GoodsRecord};
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;
use fes_data::database::GameDatabase;

/// C# `FinanceOrder.Orders`.
pub const ORDER: i32 = sim_order::LATE + 23;
/// C# `OrderSystem.QuarterWeeks`.
pub const QUARTER_WEEKS: i32 = 13;

/// A merchant group collected a better vehicle (C# `MerchantVehicleBought`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MerchantVehicleBought {
    pub agent: i32,
    pub vehicle: u8,
}

/// Goods some facility makes with a method of the eras up to `era` (C# `OrderSystem._made`).
pub fn made_goods(db: &GameDatabase, era: u8) -> Vec<bool> {
    let mut made = vec![false; db.good_count()];
    for method in db.facilities.iter().flat_map(|def| def.methods_to(era)) {
        for line in &db.recipes[method.recipe].outputs {
            made[line.good.0 as usize] = true;
        }
    }
    made
}

/// `agents.orders`.
pub struct OrderSystem;

impl System for OrderSystem {
    fn id(&self) -> &'static str {
        "agents.orders"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let turn = ctx.turn();
        let db = &ctx.services.database;
        let nodes = ctx.services.get::<NodeTable>();
        if turn > 0 && turn % QUARTER_WEEKS == 0 {
            households_order(&mut ctx.world, db, nodes, turn);
        }
        let mut spent = 0i64;
        let lead = db.config.order_lead_weeks;
        let expiry = db.config.order_expiry_weeks;
        let orders = ctx.world.get::<OrderTable>();
        let mut priority: Vec<_> = (0..orders.count()).collect();
        priority.sort_unstable_by_key(|&r| (orders.placed_turn[r], orders.funding[r].id, r));
        let mut row_of_order: Vec<_> = (0..orders.count()).collect();
        let mut order_at_row = row_of_order.clone();
        for original in priority {
            let r = row_of_order[original];
            let nodes = ctx.services.get::<NodeTable>();
            if fund_legacy_order(&mut ctx.world, nodes, r, turn, expiry) {
                spent += advance_funded_order(ctx, r, turn, lead);
            }
            if ctx.world.get::<OrderTable>().count() < order_at_row.len() {
                remove_order_row(&mut order_at_row, &mut row_of_order, r);
            }
        }
        ctx.services.get_mut::<MerchantTripStats>().spent_vehicles += spent;
        Ok(())
    }
}

/// Drops row `r` by swapping the last row into it, and points that order at its new row.
fn remove_order_row(order_at_row: &mut Vec<usize>, row_of_order: &mut [usize], r: usize) {
    order_at_row.swap_remove(r);
    if let Some(&moved) = order_at_row.get(r) {
        row_of_order[moved] = r;
    }
}

/// Moves a funded order along; returns the vehicle spending of collecting it.
fn advance_funded_order(ctx: &mut SimContext, r: usize, turn: i32, lead: i32) -> i64 {
    let orders = ctx.world.get::<OrderTable>();
    if orders.funding[r].standing {
        fill_standing(ctx, r, turn);
    } else if orders.ready_turn[r] < 0 {
        reserve_goods(&mut ctx.world, r, turn, lead);
    } else if turn >= orders.ready_turn[r] {
        let nodes = ctx.services.get::<NodeTable>();
        let wear = ctx.services.database.config.merchant_vehicle_wear;
        return collect(&mut ctx.world, &mut ctx.events, (nodes, wear), r, turn);
    }
    0
}

fn buyer_account(world: &WorldState, buyer: i32, node: i32) -> Account {
    if buyer < 0 {
        Account::Households(world.household_account_node(node))
    } else {
        Account::Merchant(buyer)
    }
}

pub(crate) fn reserved_balances(world: &WorldState) -> impl Iterator<Item = (Account, i64)> + '_ {
    world
        .try_get::<OrderTable>()
        .into_iter()
        .flat_map(|orders| {
            orders
                .funding
                .iter()
                .enumerate()
                .filter(|(_, funding)| funding.amount > 0)
                .map(|(r, funding)| {
                    (
                        buyer_account(world, orders.buyer[r], orders.node[r]),
                        funding.amount,
                    )
                })
        })
}

fn order_currencies(
    world: &WorldState,
    nodes: &NodeTable,
    buyer: i32,
    node: i32,
    cell: usize,
) -> Option<(i32, i32)> {
    let markets = world.get::<MarketStore>();
    if buyer < -1 || (node as usize) >= nodes.count() || cell >= markets.cell_count() {
        return None;
    }
    let home = if buyer == -1 {
        world.household_account_node(node)
    } else {
        *world.get::<AgentTable>().home.get(buyer as usize)?
    };
    Some((
        *nodes.continent.get(home as usize)?,
        *nodes
            .continent
            .get(markets.market_for_cell(cell) as usize)?,
    ))
}

pub(crate) fn validate_orders(ctx: &SimContext) -> Result<(), SimError> {
    if let Some(orders) = ctx.world.try_get::<OrderTable>() {
        let nodes = ctx.services.get::<NodeTable>();
        for row in 0..orders.count() {
            let funding = orders.funding[row];
            let currencies = order_currencies(
                &ctx.world,
                nodes,
                orders.buyer[row],
                orders.node[row],
                orders.cell[row] as usize,
            );
            if currencies.is_none_or(|(buyer, market)| funding.id != 0 && buyer != market)
                || orders.vehicle[row] >= super::merchant_vehicles::COUNT
                || (funding.standing && orders.buyer[row] != -1)
            {
                return Err(SimError::Invalid(format!(
                    "Invalid buyer, market or vehicle reference for order {row}."
                )));
            }
        }
    }
    Ok(())
}

/// A standing household bid in local currency, matched against available lots every week.
/// The full maximum price is reserved at placement. The expiry turn is exclusive.
pub fn place_buy_order(
    ctx: &mut SimContext,
    node: i32,
    cell: i32,
    quantity: i32,
    limit: i32,
    expires: i32,
) -> Option<u64> {
    let turn = ctx.turn();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    if expires <= turn
        || !world.get::<OrderTable>().can_fund()
        || order_currencies(world, nodes, -1, node, cell as usize)
            .is_none_or(|(buyer, market)| buyer != market)
    {
        return None;
    }
    let payer = buyer_account(world, -1, node);
    let amount = i64::from(quantity) * i64::from(limit);
    if quantity <= 0 || limit <= 0 || !reserve_order_cash(world, payer, amount) {
        return None;
    }
    let orders = world.get_mut::<OrderTable>();
    let row = orders.count();
    orders.add(-1, node, cell, quantity, turn, 0);
    Some(orders.fund(
        row,
        Funding {
            id: 0,
            limit,
            expires,
            amount,
            standing: true,
        },
    ))
}

/// Cancel an order owned by `buyer` and release its remaining funds and any reserved stock.
pub fn cancel_buy_order(world: &mut WorldState, buyer: Account, id: u64) -> bool {
    let buyer = match buyer {
        Account::Households(node) if (node as usize) < world.get::<HouseholdCash>().cash.len() => {
            Account::Households(world.household_account_node(node))
        }
        _ => buyer,
    };
    let orders = world.get::<OrderTable>();
    let row = orders
        .funding
        .iter()
        .position(|funding| funding.id == id && id != 0);
    if let Some(row) =
        row.filter(|&r| buyer_account(world, orders.buyer[r], orders.node[r]) == buyer)
    {
        cancel_row(world, row);
        true
    } else {
        false
    }
}

/// Unwind a failing merchant operator's purchases before another operator takes its slot.
pub(crate) fn cancel_merchant_orders(world: &mut WorldState, merchant: i32) {
    let orders = world.get::<OrderTable>();
    if !orders.buyer.contains(&merchant) {
        #[cfg(feature = "testing")]
        assert!((0..orders.count()).all(|row| orders.buyer[row] != merchant));
        return;
    }
    let count = orders.count();
    for row in (0..count).rev() {
        if world.get::<OrderTable>().buyer[row] == merchant {
            cancel_row(world, row);
        }
    }
}

fn cancel_row(world: &mut WorldState, row: usize) {
    let orders = world.get::<OrderTable>();
    let amount = orders.funding[row].amount;
    let buyer = (amount > 0).then(|| buyer_account(world, orders.buyer[row], orders.node[row]));
    let (orders, markets) = world.get2_mut::<OrderTable, MarketStore>();
    markets
        .lots
        .release_order(orders.cell[row] as usize, row, orders.quantity[row]);
    remove_order(orders, markets, row);
    if let Some(buyer) = buyer {
        release_order_cash(world, buyer, amount);
    }
}

/// Only legacy rows lack a budget. Fund one before making any new commitment against it.
pub(super) fn fund_legacy_order(
    world: &mut WorldState,
    nodes: &NodeTable,
    r: usize,
    turn: i32,
    expiry: i32,
) -> bool {
    let orders = world.get::<OrderTable>();
    if orders.funding[r].id != 0 {
        return true;
    }
    let (buyer, node, cell) = (orders.buyer[r], orders.node[r], orders.cell[r] as usize);
    let expires = orders.placed_turn[r].saturating_add(expiry.max(1));
    if !orders.can_fund()
        || (turn >= expires && orders.ready_turn[r] < 0)
        || order_currencies(world, nodes, buyer, node, cell)
            .is_none_or(|(buyer, market)| buyer != market)
    {
        cancel_row(world, r);
        return false;
    }
    let limit = world.get::<MarketStore>().price[cell];
    let amount = i64::from(limit) * i64::from(orders.quantity[r]);
    let payer = buyer_account(world, buyer, node);
    if limit <= 0 || !reserve_order_cash(world, payer, amount) {
        cancel_row(world, r);
        return false;
    }
    world.get_mut::<OrderTable>().fund(
        r,
        Funding {
            id: 0,
            amount,
            limit,
            expires,
            standing: false,
        },
    );
    true
}

/// An order waiting for made-to-order units reserves them together.
fn reserve_goods(world: &mut WorldState, r: usize, turn: i32, lead: i32) {
    let orders = world.get::<OrderTable>();
    if turn >= orders.funding[r].expires {
        cancel_row(world, r);
        return;
    }
    let buyer = buyer_account(world, orders.buyer[r], orders.node[r]);
    let (orders, markets) = world.get2_mut::<OrderTable, MarketStore>();
    let cell = orders.cell[r] as usize;
    let quantity = orders.quantity[r];
    let price = markets.price[cell];
    if !(1..=orders.funding[r].limit).contains(&price) {
        return;
    }
    let fills = markets.quote_owned(cell, buyer, quantity);
    if fills.iter().map(|f| f.units).sum::<i32>() == quantity {
        markets.lots.reserve_order(cell, r, 0, fills);
        orders.ready_turn[r] = turn.saturating_add(lead);
    }
}

fn fill_standing(ctx: &mut SimContext, r: usize, turn: i32) {
    let world = &ctx.world;
    let orders = world.get::<OrderTable>();
    let funding = orders.funding[r];
    if turn >= funding.expires {
        cancel_row(&mut ctx.world, r);
        return;
    }
    let order = MarketOrder {
        buyer: buyer_account(world, orders.buyer[r], orders.node[r]),
        cell: orders.cell[r] as usize,
        units: orders.quantity[r],
        limit: funding.limit,
    };
    let Some(quote) = quote_with_funds(ctx, order, funding.amount) else {
        return;
    };
    let units = order.units - quote.unfilled;
    let released = i64::from(units) * i64::from(funding.limit);
    if order
        .buyer
        .spendable(world)
        .and_then(|held| held.checked_add(released))
        .is_none_or(|available| available < quote.buyer_debit)
    {
        return;
    }
    release_order_cash(&mut ctx.world, order.buyer, released);
    let fill = clear_market_order(ctx, MarketOrder { units, ..order })
        .expect("live market quote and its funds were held for settlement");
    assert_eq!(fill.unfilled, 0);
    let world = &mut ctx.world;
    let (orders, markets) = world.get2_mut::<OrderTable, MarketStore>();
    orders.quantity[r] -= units;
    orders.funding[r].amount -= released;
    if orders.quantity[r] == 0 {
        remove_order(orders, markets, r);
    }
    if let Account::Households(node) = order.buyer {
        world.get_mut::<HouseholdCash>().spent_year[node as usize] += fill.buyer_debit;
    }
}

fn remove_order(orders: &mut OrderTable, markets: &mut MarketStore, row: usize) {
    let last = orders.count() - 1;
    markets
        .lots
        .move_order(orders.cell[last] as usize, last, row);
    orders.remove_row_swap_back(row);
}

/// C# `Collect`; returns what a merchant group paid.
fn collect(
    world: &mut WorldState,
    events: &mut EventBus,
    (nodes, wear): (&NodeTable, fes_core::Fx),
    r: usize,
    turn: i32,
) -> i64 {
    let orders = world.get::<OrderTable>();
    let cell = orders.cell[r] as usize;
    let quantity = orders.quantity[r];
    let funding = orders.funding[r];
    let price = world.get::<MarketStore>().price[cell];
    if !(1..=funding.limit).contains(&price) {
        if turn >= funding.expires {
            cancel_row(world, r);
        }
        return 0;
    }
    let (buyer, node, vehicle) = (orders.buyer[r], orders.node[r], orders.vehicle[r]);
    let payer = buyer_account(world, buyer, node);
    let (orders, markets) = world.get2_mut::<OrderTable, MarketStore>();
    let (legacy, fills) = markets.lots.release_order(cell, r, quantity);
    let delivered = fills.iter().map(|f| f.units).sum::<i32>();
    remove_order(orders, markets, r);
    if legacy != 0
        || delivered < quantity
        || check_market_receipts(world, cell, price, &fills).is_none()
    {
        release_order_cash(world, payer, funding.amount);
        return 0;
    }
    assert!(world.get_mut::<MarketStore>().consume_owned(cell, &fills));
    release_order_cash(world, payer, funding.amount);
    let cost = settle_fills(world, cell, payer, price, turn, fills);
    let mut spent = 0;
    if let Account::Households(node) = payer {
        world.get_mut::<HouseholdCash>().spent_year[node as usize] += cost;
    } else {
        let agents = world.get_mut::<AgentTable>();
        let b = buyer as usize;
        spent = cost;
        if vehicle > agents.vehicle[b] {
            agents.vehicle[b] = vehicle;
            vehicle_delivered(world, buyer, cost);
            events.publish(MerchantVehicleBought {
                agent: buyer,
                vehicle,
            });
            // R7: a company taxpayer's row capitalizes the price and derecognizes the old book.
            let tax =
                crate::agents::intermediation::tax_books::account_currency(world, nodes, payer);
            if let Some(currency) = tax {
                crate::agents::intermediation::tax_books::buy_vehicle(
                    world, nodes, buyer, vehicle, cost, currency, wear,
                );
            }
        }
    }
    spent
}

fn settle_fills(
    world: &mut WorldState,
    cell: usize,
    buyer: Account,
    price: i32,
    turn: i32,
    fills: Vec<crate::economy::markets::LotFill>,
) -> i64 {
    let good = world.get::<MarketStore>().cell_good[cell];
    let mut cost = 0;
    for lot in fills {
        let value = i64::from(price) * i64::from(lot.units);
        settle_market_purchase(
            world,
            cell,
            GoodsRecord {
                seller: lot.owner,
                buyer,
                good,
                qty: i64::from(lot.units),
                value,
                turn,
            },
            lot,
        );
        cost += value;
    }
    cost
}

/// C# `HouseholdsOrder`.
fn households_order(world: &mut WorldState, db: &GameDatabase, nodes: &NodeTable, turn: i32) {
    let config = &db.config;
    let ask = Ask {
        db,
        demand: DemandParams::from_config(config),
        made: made_goods(db, db.last_era()),
        markets: world.get::<MarketStore>(),
        population: world.get::<HouseholdState>(),
    };
    let cash = world.get::<HouseholdCash>();
    let currency = world.get::<CurrencyState>();
    let mut added: Vec<(i32, i32, i32)> = Vec::new();
    for n in 0..nodes.count() {
        let share = cash.luxury_budget_factor(n, config.household_budget_weeks);
        if share <= 0 {
            continue;
        }
        let level = usize::from(nodes.level[n]);
        let start = ask.markets.market_cell_start[n] as usize;
        let end = start + ask.markets.market_cell_count[n] as usize;
        let index = currency.price_index[nodes.continent[n] as usize].raw();
        for c in start..end {
            let units = ask.units(n, level, index, c, share);
            if units > 0 {
                added.push((
                    n as i32,
                    c as i32,
                    MarketStore::clamp_to_non_negative_int(units),
                ));
            }
        }
    }
    for (n, c, units) in added {
        let orders = world.get_mut::<OrderTable>();
        let r = orders.count();
        orders.add(-1, n, c, units, turn, 0);
        fund_legacy_order(world, nodes, r, turn, config.order_expiry_weeks);
    }
}

struct Ask<'a> {
    db: &'a GameDatabase,
    demand: DemandParams,
    made: Vec<bool>,
    markets: &'a MarketStore,
    population: &'a HouseholdState,
}

impl Ask<'_> {
    /// Units a quarter the households of `n` order at cell `c`, or zero for goods not made to order.
    fn units(&self, n: usize, level: usize, index: i64, c: usize, share: i64) -> i64 {
        let config = &self.db.config;
        let def = &self.db.goods[self.markets.cell_good[c] as usize];
        let need = self.markets.need_of(def);
        if !def.traits.made_to_order || need <= 0 || !self.made[def.id.0 as usize] {
            return 0;
        }
        let (base, anchor) = cell_base(
            need,
            def.base_price,
            config.level_demand_weight[level].raw(),
            Fx::ONE_RAW,
            index,
        );
        let units = weekly(
            &self.demand,
            base,
            self.markets.price[c],
            anchor,
            Fx::ONE_RAW,
            self.population.necessity_weight(n, level, config).raw(),
            self.population.luxury_weight(n, level, config).raw(),
        )
        .units;
        Fx::round_shift(units.wrapping_mul(share)) * i64::from(QUARTER_WEEKS)
    }
}
