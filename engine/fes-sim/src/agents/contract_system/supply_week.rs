//! The weekly supply pass (l.342): reconcile each contract's legs, dispatch the week's tender on a
//! carriage leg (R-43), and close a contract once it has stopped dispatching and nothing is left
//! in transit (V26).
use super::carriage_plan::{
    carrier_options, company_return_pending, CarrierOption, CompanyCalendar, DispatchCosts, Lane,
};
use super::payment::{record_supply_sale, SupplyPayment};
use super::{account, cash, mark_supply_closed, of_merchant, settled_price, SupplyContractBroken};
use crate::agents::contracts::ContractTable;
use crate::agents::intermediation::carriage::market_load::{
    commit_market_leg, market_leg_room, prepare_market_leg, MarketLeg,
};
use crate::agents::intermediation::carriage::{approved_terms, FreightAsk, Prospect};
use crate::agents::intermediation::{
    CarriageTerms, Debt, DebtKind, DeliveryTerm, Settlement, SettlementStatus, SupplyDispatch,
    SupplyTerms, TitleEvent,
};
use crate::context::SimContext;
use crate::economy::markets::LotFill;
use crate::economy::settlement::{
    acquisition_basis, clear_supply_spot, funded_units, quote_supply_spot, settle_market_purchase,
    take_purchase, MarketOrder,
};
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::{Account, GoodsRecord, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use fes_core::Fx;

/// One supply row's fixed terms, read once per pass.
#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub r: usize,
    pub id: i32,
    pub seller: i32,
    pub buyer: i32,
    pub from: usize,
    pub to: usize,
    pub from_node: i32,
    pub to_node: i32,
    pub weekly: i32,
    pub unit: i64,
    pub term: DeliveryTerm,
}

impl Row {
    pub(super) fn read(table: &ContractTable, r: usize) -> Self {
        let id = table.intermediation.supply_ids[r];
        Self {
            r,
            id,
            seller: table.seller[r],
            buyer: table.buyer[r],
            from: table.from_cell[r] as usize,
            to: table.to_cell[r] as usize,
            from_node: table.from_node[r],
            to_node: table.to_node[r],
            weekly: table.quantity[r],
            unit: table.unit_price[r],
            term: table.intermediation.supply[&id]
                .term
                .unwrap_or(DeliveryTerm::SupplierCarries),
        }
    }

    pub(super) fn carrying(&self) -> i32 {
        match self.term {
            DeliveryTerm::SupplierCarries => self.seller,
            DeliveryTerm::BuyerCarries => self.buyer,
        }
    }

    pub(super) fn currency(&self, ctx: &SimContext) -> i32 {
        node_currency(ctx.services.get::<NodeTable>(), self.to_node)
    }

    fn price_payment(&self, ctx: &SimContext) -> SupplyPayment {
        SupplyPayment::new(
            ctx,
            account(self.buyer),
            account(self.seller),
            self.currency(ctx),
        )
    }
}

fn supply_mut(world: &mut WorldState, id: i32) -> &mut SupplyTerms {
    world
        .get_mut::<ContractTable>()
        .intermediation
        .supply
        .get_mut(&id)
        .expect("supply row terms")
}

/// The terminal refund entry remains while a detailed company's booked return runs.
pub(super) fn finalized(terms: &SupplyTerms) -> bool {
    terms.closed_turn.is_some() && terms.settlements.last().is_some_and(|leg| leg.units == 0)
}

fn original_losses(terms: &CarriageTerms) -> i32 {
    terms.losses.iter().map(|loss| loss.units).sum()
}

/// Units of the row's legs neither accepted nor lost.
pub(super) fn in_transit(table: &ContractTable, id: i32) -> i32 {
    table.intermediation.supply[&id]
        .dispatch_schedule
        .iter()
        .map(|dispatch| {
            let terms = &table.intermediation.carriage[&dispatch.shipment];
            if terms.status == SettlementStatus::Closed {
                0
            } else {
                (terms.signed_units - terms.delivered_units - original_losses(terms)).max(0)
            }
        })
        .sum()
}

/// The advance drawn against `qty` delivered units.
pub(super) fn advance_draw(share: Fx, prepaid: i64, qty: i64, unit: i64) -> i64 {
    prepaid.min(share.mul_int(qty * unit)).max(0)
}

