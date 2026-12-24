use super::payment::pay;
use super::{CarriageReturn, ClaimCause, Debt, DebtKind};
use crate::agents::intermediation::carriage::settlement::{
    deadline_damages, delay_penalty, freight_share,
};
use crate::agents::intermediation::partnership::purse::credit_freight;
use crate::agents::intermediation::{
    DeadlineValue, LoadingState, LossCause, Settlement, SettlementStatus,
};
use crate::agents::merchants::exits::estate::ClientGoods;
use crate::agents::ContractTable;
use crate::economy::settlement::exchange::{ExchangeBudget, FeePayer};
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::{Account, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::SimContext;

pub(super) fn agency_for_carriage(table: &ContractTable, id: i32) -> Option<i32> {
    table
        .intermediation
        .agencies
        .iter()
        .find_map(|(&agency, terms)| (terms.transport_contract == Some(id)).then_some(agency))
}

pub(super) fn begin_return(ctx: &mut SimContext, id: i32) {
    let turn = ctx.turn();
    let original_held = super::returns::Leg::new(ctx, id, false).held(ctx);
    let replacement_held = super::returns::Leg::new(ctx, id, true).held(ctx);
    let (claim_units, penalty) = record_liability(ctx, id, original_held);
    let table = ctx.world.get_mut::<ContractTable>();
    table.custody.returns.insert(
        id,
        CarriageReturn {
            close_turn: turn,
            original_held,
            replacement_held,
            original_returned: 0,
            replacement_returned: 0,
            claim_units,
        },
    );
    let terms = table.intermediation.carriage.get_mut(&id).unwrap();
    terms.penalty = penalty;
    terms.status = SettlementStatus::Closed;
    terms.closed_turn = Some(turn);
    if let Some(replacement) = &mut terms.replacement {
        replacement.status = SettlementStatus::Closed;
    }
    table
        .intermediation
        .shipments
        .retain(|_, shipment| shipment.contract != id);
}

fn missing_units(terms: &crate::agents::intermediation::CarriageTerms, original_held: i32) -> i32 {
    let raids = terms
        .losses
        .iter()
        .filter(|loss| loss.cause == LossCause::Raid)
        .map(|loss| loss.units)
        .sum::<i32>();
    let replaced = terms
        .replacement
        .as_ref()
        .filter(|extra| extra.cause != LossCause::Raid)
        .map_or(0, |extra| extra.delivered_units);
    (terms.signed_units
        - terms.delivered_units
        - original_held
        - raids
        - terms.allowance_units
        - replaced)
        .max(0)
}

fn record_liability(ctx: &mut SimContext, id: i32, original_held: i32) -> (i32, i64) {
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    let claim_units = missing_units(terms, original_held);
    let claim_currency = agency_for_carriage(table, id).map_or(terms.currency, |agency| {
        table.intermediation.agencies[&agency].currency
    });
    let valuation = (claim_units > 0).then(|| {
        table.detailed_carriage[&id]
            .deadline_value
            .clone()
            .unwrap_or_else(|| close_value(ctx, id, claim_currency))
    });
    let damages = valuation.as_ref().map_or(0, |value| {
        deadline_damages(claim_units, value).expect("custody damages fit the obligation ledger")
    });
    let penalty = delay_penalty(
        terms.freight,
        terms.risk.weekly_penalty_permille,
        progress.fault_weeks,
        LossCause::Late,
    );
    let damage_debt = Debt {
        debtor: terms.carrier,
        creditor: terms.owner,
        currency: claim_currency,
        kind: DebtKind::Shipper,
        accrual_turn: ctx.turn(),
        row: Some(table.detailed_carriage[&id].row),
        outstanding: damages.saturating_sub(progress.damages_paid),
    };
    let delay_debt = Debt {
        creditor: terms.shipper,
        currency: terms.currency,
        outstanding: penalty.saturating_sub(progress.penalties_paid),
        ..damage_debt.clone()
    };
    let table = ctx.world.get_mut::<ContractTable>();
    if let Some(valuation) = valuation {
        table.detailed_carriage.get_mut(&id).unwrap().deadline_value = Some(valuation);
    }
    table
        .custody
        .add_claim(id, ClaimCause::Damages, damage_debt);
    table.custody.add_claim(id, ClaimCause::Delay, delay_debt);
    (claim_units, penalty)
}

fn close_value(ctx: &SimContext, id: i32, claim_currency: i32) -> DeadlineValue {
    let assignment = &ctx.world.get::<ContractTable>().detailed_carriage[&id];
    let market = ctx.world.get::<MarketStore>();
    let price = market
        .try_find_cell(assignment.destination as usize, assignment.good)
        .map_or(market.good_base_price[assignment.good as usize], |cell| {
            market.price[cell]
        });
    let currency = node_currency(ctx.services.get::<NodeTable>(), assignment.destination);
    let rate = ctx
        .world
        .get::<CurrencyState>()
        .rate(currency as usize, claim_currency as usize);
    DeadlineValue {
        unit_price: i64::from(price.max(0)),
        currency,
        to_principal_raw: rate.raw(),
    }
}

pub(super) fn return_legs(ctx: &mut SimContext, id: i32) -> bool {
    let original = super::returns::Leg::new(ctx, id, false).return_stock(ctx);
    let replacement = super::returns::Leg::new(ctx, id, true).return_stock(ctx);
    record_returned(ctx, id, (original, replacement))
}

/// What the carrier could not return leaves the contract for the row's estate.
pub(super) fn take_rest(ctx: &mut SimContext, id: i32) -> Vec<ClientGoods> {
    let units = |goods: &[ClientGoods]| goods.iter().map(|held| held.lot.units).sum::<i32>();
    let mut goods = super::returns::Leg::new(ctx, id, false).take_rest(ctx);
    let replacement = super::returns::Leg::new(ctx, id, true).take_rest(ctx);
    let returned = (units(&goods), units(&replacement));
    record_returned(ctx, id, returned);
    goods.extend(replacement);
    goods
}

/// Books units that left the contract's custody; whether none is left in it.
fn record_returned(ctx: &mut SimContext, id: i32, (original, replacement): (i32, i32)) -> bool {
    let table = ctx.world.get_mut::<ContractTable>();
    let record = table.custody.returns.get_mut(&id).unwrap();
    record.original_returned += original;
    record.replacement_returned += replacement;
    let complete = record.original_returned == record.original_held
        && record.replacement_returned == record.replacement_held;
    if let Some(agency) = agency_for_carriage(table, id) {
        table.agency_shelf.get_mut(&agency).unwrap().returned += original;
        if complete {
            table
                .intermediation
                .agencies
                .get_mut(&agency)
                .unwrap()
                .loading = LoadingState::Unloaded;
        }
    }
    complete
}

struct EscrowLeg {
    dispatch: i32,
    deposit: i64,
    signed: i32,
    delivered: i32,
    paid: i64,
    refunded: i64,
}

pub(super) fn settle_escrow(ctx: &mut SimContext, budget: &mut ExchangeBudget, id: i32) -> bool {
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let progress = &table.carriage_progress[&id];
    let fault_replaced = terms
        .replacement
        .as_ref()
        .filter(|extra| extra.cause != LossCause::Raid)
        .map_or(0, |extra| extra.delivered_units);
    let original = EscrowLeg {
        dispatch: progress.dispatch,
        deposit: terms.freight,
        signed: terms.signed_units,
        delivered: terms.delivered_units + fault_replaced,
        paid: progress.original_paid,
        refunded: progress.original_refunded,
    };
    let replacement = terms.replacement.as_ref().map(|extra| EscrowLeg {
        dispatch: progress.replacement_dispatch,
        deposit: extra.freight_deposited,
        signed: extra.ordered_units,
        delivered: extra.delivered_units,
        paid: extra.freight_paid,
        refunded: extra.freight_refunded,
    });
    let (paid, refunded) = settle_leg(ctx, budget, id, original);
    let extra = replacement.map(|leg| settle_leg(ctx, budget, id, leg));
    let table = ctx.world.get_mut::<ContractTable>();
    let progress = table.carriage_progress.get_mut(&id).unwrap();
    progress.original_paid += paid;
    progress.original_refunded += refunded;
    if let Some((paid, refunded)) = extra {
        let replacement = table
            .intermediation
            .carriage
            .get_mut(&id)
            .unwrap()
            .replacement
            .as_mut()
            .unwrap();
        replacement.freight_paid += paid;
        replacement.freight_refunded += refunded;
    }
    table.intermediation.escrows[&id].balance == 0
}

/// The company holds the freight for the row that carried the contract.
fn credit_carrier(ctx: &mut SimContext, id: i32, carrier: Account, (paid, from): (i64, i32)) {
    let table = ctx.world.get::<ContractTable>();
    let row = table.detailed_carriage[&id].row;
    let account = table.partnership.accounts.get(&row);
    let (Account::Group(company), Some(account)) = (carrier, account) else {
        return;
    };
    let rates = ctx.world.get::<CurrencyState>();
    let coins = rates.convert(paid, from as usize, account.currency as usize);
    let book = &mut ctx.world.get_mut::<ContractTable>().partnership;
    credit_freight(book, company, coins, &[(row, 1)]);
}

fn settle_leg(
    ctx: &mut SimContext,
    budget: &mut ExchangeBudget,
    id: i32,
    leg: EscrowLeg,
) -> (i64, i64) {
    if leg.deposit == 0 {
        return (0, 0);
    }
    let earned = freight_share(leg.deposit, leg.delivered.min(leg.signed), leg.signed)
        .clamp(leg.paid, leg.deposit - leg.refunded);
    let due = earned - leg.paid;
    let refundable = leg.deposit - earned - leg.refunded;
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.carriage[&id];
    let (carrier, shipper, currency_id) = (
        terms.carrier,
        table.intermediation.escrows[&id].principal,
        terms.currency,
    );
    let escrow = Account::ContractEscrow(id);
    let first = ctx.world.journal.records().len();
    let paid = pay(
        ctx,
        budget,
        (escrow, carrier),
        (due, currency_id),
        TransferKind::CarriageFreight,
        FeePayer::Recipient,
    );
    let refund = pay(
        ctx,
        budget,
        (escrow, shipper),
        (refundable, currency_id),
        TransferKind::Withdraw,
        FeePayer::Recipient,
    );
    let end = ctx.world.journal.records().len();
    ctx.world
        .journal
        .link_carriage(first..end, &[(id, leg.dispatch)]);
    credit_carrier(ctx, id, carrier, (paid, currency_id));
    let turn = ctx.turn();
    let table = ctx.world.get_mut::<ContractTable>();
    let unpaid = due - paid;
    if unpaid > 0 {
        table.earned_freight_unpaid.insert(leg.dispatch, unpaid);
    } else {
        table.earned_freight_unpaid.remove(&leg.dispatch);
    }
    if paid > 0 || refund > 0 {
        table
            .intermediation
            .carriage
            .get_mut(&id)
            .unwrap()
            .settlements
            .push(Settlement {
                turn,
                currency: currency_id,
                units: 0,
                payment: paid,
                refund,
                damages: 0,
                penalty: 0,
            });
    }
    (paid, refund)
}
