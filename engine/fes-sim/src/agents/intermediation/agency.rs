//! Agency contracts retain the consignor's title throughout shelf custody.

use super::custody::ClaimCause;
use super::expected_profit::ExpectedProfit;
use super::relocation::row_is_committed;
use super::{
    AgencySale, AgencyShelf, AgencyTerms, CarriageIntake, Debt, DebtKind, LoadingState, Loss,
    LossCause, RiskTerms,
};
use crate::agents::cargo::CargoLot;
use crate::agents::groups::business_blocked;
use crate::agents::merchants::exits::dormancy::rests;
use crate::agents::receipts::ReceiptBook;
use crate::agents::ContractTable;
use crate::economy::markets::{
    is_sovereign, lot_owner_currency, InventoryBasis, LotBook, LotFill, ShelfCustody,
};
use crate::economy::settlement::exchange::{
    source_to_cover, ExchangeBudget, ExchangePayment, FeePayer,
};
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::{Account, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::{Services, SimContext, SimError, WorldState};
use std::collections::{BTreeMap, BTreeSet};

pub mod offer;
pub(crate) use offer::FacilityRetailQuotes;

fn money_share(amount: i64, rate_permille: i32) -> i64 {
    (i128::from(amount) * i128::from(rate_permille) / 1_000) as i64
}

/// An explicit agreement. Coin amounts are in the consignor's currency.
/// The negotiation layer supplies the terms before calling the shelf ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfAgreement {
    pub consignor: Account,
    pub custodian: Account,
    pub agent_row: i32,
    pub destination: i32,
    pub good: i32,
    pub units: i32,
    pub eta: i32,
    pub weeks: i32,
    pub unit_floor: i64,
    pub minimum_units: i32,
    pub minimum_revenue: i64,
    pub commission_permille: i32,
    pub penalty_permille: i32,
    pub waive_penalty: bool,
}

impl ShelfAgreement {
    fn terms(self, now: i32, end: i32, currency: i32) -> AgencyTerms {
        AgencyTerms {
            lot: -1,
            agent_row: self.agent_row,
            transport_contract: None,
            shipment: None,
            carrying_row: None,
            loading: LoadingState::Pending,
            consignor: self.consignor,
            custodian: self.custodian,
            destination: self.destination,
            eta: self.eta,
            signed_turn: now,
            end_turn: end,
            original_units: self.units,
            unit_floor: self.unit_floor,
            minimum_units: self.minimum_units,
            minimum_revenue: self.minimum_revenue,
            currency,
            commission_permille: self.commission_permille,
            risk: RiskTerms {
                agency_penalty_permille: self.penalty_permille,
                agency_weeks: self.weeks,
                ..RiskTerms::default()
            },
            penalty: 0,
            waived: self.waive_penalty,
            excluded_weeks: Vec::new(),
            recalls: 0,
            losses: Vec::new(),
            cash_compensated_units: 0,
            sales: Vec::new(),
            commission_balance: 0,
            penalty_balance: 0,
            closed_turn: None,
        }
    }
}