/// Update the transit counter. For supplier carriage, units that left transit this week without
/// being accepted were lost (V25): they stay due, so they rejoin the tender, or after expiry the
/// supplier's fault counter.
fn reconcile(world: &mut WorldState, row: Row, turn: i32, dispatching: bool) -> i32 {
    let now = in_transit(world.get::<ContractTable>(), row.id);
    let terms = supply_mut(world, row.id);
    let accepted: i32 = terms
        .settlements
        .iter()
        .filter(|settlement| settlement.turn == turn)
        .map(|settlement| settlement.units)
        .sum();
    let lost = (terms.in_transit_units - now - accepted).max(0);
    terms.in_transit_units = now;
    if row.term == DeliveryTerm::SupplierCarries && lost > 0 {
        if dispatching {
            world.get_mut::<ContractTable>().undelivered[row.r] += i64::from(lost);
        } else {
            terms.unoffered_units += lost;
        }
    }
    now
}

/// `agents.contracts` weekly supply pass, before new-year signing.
pub(super) fn run_week(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let mut ids = ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .supply_ids
        .clone();
    if ids.is_empty() {
        return;
    }
    ids.sort_unstable();
    let calendar = CompanyCalendar::rebuild(ctx, turn);
    let mut costs = DispatchCosts::default();
    for id in ids {
        let table = ctx.world.get::<ContractTable>();
        let r = table
            .intermediation
            .supply_ids
            .iter()
            .position(|&entry| entry == id)
            .unwrap();
        let terms = &table.intermediation.supply[&id];
        if finalized(terms) {
            if !company_return_pending(ctx, id) {
                ctx.world.get_mut::<ContractTable>().remove_row_swap_back(r);
            }
            continue;
        }
        let row = Row::read(table, r);
        let dispatching =
            turn < table.end_turn[r] && table.intermediation.supply[&row.id].closed_turn.is_none();
        let transit = reconcile(&mut ctx.world, row, turn, dispatching);
        if dispatching {
            dispatch(ctx, row, turn, &calendar, &mut costs);
        } else if transit == 0 {
            finish(ctx, row, turn);
            if !company_return_pending(ctx, id) {
                ctx.world.get_mut::<ContractTable>().remove_row_swap_back(r);
            }
        }
    }
    costs.record(ctx.world.probe());
}

/// What the seller can offer at the source: its titled lots, then spot lots it can afford.
fn foreign_procurement(ctx: &SimContext, row: Row) -> bool {
    let nodes = ctx.services.get::<NodeTable>();
    node_currency(nodes, account(row.seller).node(&ctx.world))
        != node_currency(nodes, row.from_node)
}

fn spot_order(ctx: &SimContext, row: Row, units: i32) -> MarketOrder {
    MarketOrder {
        buyer: account(row.seller),
        cell: row.from,
        units,
        limit: ctx.world.get::<MarketStore>().price[row.from],
    }
}

fn procurable(ctx: &SimContext, row: Row, budget: i64) -> i64 {
    let markets = ctx.world.get::<MarketStore>();
    let seller = account(row.seller);
    let buy = i64::from(markets.price[row.from].max(1));
    let own = i64::from(markets.owned_by(row.from, seller));
    if foreign_procurement(ctx, row) {
        let order = spot_order(ctx, row, i32::MAX);
        return own
            + quote_supply_spot(ctx, order, budget)
                .map_or(0, |quote| i64::from(order.units - quote.unfilled));
    }
    let spot = i64::from(markets.eligible_owned_units(row.from, seller, |_| true));
    own + spot.min(budget.max(0) / buy)
}