/// Sign only a feasible shelf agreement that benefits both parties. Profit inputs
/// come from `expected_profit`, with the consignor's local alternative deducted.
/// No cash or goods move at signature.
pub fn sign(
    ctx: &mut SimContext,
    agreement: ShelfAgreement,
    consignor_gain: ExpectedProfit,
    custodian_gain: ExpectedProfit,
) -> Result<i32, SimError> {
    let reject = || SimError::Invalid("The agency agreement is not acceptable.".into());
    let now = ctx.turn();
    let end = now.checked_add(agreement.weeks).ok_or_else(reject)?;
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    if !(0..markets.market_count() as i32).contains(&agreement.destination) {
        return Err(reject());
    }
    let cell = markets
        .try_find_cell(agreement.destination as usize, agreement.good)
        .ok_or_else(reject)?;
    let currency = lot_owner_currency(&ctx.world, nodes, agreement.consignor).ok_or_else(reject)?;
    let market_currency = node_currency(nodes, agreement.destination);
    if is_sovereign(agreement.consignor)
        || is_sovereign(agreement.custodian)
        || business_blocked(&ctx.world, agreement.consignor)
        || business_blocked(&ctx.world, agreement.custodian)
        || !is_signing_row(&ctx.world, agreement.agent_row, agreement.custodian)
        || agreement.consignor.canonical(&ctx.world) == agreement.custodian.canonical(&ctx.world)
        || lot_owner_currency(&ctx.world, nodes, agreement.custodian).is_none()
        || agreement.units <= 0
        || !(now..end).contains(&agreement.eta)
        || !(0..=agreement.units).contains(&agreement.minimum_units)
        || agreement.minimum_revenue < 0
        || agreement.unit_floor < 0
        || !(0..=1_000).contains(&agreement.commission_permille)
        || !(0..=1_000).contains(&agreement.penalty_permille)
        || consignor_gain <= ExpectedProfit::ZERO
        || custodian_gain <= ExpectedProfit::ZERO
        || i64::from(markets.price[cell]) <= 0
        || amount_in(
            &ctx.world,
            i64::from(markets.price[cell]),
            market_currency,
            currency,
        ) < agreement.unit_floor
    {
        return Err(reject());
    }
    let contracts = ctx.world.get_mut::<ContractTable>();
    let id = contracts.intermediation.allocate_contract_id();
    contracts
        .intermediation
        .agencies
        .insert(id, agreement.terms(now, end, currency));
    contracts.agency_shelf.insert(
        id,
        AgencyShelf {
            good: agreement.good,
            arrived: None,
            returned: 0,
            storage_withheld: 0,
            reimbursement_due: 0,
            reimbursement_paid: 0,
        },
    );
    Ok(id)
}

fn is_signing_row(world: &WorldState, row: i32, agent: Account) -> bool {
    matches!(agent, Account::Group(group)
        if super::hiring::payroll_employer(world, row) == Some(group))
        && !row_is_committed(world, row)
        && !rests(world, row)
}

/// Deposit the contract's already removed goods into custody at its fixed destination.
/// The ledger accepts one shelf intake. Failure leaves the cargo with its caller.
pub fn place_shelf(
    ctx: &mut SimContext,
    id: i32,
    units: i32,
    basis: Option<InventoryBasis>,
    basis_currency: Option<i32>,
) -> bool {
    let now = ctx.turn();
    let contracts = ctx.world.get::<ContractTable>();
    let Some((terms, shelf)) = contracts
        .intermediation
        .agencies
        .get(&id)
        .zip(contracts.agency_shelf.get(&id))
    else {
        return false;
    };
    if terms.transport_contract.is_some()
        || terms.closed_turn.is_some()
        || shelf.arrived.is_some()
        || now >= terms.end_turn
        || units != unaccounted_units(terms)
    {
        return false;
    }
    let owner = terms.consignor;
    let custody = ShelfCustody {
        contract: id,
        custodian: terms.custodian,
    };
    let destination = terms.destination as usize;
    let good = shelf.good;
    let store = ctx.world.get_mut::<MarketStore>();
    let Some(cell) = store.try_find_cell(destination, good) else {
        return false;
    };
    let Some(lot) = store.consign_agency(cell, (owner, units, basis, basis_currency), custody)
    else {
        return false;
    };
    let contracts = ctx.world.get_mut::<ContractTable>();
    let terms = contracts.intermediation.agencies.get_mut(&id).unwrap();
    terms.lot = lot;
    terms.loading = LoadingState::Unloaded;
    contracts.agency_shelf.get_mut(&id).unwrap().arrived = Some(now);
    true
}