/// l.342 dispatch-time procurement: seller-titled source lots first, then spot purchases.
fn procure(ctx: &mut SimContext, row: Row, units: i32, turn: i32) -> Vec<LotFill> {
    let seller = account(row.seller);
    let markets = ctx.world.get_mut::<MarketStore>();
    let buy = i64::from(markets.price[row.from].max(1));
    let good = markets.cell_good[row.from];
    let mut lots = markets.withdraw_owned_with_basis(row.from, seller, units);
    let own_used = lots.iter().map(|lot| lot.units).sum::<i32>();
    let remaining = units - own_used;
    if remaining == 0 {
        return lots;
    }
    if foreign_procurement(ctx, row) {
        let order = spot_order(ctx, row, remaining);
        let quote = quote_supply_spot(ctx, order, cash(&ctx.world, row.seller))
            .expect("spot FX was screened with the supply dispatch");
        assert_eq!(quote.unfilled, 0);
        clear_supply_spot(ctx, order, &quote);
        let fx = ctx.world.get::<CurrencyState>();
        let mut gross = 0;
        let mut converted = 0;
        for mut lot in quote.fills {
            gross += i64::from(lot.units) * i64::from(quote.unit_price);
            let total = fx.convert(
                gross,
                quote.market_currency as usize,
                quote.buyer_currency as usize,
            );
            let purchase = GoodsRecord {
                seller: lot.owner,
                buyer: seller,
                good,
                qty: i64::from(lot.units),
                value: total - converted,
                turn,
            };
            converted = total;
            lot.basis = acquisition_basis(&ctx.world, purchase, lot.basis);
            lot.basis_currency = None;
            lot.owner = seller;
            lots.push(lot);
        }
        return lots;
    }
    let world = &mut ctx.world;
    let markets = world.get_mut::<MarketStore>();
    for mut lot in take_purchase(markets, row.from, seller, remaining) {
        let purchase = GoodsRecord {
            seller: lot.owner,
            buyer: seller,
            good,
            qty: i64::from(lot.units),
            value: i64::from(lot.units) * buy,
            turn,
        };
        settle_market_purchase(world, row.from, purchase, lot);
        lot.basis = acquisition_basis(world, purchase, lot.basis);
        lot.basis_currency = None;
        lot.owner = seller;
        lots.push(lot);
    }
    lots
}

/// The most freight at which the carrying side gains on `units`, in its own coins.
fn freight_worth(ctx: &SimContext, row: Row, units: i64) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    let fx = ctx.world.get::<CurrencyState>();
    let currency = row.currency(ctx) as usize;
    let margin = match row.term {
        DeliveryTerm::SupplierCarries => {
            let source = i64::from(ctx.world.get::<MarketStore>().price[row.from]);
            let from = node_currency(nodes, row.from_node) as usize;
            row.unit - fx.convert(source, from, currency)
        }
        DeliveryTerm::BuyerCarries => settled_price(ctx, row.to_node, row.to) - row.unit,
    };
    let own = node_currency(nodes, account(row.carrying()).node(&ctx.world));
    fx.convert(units * margin.max(0), currency, own as usize) - 1
}

/// The first carrier option whose row has room this week, with that room: the party's own rows,
/// then outside ones by the freight they settle for.
fn pick_carrier(
    costs: &mut DispatchCosts,
    ctx: &SimContext,
    row: Row,
    lane: Lane,
    booked: Option<i32>,
    calendar: &CompanyCalendar,
) -> Option<(CarrierOption, i32)> {
    let party = row.carrying();
    let mut options = carrier_options(costs, ctx, party, booked, lane, ctx.turn());
    let worth = freight_worth(ctx, row, i64::from(lane.units)).min(cash(&ctx.world, party));
    let settled = |ask: FreightAsk| ask.within(worth).unwrap_or(ask.least);
    options.sort_by_key(|option| (!option.own, settled(option.ask), option.row));
    options
        .into_iter()
        .filter(|option| booked.is_none() || option.own)
        .filter(|option| booked.is_some() || !matches!(option.carrier, Account::Merchant(_)))
        .filter(|option| calendar.allows(ctx, *option, lane, row.id))
        .find_map(|option| {
            let room = market_leg_room(ctx, &leg_for(row, option, 0, lane.good))?;
            (room > 0).then_some((option, room))
        })
}

fn leg_for(row: Row, option: CarrierOption, freight: i64, good: i32) -> MarketLeg {
    MarketLeg {
        shipper: account(row.carrying()),
        carrier: option.carrier,
        row: option.row,
        destination: row.to_node,
        good,
        unit_price: row.unit,
        freight,
        risk: Default::default(),
    }
}

fn freight_for(
    costs: &mut DispatchCosts,
    ctx: &SimContext,
    row: Row,
    lane: Lane,
    carrier: CarrierOption,
    units: i64,
) -> Option<FreightAsk> {
    if carrier.own || units == 0 {
        return Some(FreightAsk::at_cost(0));
    }
    costs.cost(
        ctx,
        Prospect {
            shipper: account(row.carrying()),
            row: carrier.row,
            origin: lane.origin,
            destination: lane.destination,
            good: lane.good,
            units: units as i32,
            unit_value: lane.unit_value,
            own: false,
        },
    )
}

struct DispatchPlan {
    offered: i64,
    units: i32,
    freight: i64,
    unpaid: i32,
}

/// The largest load that is paid for at its carrier's least freight. The contract stands whatever
/// it brings: only the price above the least gives way, to what the carrying side can pay and to
/// its gain (T1).
fn plan_load(
    costs: &mut DispatchCosts,
    ctx: &SimContext,
    row: Row,
    lane: Lane,
    tender: i64,
    guard: i64,
    carrier: Option<(CarrierOption, i32)>,
) -> DispatchPlan {
    let seller_cash = cash(&ctx.world, row.seller);
    let offered = tender.min(procurable(ctx, row, seller_cash));
    let Some((carrier, room)) = carrier else {
        return DispatchPlan {
            offered,
            units: 0,
            freight: 0,
            unpaid: 0,
        };
    };
    let max = offered.min(i64::from(room)).min(guard);
    let mut ask_for = |qty| freight_for(costs, ctx, row, lane, carrier, qty);
    let settle = |ask: Option<FreightAsk>, units, pays: &dyn Fn(i64) -> bool| {
        let ask = ask.expect("quoted supply freight");
        let worth = freight_worth(ctx, row, units);
        let agreed = ask.agreed(|freight| freight <= worth && pays(freight));
        agreed.unwrap_or(ask.least)
    };
    if row.term == DeliveryTerm::SupplierCarries {
        let pays = |qty, freight| {
            freight <= seller_cash && qty <= procurable(ctx, row, seller_cash - freight)
        };
        let units = funded_units(max, |qty| {
            ask_for(qty).is_some_and(|ask| pays(qty, ask.least))
        });
        let freight = settle(ask_for(units), units, &|freight| pays(units, freight));
        return DispatchPlan {
            offered: tender.min(procurable(ctx, row, seller_cash - freight)),
            units: units as i32,
            freight,
            unpaid: 0,
        };
    }

    let prepaid = ctx.world.get::<ContractTable>().prepaid[row.r];
    let share = ctx.services.database.config.contract_deposit_share;
    let buyer_cash = cash(&ctx.world, row.buyer).max(0);
    let payment = row.price_payment(ctx);
    let price = |qty| qty * row.unit - advance_draw(share, prepaid, qty, row.unit);
    let cash_funded = funded_units(max, |qty| {
        ask_for(qty).is_some_and(|ask| {
            ask.least <= buyer_cash && payment.affordable_amount(price(qty), buyer_cash - ask.least)
        })
    });
    let pays =
        |qty, freight| freight <= buyer_cash && payment.fits(ctx, price(qty), buyer_cash - freight);
    let units = funded_units(cash_funded, |qty| {
        ask_for(qty).is_some_and(|ask| pays(qty, ask.least))
    });
    let units = if payment.has_principals(price(units)) {
        units
    } else {
        funded_units(units, |qty| price(qty) == 0)
    };
    DispatchPlan {
        offered,
        units: units as i32,
        freight: settle(ask_for(units), units, &|freight| pays(units, freight)),
        unpaid: (max - cash_funded) as i32,
    }
}