/// Accept a slice of a linked shipment, keeping its title and cost basis.
/// Closed contracts receive ordinary stock wherever their transport leg may unload.
pub(crate) fn deposit_arrival(
    lots: &mut LotBook,
    terms: &mut AgencyTerms,
    shelf: &mut AgencyShelf,
    id: i32,
    (cell, price, turn): (usize, i32, i32),
    lot: CargoLot,
) -> bool {
    let owner = terms.consignor;
    if terms.closed_turn.is_some() {
        if !lots.deposit(cell, owner, lot.units, price, lot.basis, lot.basis_currency) {
            return false;
        }
        shelf.returned += lot.units;
    } else {
        let custody = ShelfCustody {
            contract: id,
            custodian: terms.custodian,
        };
        let stock = (owner, lot.units, lot.basis, lot.basis_currency);
        let Some(sequence) = lots.deposit_agency(cell, stock, price, custody) else {
            return false;
        };
        if shelf.arrived.is_none() {
            terms.lot = sequence;
            shelf.arrived = Some(turn);
        }
    }
    lots.seal_last(cell, lot.mark);
    true
}

/// Remove at most `units` of the consignor's shelf stock. The caller takes
/// physical custody of the returned fills, with their original basis and title.
pub fn recall(ctx: &mut SimContext, id: i32, consignor: Account, units: i32) -> Vec<LotFill> {
    let contracts = ctx.world.get::<ContractTable>();
    let Some((terms, shelf)) = contracts
        .intermediation
        .agencies
        .get(&id)
        .zip(contracts.agency_shelf.get(&id))
    else {
        return Vec::new();
    };
    if terms.consignor != consignor || terms.closed_turn.is_some() || units <= 0 {
        return Vec::new();
    }
    let destination = terms.destination as usize;
    let good = shelf.good;
    let markets = ctx.world.get_mut::<MarketStore>();
    let Some(cell) = markets.try_find_cell(destination, good) else {
        return Vec::new();
    };
    let recalled = markets.recall_agency(cell, id, units);
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .agencies
        .get_mut(&id)
        .unwrap()
        .recalls += recalled.iter().map(|fill| fill.units).sum::<i32>();
    recalled
}

/// Relief for actual losses without a linked transport leg. Linked legs
/// record relief from their own cash settlement.
pub fn record_cash_settled_units(world: &mut WorldState, id: i32, units: i32) -> bool {
    let contracts = world.get_mut::<ContractTable>();
    let Some(terms) = contracts.intermediation.agencies.get_mut(&id) else {
        return false;
    };
    if terms.transport_contract.is_some()
        || terms.closed_turn.is_some()
        || terms.loading == LoadingState::Unloaded
        || !(1..=unaccounted_units(terms)).contains(&units)
    {
        return false;
    }
    terms.cash_compensated_units += units;
    true
}

pub(crate) fn note_spoilage(world: &mut WorldState, lot: LotFill) {
    if let Some(custody) = lot.agency {
        world
            .get_mut::<ContractTable>()
            .intermediation
            .agencies
            .get_mut(&custody.contract)
            .expect("shelf spoilage belongs to a signed contract")
            .losses
            .push(Loss {
                cause: LossCause::Spoilage,
                units: lot.units,
            });
    }
}

fn unaccounted_units(terms: &AgencyTerms) -> i32 {
    terms.original_units
        - terms.recalls
        - terms.cash_compensated_units
        - terms.sales.iter().map(|sale| sale.units).sum::<i32>()
        - terms.losses.iter().map(|loss| loss.units).sum::<i32>()
}

/// Adjust the minima from the signed originals. Time relief applies only
/// to revenue, and the unit floor remains fixed for the entire agreement.
pub fn adjusted_minima(terms: &AgencyTerms) -> (i32, i64) {
    let units = i128::from(terms.original_units);
    let retained = minimum_units_at_risk(terms);
    let (revenue, scale) = revenue_minimum(terms, retained);
    (
        (i128::from(terms.minimum_units) * retained / units) as i32,
        (revenue / scale) as i64,
    )
}