/// One week's tender: new units plus the rolled-over remainder (l.342).
fn dispatch(
    ctx: &mut SimContext,
    row: Row,
    turn: i32,
    calendar: &CompanyCalendar,
    costs: &mut DispatchCosts,
) {
    let table = ctx.world.get_mut::<ContractTable>();
    table.undelivered[row.r] += i64::from(row.weekly);
    let tender = table.undelivered[row.r];
    let booked = table.intermediation.supply[&row.id].linked_shipment;
    let transit = i64::from(table.intermediation.supply[&row.id].in_transit_units);
    let markets = ctx.world.get::<MarketStore>();
    let good = markets.cell_good[row.from];
    let guard = (i64::from(markets.consign_room(row.to)) - transit).max(0);
    let lane = Lane {
        origin: row.from_node,
        destination: row.to_node,
        good,
        units: tender.min(i64::from(i32::MAX)) as i32,
        unit_value: row.unit,
    };
    let mark = ctx.world.probe().timer();
    let carrier = pick_carrier(costs, ctx, row, lane, booked, calendar);
    let plan = plan_load(costs, ctx, row, lane, tender, guard, carrier);
    ctx.world.probe().stop("contracts/dispatch_pricing", mark);
    let dispatched = carrier.filter(|_| plan.units > 0).map_or(0, |(option, _)| {
        send(ctx, row, option, plan.units, plan.freight, good)
    });
    let table = ctx.world.get_mut::<ContractTable>();
    table.undelivered[row.r] = tender - i64::from(dispatched);
    let terms = table.intermediation.supply.get_mut(&row.id).unwrap();
    terms.unoffered_units = (tender - plan.offered).max(0) as i32;
    terms.offered_unsent_units = (plan.offered - i64::from(dispatched)).max(0) as i32;
    if plan.unpaid > 0 && dispatched == plan.units {
        let units = plan.unpaid;
        terms.offered_unsent_units -= units;
        terms.closed_turn = Some(turn);
        let prepaid = table.prepaid[row.r];
        let share = ctx.services.database.config.contract_deposit_share;
        let value = i64::from(units) * row.unit;
        ctx.events.publish(SupplyContractBroken {
            seller: row.seller,
            buyer: row.buyer,
            responsible: row.buyer,
            undelivered: i64::from(units),
            unpaid: value - advance_draw(share, prepaid, i64::from(units), row.unit),
        });
    }
}

/// Procure, pass title for buyer carriage, and sign the leg. Returns the units in transit.
fn send(
    ctx: &mut SimContext,
    row: Row,
    option: CarrierOption,
    units: i32,
    freight: i64,
    good: i32,
) -> i32 {
    let turn = ctx.turn();
    let mut leg = leg_for(row, option, freight, good);
    leg.risk = approved_terms(&ctx.services.database.config);
    let nodes = ctx.services.get::<NodeTable>();
    let principal = node_currency(nodes, leg.shipper.node(&ctx.world)) as usize;
    leg.unit_price =
        ctx.world
            .get::<CurrencyState>()
            .convert(row.unit, row.currency(ctx) as usize, principal);
    let Ok(prepared) = prepare_market_leg(ctx, &leg, units) else {
        return 0;
    };
    let mut lots = procure(ctx, row, units, turn);
    if row.term == DeliveryTerm::BuyerCarries {
        lots = pass_title(ctx, row, lots, good);
    }
    let id = commit_market_leg(ctx, prepared, lots);
    let terms = supply_mut(&mut ctx.world, row.id);
    terms.dispatch_schedule.push(SupplyDispatch {
        shipment: id,
        dispatch_turn: turn,
        units,
    });
    terms.in_transit_units += units;
    if row.term == DeliveryTerm::BuyerCarries {
        for event in terms.title_events.iter_mut().filter(|event| event.lot < 0) {
            event.lot = id;
        }
    }
    units
}

/// Buyer carriage: settle price and advance on the dispatched units and retitle them.
fn pass_title(ctx: &mut SimContext, row: Row, lots: Vec<LotFill>, good: i32) -> Vec<LotFill> {
    let turn = ctx.turn();
    let share = ctx.services.database.config.contract_deposit_share;
    let (seller, buyer) = (account(row.seller), account(row.buyer));
    let units: i64 = lots.iter().map(|lot| i64::from(lot.units)).sum();
    let prepaid = ctx.world.get::<ContractTable>().prepaid[row.r];
    let draw = advance_draw(share, prepaid, units, row.unit);
    let payment = units * row.unit - draw;
    let paid = row
        .price_payment(ctx)
        .pay(ctx, payment, TransferKind::Purchase);
    assert_eq!(paid, payment, "buyer funding was tested");
    let mut out = Vec::with_capacity(lots.len());
    let currency = row.currency(ctx);
    for mut lot in lots {
        let sale = GoodsRecord {
            seller,
            buyer,
            good,
            qty: i64::from(lot.units),
            value: i64::from(lot.units) * row.unit,
            turn,
        };
        lot.basis = record_supply_sale(ctx, sale, lot.basis, lot.basis_currency, currency);
        lot.basis_currency = None;
        lot.owner = buyer;
        out.push(lot);
    }
    let table = ctx.world.get_mut::<ContractTable>();
    table.prepaid[row.r] -= draw;
    let terms = table.intermediation.supply.get_mut(&row.id).unwrap();
    terms.advance_applied += draw;
    terms.settled_units += units as i32;
    terms.settlements.push(Settlement {
        turn,
        currency,
        units: units as i32,
        payment,
        refund: 0,
        damages: 0,
        penalty: 0,
    });
    terms.title_events.push(TitleEvent {
        turn,
        lot: -1,
        owner: buyer,
        units: units as i32,
    });
    out
}