fn revenue_minimum(terms: &AgencyTerms, retained: i128) -> (i128, i128) {
    let weeks = i128::from(terms.risk.agency_weeks);
    let eligible_weeks = weeks - terms.excluded_weeks.len() as i128;
    (
        i128::from(terms.minimum_revenue) * eligible_weeks * retained,
        weeks * i128::from(terms.original_units),
    )
}

fn minimum_units_at_risk(terms: &AgencyTerms) -> i128 {
    let raids = terms
        .losses
        .iter()
        .filter(|loss| loss.cause == LossCause::Raid)
        .map(|loss| loss.units)
        .sum::<i32>();
    i128::from(terms.original_units - terms.recalls - terms.cash_compensated_units - raids)
}

pub(crate) fn amount_in(world: &WorldState, value: i64, from: i32, to: i32) -> i64 {
    if from == to {
        value
    } else {
        world
            .get::<CurrencyState>()
            .convert(value, from as usize, to as usize)
    }
}

pub(crate) fn listed_at(world: &WorldState, lot: &LotFill, currency: i32, price: i64) -> bool {
    lot.agency.is_none_or(|custody| {
        let contracts = world.get::<ContractTable>();
        let terms = &contracts.intermediation.agencies[&custody.contract];
        terms.closed_turn.is_none()
            && amount_in(world, price, currency, terms.currency) >= terms.unit_floor
    })
}

/// Observe the same price that this week's clearing uses, once per contract
/// and before repricing can move it. A pending or in-transit lot cannot qualify.
pub(crate) fn observe_week(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let Some(contracts) = ctx.world.try_get::<ContractTable>() else {
        return;
    };
    if contracts.agency_shelf.is_empty() {
        return;
    }
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let excluded: Vec<_> = contracts
        .agency_shelf
        .iter()
        .filter_map(|(&id, shelf)| {
            let terms = &contracts.intermediation.agencies[&id];
            if terms.closed_turn.is_some()
                || shelf.arrived.is_none_or(|arrived| arrived > turn)
                || turn >= terms.end_turn
                || terms.excluded_weeks.last() == Some(&turn)
            {
                return None;
            }
            let cell = markets.try_find_cell(terms.destination as usize, shelf.good)?;
            let currency = node_currency(nodes, terms.destination);
            (amount_in(
                &ctx.world,
                i64::from(markets.price[cell]),
                currency,
                terms.currency,
            ) < terms.unit_floor)
                .then_some(id)
        })
        .collect();
    let terms = &mut ctx.world.get_mut::<ContractTable>().intermediation.agencies;
    for id in excluded {
        terms.get_mut(&id).unwrap().excluded_weeks.push(turn);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ShelfSale {
    pub custody: ShelfCustody,
    pub currency: i32,
    pub units: i32,
    pub gross: i64,
    pub storage: i64,
}

/// Settle the two agency legs after the market paid the consignor. Only the
/// operator's actual withholding creates a reimbursement in principal currency.
pub(crate) fn settle_sale(
    world: &mut WorldState,
    services: &Services,
    budget: &mut ExchangeBudget,
    sale: ShelfSale,
) {
    let id = sale.custody.contract;
    let terms = &world.get::<ContractTable>().intermediation.agencies[&id];
    let (owner, agent, currency) = (terms.consignor, terms.custodian, terms.currency);
    let gross = amount_in(world, sale.gross, sale.currency, currency);
    let commission = money_share(gross, terms.commission_permille);
    let reimbursement = amount_in(world, sale.storage, sale.currency, currency);
    let turn = world.get::<crate::SimClock>().turn;
    let reimbursed = pay(
        world,
        services,
        budget,
        (agent, owner),
        (reimbursement, currency),
        TransferKind::StorageReimbursement,
    );
    let paid = pay(
        world,
        services,
        budget,
        (owner, agent),
        (commission, currency),
        TransferKind::AgencyCommission,
    );
    let contracts = world.get_mut::<ContractTable>();
    let shelf = contracts.agency_shelf.get_mut(&id).unwrap();
    shelf.storage_withheld += sale.storage;
    shelf.reimbursement_due += reimbursement;
    shelf.reimbursement_paid += reimbursed;
    let terms = contracts.intermediation.agencies.get_mut(&id).unwrap();
    terms.sales.push(AgencySale {
        turn,
        units: sale.units,
        gross,
        commission,
    });
    let unpaid = terms.commission_debt(commission - paid, turn);
    contracts.intermediation.debts.extend(unpaid);
    add_claim(
        contracts,
        id,
        ClaimCause::Storage,
        turn,
        reimbursement - reimbursed,
    );
}

impl AgencyTerms {
    /// What the consignor still owes the agent of a commission due in `week`.
    fn commission_debt(&self, outstanding: i64, week: i32) -> Option<Debt> {
        (outstanding > 0).then_some(Debt {
            debtor: self.consignor,
            creditor: self.custodian,
            currency: self.currency,
            kind: DebtKind::Commission,
            accrual_turn: week,
            row: None,
            outstanding,
        })
    }
}

/// The unpaid commissions of a save before version 16 become debts of the week of loading. A later
/// save holds none.
pub(crate) fn owe_older_commissions(world: &mut WorldState) {
    let week = world.get::<crate::SimClock>().turn;
    let Some(contracts) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    let state = &mut contracts.intermediation;
    for terms in state.agencies.values_mut() {
        let unpaid = std::mem::take(&mut terms.commission_balance);
        state.debts.extend(terms.commission_debt(unpaid, week));
    }
}

fn pay(
    world: &mut WorldState,
    services: &Services,
    budget: &mut ExchangeBudget,
    (payer, payee): (Account, Account),
    (due, currency): (i64, i32),
    kind: TransferKind,
) -> i64 {
    if due <= 0 {
        return 0;
    }
    let nodes = services.get::<NodeTable>();
    let from = lot_owner_currency(world, nodes, payer).expect("signed agency payer");
    let to = lot_owner_currency(world, nodes, payee).expect("signed agency payee");
    let rate = world
        .get::<CurrencyState>()
        .rate(from as usize, to as usize);
    let turn = world.get::<crate::SimClock>().turn;
    let payment = ExchangePayment {
        pair: (from, to),
        payer,
        payee,
        amount: if from == currency {
            due
        } else {
            source_to_cover(due, rate)
        },
        destination_limit: if to == currency { due } else { i64::MAX },
        rate,
        fee_rate: services.database.config.exchange_fee,
        fee_payer: FeePayer::Recipient,
        kind,
        turn,
    };
    budget.convert_and_pay(world, payment).map_or(0, |fill| {
        if from == currency {
            fill.source
        } else {
            fill.destination
        }
    })
}

fn add_claim(
    contracts: &mut ContractTable,
    id: i32,
    cause: ClaimCause,
    turn: i32,
    outstanding: i64,
) {
    if outstanding > 0 {
        let terms = &contracts.intermediation.agencies[&id];
        contracts.custody.add_claim(
            id,
            cause,
            Debt {
                debtor: terms.custodian,
                creditor: terms.consignor,
                currency: terms.currency,
                kind: DebtKind::Consignor,
                accrual_turn: turn,
                row: Some(terms.agent_row),
                outstanding,
            },
        );
    }
}

pub(crate) fn finish_week(ctx: &mut SimContext) {
    let Some(contracts) = ctx.world.try_get::<ContractTable>() else {
        return;
    };
    if contracts.agency_shelf.is_empty() {
        return;
    }
    let turn = ctx.turn();
    let expiring: Vec<_> = contracts
        .agency_shelf
        .keys()
        .copied()
        .filter(|id| {
            let terms = &contracts.intermediation.agencies[id];
            terms.closed_turn.is_none() && terms.end_turn <= turn.saturating_add(1)
        })
        .collect();
    if expiring.is_empty() {
        return;
    }
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    for id in expiring {
        finish_agency(ctx, &mut budget, id, turn);
    }
    budget.put_back(&mut ctx.world);
}

fn finish_agency(ctx: &mut SimContext, budget: &mut ExchangeBudget, id: i32, turn: i32) {
    let contracts = ctx.world.get::<ContractTable>();
    let terms = &contracts.intermediation.agencies[&id];
    let shelf = &contracts.agency_shelf[&id];
    let (agent, owner) = (terms.custodian, terms.consignor);
    let currency = terms.currency;
    let penalty = if terms.waived {
        0
    } else {
        expiry_penalty(terms)
    };
    let cell = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(terms.destination as usize, shelf.good);
    let paid = pay(
        &mut ctx.world,
        &ctx.services,
        budget,
        (agent, owner),
        (penalty, currency),
        TransferKind::AgencyPenalty,
    );
    let released = cell.map_or(0, |cell| {
        ctx.world.get_mut::<MarketStore>().release_agency(cell, id)
    });
    let contracts = ctx.world.get_mut::<ContractTable>();
    let terms = contracts.intermediation.agencies.get_mut(&id).unwrap();
    terms.penalty = penalty;
    terms.penalty_balance = penalty - paid;
    terms.closed_turn = Some(turn);
    contracts.agency_shelf.get_mut(&id).unwrap().returned += released;
    add_claim(
        contracts,
        id,
        ClaimCause::AgencyPenalty,
        turn,
        penalty - paid,
    );
}

/// End a failed agent's agreement and release the actual shelf stock in place.
/// A still-running outside leg uses the ordinary-stock intake for a closed agreement.
pub(crate) fn close_insolvent(ctx: &mut SimContext, id: i32) {
    let turn = ctx.turn();
    let table = ctx.world.get::<ContractTable>();
    let terms = &table.intermediation.agencies[&id];
    let good = table.agency_shelf[&id].good;
    let node = terms.destination;
    let penalty = if !terms.waived && terms.end_turn <= turn.saturating_add(1) {
        expiry_penalty(terms)
    } else {
        0
    };
    let market = ctx.world.get_mut::<MarketStore>();
    let released = market
        .try_find_cell(node as usize, good)
        .map_or(0, |cell| market.release_agency(cell, id));
    let table = ctx.world.get_mut::<ContractTable>();
    table.agency_shelf.get_mut(&id).unwrap().returned += released;
    let terms = table.intermediation.agencies.get_mut(&id).unwrap();
    terms.closed_turn = Some(turn);
    terms.penalty = penalty;
    terms.penalty_balance = penalty;
    add_claim(table, id, ClaimCause::AgencyPenalty, turn, penalty);
}

fn expiry_penalty(terms: &AgencyTerms) -> i64 {
    let (floor, scale) = revenue_minimum(terms, minimum_units_at_risk(terms));
    let sales = terms
        .sales
        .iter()
        .map(|sale| i128::from(sale.gross))
        .sum::<i128>()
        .min(i128::from(terms.minimum_revenue));
    let gap = (floor - sales * scale).max(0);
    let rate = i128::from(terms.risk.agency_penalty_permille);
    let whole = gap / scale * rate;
    ((whole + (gap % scale) * rate / scale) / 1_000) as i64
}

pub(crate) fn validate_shelf(ctx: &SimContext, markets: &MarketStore) -> Result<(), SimError> {
    let reject = || SimError::Invalid("Invalid agency shelf custody in the save.".into());
    let contracts = ctx.world.try_get::<ContractTable>();
    let mut held = BTreeMap::new();
    count_held_lots(markets, contracts, markets.titled_lots(), &mut held).ok_or_else(reject)?;
    hold_open_purchases(ctx, markets, contracts, &mut held)?;
    let Some(contracts) = contracts else {
        return Ok(());
    };
    let nodes = ctx.services.get::<NodeTable>();
    let mut transports = BTreeSet::new();
    for (&id, shelf) in &contracts.agency_shelf {
        let terms = &contracts.intermediation.agencies[&id];
        let physical = held.get(&id).copied().unwrap_or(0);
        let sales = terms
            .sales
            .iter()
            .map(|sale| i64::from(sale.units))
            .sum::<i64>();
        let losses = terms
            .losses
            .iter()
            .map(|loss| i64::from(loss.units))
            .sum::<i64>();
        let accounted = physical
            + sales
            + losses
            + i64::from(terms.recalls)
            + i64::from(terms.cash_compensated_units)
            + i64::from(shelf.returned);
        if invalid_signed_terms(terms, shelf, ctx.turn())
            || invalid_shelf_activity(terms, shelf, accounted, ctx.turn())
            || ctx
                .world
                .get::<crate::agents::AgentTable>()
                .home
                .get(terms.agent_row as usize)
                .is_none()
            || terms.transport_contract.is_some_and(|id| {
                !transports.insert(id) || !matches_transport(contracts, terms, shelf.good, id)
            })
            || terms.consignor == terms.custodian
            || is_sovereign(terms.consignor)
            || is_sovereign(terms.custodian)
            || lot_owner_currency(&ctx.world, nodes, terms.consignor) != Some(terms.currency)
            || lot_owner_currency(&ctx.world, nodes, terms.custodian).is_none()
            || !(0..markets.market_count() as i32).contains(&terms.destination)
            || markets
                .try_find_cell(terms.destination as usize, shelf.good)
                .is_none()
        {
            return Err(reject());
        }
    }
    Ok(())
}

/// Units of an open purchase still count as held by their contract: the sale is recorded when
/// the input window closes.
fn hold_open_purchases(
    ctx: &SimContext,
    markets: &MarketStore,
    contracts: Option<&ContractTable>,
    held: &mut BTreeMap<i32, i64>,
) -> Result<(), SimError> {
    let book = ctx.world.try_get::<ReceiptBook>();
    let open = book.into_iter().flat_map(ReceiptBook::open);
    let lots = open
        .flat_map(|r| &r.fills)
        .filter_map(|fill| Some((fill.cell, fill.source?)));
    count_held_lots(markets, contracts, lots, held)
        .ok_or_else(|| SimError::Invalid("Invalid agency purchase in the save.".into()))
}

fn matches_transport(contracts: &ContractTable, terms: &AgencyTerms, good: i32, id: i32) -> bool {
    contracts
        .intermediation
        .carriage
        .get(&id)
        .zip(contracts.detailed_carriage.get(&id))
        .is_some_and(|(carriage, assignment)| {
            let route_eta = carriage
                .deadline_turn
                .checked_sub(carriage.risk.deadline_margin);
            // A facility's Finance dispatch leaves after that week's merchant trips.
            let facility_shelf = matches!(carriage.owner, Account::Facility(_))
                && contracts
                    .carriage_progress
                    .get(&id)
                    .is_some_and(|progress| progress.intake == CarriageIntake::MarketShelf);
            let eta_matches = route_eta == Some(terms.eta)
                || (facility_shelf
                    && route_eta.and_then(|eta| eta.checked_add(1)) == Some(terms.eta));
            carriage.shipper == terms.custodian
                && carriage.owner == terms.consignor
                && carriage.signed_units == terms.original_units
                && eta_matches
                && assignment.destination == terms.destination
                && assignment.good == good
                && Some(assignment.row) == terms.carrying_row
        })
}

fn invalid_signed_terms(terms: &AgencyTerms, shelf: &AgencyShelf, now: i32) -> bool {
    terms.original_units <= 0
        || !(0..=terms.original_units).contains(&terms.minimum_units)
        || terms.minimum_revenue < 0
        || terms.unit_floor < 0
        || terms.risk.agency_weeks <= 0
        || terms.end_turn.checked_sub(terms.signed_turn) != Some(terms.risk.agency_weeks)
        || !(terms.signed_turn..terms.end_turn).contains(&terms.eta)
        || terms.signed_turn > now
        || !(0..=1_000).contains(&terms.commission_permille)
        || !(0..=1_000).contains(&terms.risk.agency_penalty_permille)
        || !terms
            .excluded_weeks
            .windows(2)
            .all(|week| week[0] < week[1])
        || terms.excluded_weeks.iter().any(|&week| {
            week >= terms.end_turn
                || week > now
                || shelf.arrived.is_none_or(|arrival| week < arrival)
        })
}

fn invalid_shelf_activity(
    terms: &AgencyTerms,
    shelf: &AgencyShelf,
    accounted: i64,
    now: i32,
) -> bool {
    terms.penalty < 0
        || !(0..=terms.penalty).contains(&terms.penalty_balance)
        || terms.recalls < 0
        || terms.cash_compensated_units < 0
        || terms.losses.iter().any(|loss| loss.units <= 0)
        || terms.sales.iter().any(|sale| {
            sale.units <= 0
                || sale.gross < 0
                || sale.commission != money_share(sale.gross, terms.commission_permille)
                || !(terms.signed_turn..terms.end_turn).contains(&sale.turn)
                || shelf
                    .arrived
                    .is_none_or(|arrival| sale.turn < arrival || sale.turn > now)
        })
        || accounted > i64::from(terms.original_units)
        || (terms.transport_contract.is_none()
            && shelf.arrived.is_some()
            && accounted != i64::from(terms.original_units))
        || shelf.arrived.is_some_and(|arrival| {
            !(terms.signed_turn..terms.end_turn).contains(&arrival)
                || arrival > now
                || terms.lot < 0
                || terms.loading == LoadingState::Pending
                || (terms.transport_contract.is_none() && terms.loading != LoadingState::Unloaded)
        })
        || shelf.storage_withheld < 0
        || !(0..=shelf.reimbursement_due).contains(&shelf.reimbursement_paid)
        || shelf.returned < 0
        || (shelf.returned > 0 && terms.closed_turn.is_none() && terms.transport_contract.is_none())
        || terms
            .closed_turn
            .is_some_and(|week| week >= now || week < terms.signed_turn)
}

/// Adds the agency lots among `lots` to the units held by their contracts; `None` if one of them
/// does not match its contract.
fn count_held_lots(
    markets: &MarketStore,
    contracts: Option<&ContractTable>,
    lots: impl Iterator<Item = (usize, LotFill)>,
    held: &mut BTreeMap<i32, i64>,
) -> Option<()> {
    for (cell, lot) in lots {
        let Some(custody) = lot.agency else { continue };
        let shelf = contracts?.agency_shelf.get(&custody.contract)?;
        let terms = contracts?.intermediation.agencies.get(&custody.contract)?;
        if terms.closed_turn.is_some()
            || shelf.arrived.is_none()
            || lot.sequence < terms.lot as u64
            || (terms.transport_contract.is_none() && lot.sequence != terms.lot as u64)
            || lot.owner != terms.consignor
            || custody.custodian != terms.custodian
            || markets.cell_good.get(cell) != Some(&shelf.good)
            || terms.destination != markets.market_for_cell(cell)
        {
            return None;
        }
        *held.entry(custody.contract).or_default() += i64::from(lot.units);
    }
    Some(())
}

#[cfg(test)]
#[path = "agency/shelf_tests.rs"]
mod shelf_tests;

#[cfg(test)]
#[path = "agency/transport_tests.rs"]
mod transport_tests;