/// V26: once dispatch has stopped and nothing is in transit, name the fault per counter, refund
/// the remaining advance once (keeping any shortfall as a claim) and remove the row.
fn finish(ctx: &mut SimContext, row: Row, turn: i32) {
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.supply[&row.id];
    let faults = [
        (row.seller, terms.unoffered_units),
        (row.carrying(), terms.offered_unsent_units),
    ];
    for (responsible, units) in faults {
        if units > 0 {
            ctx.events.publish(SupplyContractBroken {
                seller: row.seller,
                buyer: row.buyer,
                responsible,
                undelivered: i64::from(units),
                unpaid: 0,
            });
        }
    }
    refund_once(ctx, row, turn);
}

/// A bankrupt merchant's contracts end at once, whichever side it is on. What it holds of an advance
/// becomes its debt; units under way are settled when they arrive.
pub(crate) fn close_supply_of(ctx: &mut SimContext, merchant: i32) {
    let (party, turn) = (of_merchant(merchant), ctx.turn());
    for r in (0..ctx.world.get::<ContractTable>().count()).rev() {
        let table = ctx.world.get::<ContractTable>();
        let row = Row::read(table, r);
        let terms = &table.intermediation.supply[&row.id];
        if (row.seller != party && row.buyer != party) || finalized(terms) {
            continue;
        }
        if terms.closed_turn.is_none() {
            let undelivered = table.undelivered[r];
            ctx.events.publish(SupplyContractBroken {
                seller: row.seller,
                buyer: row.buyer,
                responsible: party,
                undelivered,
                unpaid: 0,
            });
        }
        if row.seller == party {
            owe_advance(ctx, row, turn);
        }
        if in_transit(ctx.world.get::<ContractTable>(), row.id) > 0 {
            mark_supply_closed(ctx.world.get_mut::<ContractTable>(), r, turn);
            continue;
        }
        refund_once(ctx, row, turn);
        if !company_return_pending(ctx, row.id) {
            ctx.world.get_mut::<ContractTable>().remove_row_swap_back(r);
        }
    }
}

/// The rest of the advance becomes a claim on the seller, paid at its rank.
fn owe_advance(ctx: &mut SimContext, row: Row, turn: i32) {
    let currency = row.currency(ctx);
    let table = ctx.world.get_mut::<ContractTable>();
    let advance = std::mem::take(&mut table.prepaid[row.r]);
    if advance > 0 {
        let debt = advance_refund(row, (currency, turn), advance);
        table.intermediation.debts.push(debt);
    }
}

fn advance_refund(row: Row, (currency, turn): (i32, i32), outstanding: i64) -> Debt {
    let debtor = account(row.seller);
    Debt {
        debtor,
        creditor: account(row.buyer),
        currency,
        kind: DebtKind::AdvanceRefund,
        accrual_turn: turn,
        row: match debtor {
            Account::Merchant(row) => Some(row),
            _ => None,
        },
        outstanding,
    }
}

fn refund_once(ctx: &mut SimContext, row: Row, turn: i32) {
    let (debtor, creditor) = (account(row.seller), account(row.buyer));
    let promised = ctx.world.get::<ContractTable>().prepaid[row.r];
    let currency = row.currency(ctx);
    let refund = SupplyPayment::new(ctx, debtor, creditor, currency).pay(
        ctx,
        promised,
        TransferKind::Withdraw,
    );
    let table = ctx.world.get_mut::<ContractTable>();
    table.prepaid[row.r] = 0;
    let terms = table.intermediation.supply.get_mut(&row.id).unwrap();
    terms.pending_legacy_close = false;
    terms.closed_turn.get_or_insert(turn);
    terms.settlements.push(Settlement {
        turn,
        currency,
        units: 0,
        payment: 0,
        refund,
        damages: 0,
        penalty: 0,
    });
    if refund < promised {
        let debt = advance_refund(row, (currency, turn), promised - refund);
        table.intermediation.debts.push(debt);
    }
}
