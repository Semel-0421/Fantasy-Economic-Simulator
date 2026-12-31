//! Quarterly specialist decisions and succession (V10–V11, V50–V52 and P6).
use super::super::scans;
use super::super::valuation::{
    can_transfer_company_title, closing_transfer_values, company_stock_transfer_value,
    transfer_company_title,
};
use super::{
    clear_employment, currency, group_exists, old_owner, pay_consideration, payroll_employer,
    requests, row_available, row_transfer_values, set_opening_member_group, OpeningCheckpoint,
};
use crate::agents::dispositions::found_firm;
use crate::agents::groups::{
    KIND_CARRIER, KIND_CLOSED_COMPANY, KIND_COMPANY_ESTATE, KIND_TRADING_COMPANY,
};
use crate::agents::income_tax::{close_annual_tax_window, reopen_merchant_annual_window};
use crate::agents::intermediation::arrears::{restore_linked_tolls, take_tolls};
use crate::agents::intermediation::creditor_payment::pay_creditor;
use crate::agents::intermediation::expected_profit::{QuarterlyRoleForecasts, SpecialistRole};
use crate::agents::intermediation::hiring::Conversion;
use crate::agents::intermediation::partnership::closing::{
    pass_company, property_above_debts, Heir,
};
use crate::agents::intermediation::partnership::entry::{
    brings_something, brought, found_partner, is_partnership, leave_book,
};
use crate::agents::intermediation::partnership::leaving::{return_capital, Leaving};
use crate::agents::intermediation::relocation::{group_is_relocating, row_is_committed};
use crate::agents::intermediation::tax::{
    assess_closing_company_tax, assess_continuing_company_tax, pay_company_refund,
    pending_assessment, pending_company_taxpayers, quarterly_taxpayer, retire_closings,
    SettledAccruals, TaxAmount,
};
use crate::agents::intermediation::{
    check_opening_member_group, custody, CompanyEstate, Debt, DebtKind, GroupMetadata, TaxRegime,
};
use crate::agents::merchants::exits::dormancy::end_dormancy;
use crate::agents::merchants::exits::estate::inherit_goods;
use crate::agents::merchants::exits::rank_of;
use crate::agents::research;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::economy::settlement::exchange::{
    source_to_cover, ExchangeBudget, ExchangePayment, FeePayer,
};
use crate::economy::{CurrencyState, MarketStore};
use crate::probe::Counter;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{Account, Accrual, TransferKind};
use crate::world::{node_currency, NodeTable, RollbackRegion, WorldState};
use crate::{SimContext, SimError};
use fes_core::Fx;
use std::collections::{BTreeMap, BTreeSet};

/// The independent row's V10 formation path. Working cash is in its home currency.
#[derive(Clone, Copy)]
pub enum Formation {
    SelfBuyout { working_cash: i64 },
    OwnerSpinOff,
}

/// A feasible dated comparison supplied by the quarterly opportunity producer.
pub struct QuarterlyRoleCandidate {
    pub turn: i32,
    pub row: i32,
    pub forecasts: QuarterlyRoleForecasts,
    pub formation: Option<Formation>,
}

/// Return to the original owner (None) or absorb into a specified company.
pub struct QuarterlyCompanyExit {
    pub turn: i32,
    pub row: i32,
    pub receiver: Option<i32>,
}

pub fn queue_quarter_role(
    ctx: &mut SimContext,
    request: QuarterlyRoleCandidate,
) -> Result<(), SimError> {
    let now = ctx.turn();
    if request.turn != now
        || matches!(request.formation, Some(Formation::SelfBuyout { working_cash }) if working_cash < 0)
    {
        return Err(SimError::Invalid("invalid dated role candidate".into()));
    }
    requests(ctx, false)?.roles.push(request);
    Ok(())
}

pub fn queue_quarter_company_exit(
    ctx: &mut SimContext,
    exit: QuarterlyCompanyExit,
) -> Result<(), SimError> {
    if exit.turn != ctx.turn()
        || !payroll_employer(&ctx.world, exit.row).is_some_and(|group| {
            specialist(ctx, group)
                && exit
                    .receiver
                    .is_none_or(|id| id != group && group_exists(ctx, id))
        })
    {
        return Err(SimError::Invalid("invalid dated company exit".into()));
    }
    requests(ctx, false)?.company_exits.push(exit);
    Ok(())
}

fn specialist(ctx: &SimContext, group: i32) -> bool {
    is_partnership(&ctx.world, group)
}

pub(super) fn last_specialist_row(ctx: &SimContext, group: i32, row: i32) -> bool {
    specialist(ctx, group)
        && !ctx
            .world
            .get::<AgentTable>()
            .group
            .iter()
            .enumerate()
            .any(|(other, &owner)| other as i32 != row && owner == group)
}

pub(super) struct RoleDecision {
    group: i32,
    row: i32,
    role: SpecialistRole,
    formation: Option<Formation>,
}

pub(super) fn plan_roles<'a>(
    ctx: &SimContext,
    candidates: impl IntoIterator<Item = &'a QuarterlyRoleCandidate>,
    hired_or_leaving: &BTreeSet<i32>,
    entrants: bool,
) -> Vec<RoleDecision> {
    let candidates: Vec<_> = candidates.into_iter().collect();
    // One pass over the rows finds every specialist candidate group's rows.
    // Entrants skip every specialist, so they need no rows.
    let specialists: BTreeSet<_> = candidates
        .iter()
        .filter(|_| !entrants)
        .filter_map(|candidate| old_owner(ctx, candidate.row))
        .filter(|&group| group_exists(ctx, group) && specialist(ctx, group))
        .collect();
    let group_rows = scans::group_rows(ctx, &specialists);
    let mut selected_groups = BTreeSet::new();
    let mut selected_rows = BTreeSet::new();
    let mut decisions = Vec::new();
    for candidate in candidates {
        let row = candidate.row;
        let Some(group) = old_owner(ctx, row).filter(|&group| group_exists(ctx, group)) else {
            continue;
        };
        if candidate.turn != ctx.turn()
            || hired_or_leaving.contains(&row)
            || selected_rows.contains(&row)
            || row_is_committed(&ctx.world, row)
        {
            continue;
        }
        let current = specialist(ctx, group).then_some(group);
        if entrants != current.is_none() {
            continue;
        }
        let rows = if current.is_some() {
            if selected_groups.contains(&group) {
                continue;
            }
            let rows = group_rows.get(&group).cloned().unwrap_or_default();
            #[cfg(feature = "testing")]
            assert!(
                (ctx.world.get::<AgentTable>().group.iter().enumerate())
                    .filter_map(|(other, &owner)| (owner == group).then_some(other as i32))
                    .eq(rows.iter().copied()),
                "indexed rows of group {group}"
            );
            rows
        } else {
            if candidate.formation.is_none()
                || payroll_employer(&ctx.world, row).is_some()
                || !row_available(ctx, row)
                || ctx.turn() == 0
                || !brings_something(ctx, row)
            {
                continue;
            }
            vec![row]
        };
        if let Some(role) = candidate.forecasts.choose(ctx, &rows, current) {
            if current.is_some() {
                selected_groups.insert(group);
            }
            selected_rows.insert(row);
            decisions.push(RoleDecision {
                group,
                row,
                role,
                formation: candidate.formation.filter(|_| current.is_none()),
            });
        }
    }
    decisions
}

pub(super) fn close_entrant_annual_windows(
    ctx: &mut SimContext,
    decisions: &[RoleDecision],
) -> BTreeSet<i32> {
    let mut declined = BTreeSet::new();
    for decision in decisions.iter().filter(|choice| choice.formation.is_some()) {
        close_annual_tax_window(ctx, Account::Merchant(decision.row));
        if matches!(decision.formation, Some(Formation::SelfBuyout { working_cash }) if ctx.world.get::<AgentTable>().cash[decision.row as usize] < working_cash)
            || !brings_something(ctx, decision.row)
        {
            declined.insert(decision.row);
        }
    }
    declined
}

pub(super) fn apply_roles(
    ctx: &mut SimContext,
    decisions: Vec<RoleDecision>,
) -> Result<(), SimError> {
    for decision in decisions {
        if old_owner(ctx, decision.row) != Some(decision.group) {
            continue;
        }
        let kind = match decision.role {
            SpecialistRole::Carrier => KIND_CARRIER,
            SpecialistRole::TradingCompany => KIND_TRADING_COMPANY,
        };
        if let Some(formation) = decision.formation {
            form_company(ctx, decision.group, decision.row, kind, formation)?;
        } else if specialist(ctx, decision.group) {
            // Company identity and all its existing obligations survive a new specialty.
            ctx.world.get_mut::<GroupTable>().kind[decision.group as usize] = kind;
        }
    }
    Ok(())
}

fn form_company(
    ctx: &mut SimContext,
    owner: i32,
    row: i32,
    kind: u8,
    formation: Formation,
) -> Result<(), SimError> {
    let creditor_currency = currency(ctx, owner);
    let value = row_transfer_values(ctx, row, owner, creditor_currency)
        .ok_or_else(|| SimError::Invalid("missing formation valuation".into()))?;
    let coins = |ctx: &SimContext| ctx.world.get::<AgentTable>().cash[row as usize];
    let (book, coins_before) = (brought(ctx, row), coins(ctx));
    let home = ctx.world.get::<AgentTable>().home[row as usize];
    let price = match formation {
        Formation::SelfBuyout { .. } => value.market_without_cash,
        Formation::OwnerSpinOff => value.market,
    }
    .max(0);
    let paid = match formation {
        Formation::SelfBuyout { working_cash } => {
            let available = (coins_before - working_cash).max(0);
            let home_currency = node_currency(ctx.services.get::<NodeTable>(), home);
            buyout_payment(
                ctx,
                row,
                owner,
                (home_currency, creditor_currency),
                available,
                price,
            )
        }
        Formation::OwnerSpinOff => 0,
    };
    // What the buyout cost it is neither swept nor left with it. A price above the book, or its
    // fee, can take more than the row had.
    let brought = (book - (coins_before - coins(ctx))).max(0);
    let company = found_firm(&mut ctx.world, row, kind, home);
    let turn = ctx.turn();
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.groups.insert(
        company,
        GroupMetadata {
            headquarters: home,
            tax_regime: TaxRegime::Quarterly,
            regime_effective_quarter: turn / WEEKS_PER_QUARTER,
        },
    );
    assert!(state.record_regime_boundary(company, turn, TaxRegime::Annual, TaxRegime::Quarterly));
    if price > paid {
        assert!(state
            .create_spin_off_claim(company, owner, creditor_currency, price - paid)
            .is_some());
    }
    set_opening_member_group(&mut ctx.world, row, company)?;
    end_dormancy(&mut ctx.world, row);
    ctx.world.get_mut::<AgentTable>().association[row as usize] = -1;
    found_partner(ctx, row, company, brought);
    Ok(())
}

fn buyout_payment(
    ctx: &mut SimContext,
    row: i32,
    owner: i32,
    pair: (i32, i32),
    available: i64,
    price: i64,
) -> i64 {
    if price <= 0 || available <= 0 {
        return 0;
    }
    let rate = ctx
        .world
        .get::<CurrencyState>()
        .rate(pair.0 as usize, pair.1 as usize);
    let fee_rate = ctx.services.database.config.exchange_fee;
    // Limit the total debit, including the payer's exchange fee, to surplus working cash.
    let mut lower = 0;
    let mut upper = source_to_cover(price, rate).min(available);
    while lower < upper {
        let middle = lower + (upper - lower) / 2 + 1;
        let fee = if pair.0 == pair.1 {
            0
        } else {
            fee_rate.mul_int(middle)
        };
        if fee <= available - middle {
            lower = middle;
        } else {
            upper = middle - 1;
        }
    }
    let payment = ExchangePayment {
        pair,
        payer: Account::Merchant(row),
        payee: Account::Group(owner),
        amount: lower,
        destination_limit: price,
        rate,
        fee_rate,
        fee_payer: FeePayer::Payer,
        kind: TransferKind::Transfer,
        turn: ctx.turn(),
    };
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let paid = budget
        .convert_and_pay(&mut ctx.world, payment)
        .map_or(0, |fill| fill.destination);
    budget.put_back(&mut ctx.world);
    paid
}

pub(super) fn return_receiver(ctx: &SimContext, row: i32, company: i32) -> Option<i32> {
    let state = &ctx.world.get::<ContractTable>().intermediation;
    state
        .membership
        .get(&row)
        .and_then(|history| history.last())
        .map(|move_in| move_in.previous_group)
        .or_else(|| {
            state
                .spin_off_claims
                .get(&company)
                .map(|claim| claim.creditor)
        })
        .filter(|&group| group_exists(ctx, group))
}

/// The receiver pays for the row, for a member only for the part that it owes its company.
pub(super) fn pay_exit_consideration(
    ctx: &mut SimContext,
    row: i32,
    company: i32,
    receiver: i32,
    leaving: Option<Leaving>,
) -> Result<bool, SimError> {
    if leaving.is_some_and(|leaving| leaving.holding < 0) {
        return Ok(false);
    }
    settle_consideration(ctx, company, receiver, |ctx, currency| {
        let market = row_transfer_values(ctx, row, company, currency)?.market;
        Some(leaving.map_or(market, |leaving| leaving.sold_price(market)))
    })
}

fn settle_consideration(
    ctx: &mut SimContext,
    company: i32,
    receiver: i32,
    value: impl FnOnce(&SimContext, i32) -> Option<i64>,
) -> Result<bool, SimError> {
    let claim = ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .spin_off_claims
        .get(&company)
        .filter(|claim| claim.creditor == receiver && !claim.closed)
        .cloned();
    let price_currency = claim
        .as_ref()
        .map_or_else(|| currency(ctx, company), |claim| claim.currency);
    let price = value(ctx, price_currency)
        .ok_or_else(|| SimError::Invalid("missing exit valuation".into()))?;
    if price < 0 {
        return Ok(false);
    }
    let offset = claim.as_ref().map_or(0, |claim| claim.closing_due(price));
    let rates = ctx.world.get::<CurrencyState>();
    let due = rates.convert(
        price - offset,
        price_currency as usize,
        currency(ctx, company) as usize,
    );
    if !pay_consideration(ctx, receiver, company, due) {
        return Ok(false);
    }
    if offset > 0 {
        let claim = ctx
            .world
            .get_mut::<ContractTable>()
            .intermediation
            .spin_off_claims
            .get_mut(&company)
            .unwrap();
        assert_eq!(claim.set_off(price), offset);
    }
    Ok(true)
}

pub(super) fn assess_tax(
    ctx: &mut SimContext,
    group: i32,
    final_inventory: bool,
    rank_tax: bool,
) -> Vec<(i32, i128)> {
    // Every assessment here closes a company in a quarter opening's exits, which end in
    // `settle_continuing_companies`; its retired accruals wait there for one pass.
    let services = &ctx.services;
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: services.database.config.exchange_fee,
    };
    let terms = (final_inventory, rank_tax);
    let nodes = services.get::<NodeTable>();
    let world = &mut ctx.world;
    let assessed =
        assess_closing_company_tax(world, nodes, &mut conversion, group, terms, services);
    budget.put_back(&mut ctx.world);
    assessed
}

fn with_tax_conversion<T>(
    ctx: &mut SimContext,
    assess: impl FnOnce(&mut WorldState, &NodeTable, &mut Conversion) -> T,
) -> T {
    let nodes = ctx.services.get::<NodeTable>();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: ctx.services.database.config.exchange_fee,
    };
    let assessed = assess(&mut ctx.world, nodes, &mut conversion);
    budget.put_back(&mut ctx.world);
    assessed
}

/// The coins that the assessment of the closed quarter will take from the group in this opening.
/// Tax to be refunded adds none.
pub(super) fn pending_tax_cost(ctx: &mut SimContext, group: i32) -> i64 {
    let mut dues = pending_assessment(&ctx.world, group);
    dues.retain(|_, net| *net > 0);
    if dues.is_empty() {
        return 0;
    }
    let from = currency(ctx, group);
    let dues = dues.into_iter().map(|((_, currency), net)| (currency, net));
    with_tax_conversion(ctx, |world, _, conversion| {
        conversion.cost(world, from, dues)
    })
}

pub(super) fn settle_continuing_companies(ctx: &mut SimContext) {
    retire_closings(&mut ctx.world);
    let mut settled = SettledAccruals::default();
    for group in pending_company_taxpayers(&ctx.world) {
        let profits = with_tax_conversion(ctx, |world, nodes, conversion| {
            assess_continuing_company_tax(world, nodes, conversion, group, &mut settled)
        });
        if !ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .company_estates
            .contains_key(&group)
        {
            service_spin_off(ctx, group, &profits, false);
        }
    }
    settled.retire_from(&mut ctx.world);
}

pub(crate) fn service_spin_off(
    ctx: &mut SimContext,
    group: i32,
    profits: &[(i32, i128)],
    closing: bool,
) {
    let Some(claim) = ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .spin_off_claims
        .get(&group)
        .filter(|claim| !claim.closed)
        .cloned()
    else {
        return;
    };
    let quarter = ctx.turn() / WEEKS_PER_QUARTER - 1;
    let debtor = Account::Group(group);
    let credit = Account::Group(claim.creditor);
    let available = cash_after_senior(ctx, group, claim.currency, closing);
    let due = if closing {
        claim.closing_due(available)
    } else {
        claim.quarterly_due(
            quarter,
            after_tax_coins(ctx, profits, claim.currency),
            available,
        )
    };
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: ctx.services.database.config.exchange_fee,
    };
    let payment = Debt {
        debtor,
        creditor: credit,
        currency: claim.currency,
        kind: DebtKind::SpinOff,
        accrual_turn: ctx.turn(),
        row: None,
        outstanding: due,
    };
    let paid = pay_creditor(
        &mut ctx.world,
        ctx.services.get::<NodeTable>(),
        &mut conversion,
        (&payment, TransferKind::Transfer),
    );
    budget.put_back(&mut ctx.world);
    let claim = ctx
        .world
        .get_mut::<ContractTable>()
        .intermediation
        .spin_off_claims
        .get_mut(&group)
        .unwrap();
    if closing {
        assert!(claim.record_closing_payment(paid));
        let residual = claim.write_off();
        if residual > 0 {
            write_off(
                ctx,
                Debt {
                    outstanding: residual,
                    ..payment
                },
            );
        }
    } else {
        claim.service_quarter(quarter, paid);
    }
}

fn after_tax_coins(ctx: &SimContext, profits: &[(i32, i128)], currency: i32) -> i64 {
    let rates = ctx.world.get::<CurrencyState>();
    let scale = i128::from(Fx::ONE_RAW);
    let total: i128 = profits
        .iter()
        .map(|&(source, amount)| {
            let rate = i128::from(rates.rate(source as usize, currency as usize).raw());
            amount / scale * rate + amount % scale * rate / scale
        })
        .sum();
    i64::try_from(total.max(0) / scale.pow(2)).unwrap_or(i64::MAX)
}

/// The company's own coins above its other debts: the former owner's claim calls no member.
fn cash_after_senior(ctx: &SimContext, group: i32, denom: i32, closing: bool) -> i64 {
    let from = currency(ctx, group);
    let rates = ctx.world.get::<CurrencyState>();
    let cash = ctx.world.get::<GroupTable>().cash[group as usize].max(0);
    let cash = rates.convert(cash, from as usize, denom as usize);
    if closing {
        return cash;
    }
    let debtor = Account::Group(group);
    let table = ctx.world.get::<ContractTable>();
    let cash_claims = scans::debt_amounts(ctx, |debt| {
        debt.debtor == debtor && debt.kind != DebtKind::SpinOff
    });
    let custody_claims = table
        .custody
        .claims
        .iter()
        .filter(|claim| claim.debt.debtor == debtor)
        .map(|claim| (claim.debt.currency, claim.remaining()));
    cash_claims
        .into_iter()
        .chain(custody_claims)
        .fold(cash, |remaining, (currency, amount)| {
            remaining.saturating_sub(rates.convert(amount, currency as usize, denom as usize))
        })
        .max(0)
}

/// V50 is atomic: a blocked receipt, title or sweep restores the old estate and treasury.
/// `settle` decides; `None` declines. With `commits` the title transfer in `commit` cannot fail
/// after a settlement, so the rollback point ends before it.
fn try_closing<T>(
    ctx: &mut SimContext,
    company: i32,
    commits: bool,
    settle: impl FnOnce(&mut SimContext) -> Result<Option<T>, SimError>,
    commit: impl FnOnce(&mut SimContext, T) -> Result<(), SimError>,
) -> Result<bool, SimError> {
    MarketStore::index_shelf_owners(ctx);
    if group_is_relocating(&ctx.world, company)
        || !can_transfer_company_title(ctx, company)
        || operating_commitments(ctx, company)
    {
        return Ok(false);
    }
    // The typed undo covers what a settlement writes, not the title transfer.
    let region = if commits {
        RollbackRegion::Settlement
    } else {
        RollbackRegion::Any
    };
    let checkpoint = OpeningCheckpoint::open_for(ctx, Counter::CaptureClosing, region);
    let settled = match ctx.timed("closing/settle", settle) {
        Ok(Some(settled)) => settled,
        declined => {
            checkpoint.undo(ctx, Counter::RestoreClosing)?;
            return declined.map(|_| false);
        }
    };
    if commits {
        checkpoint.close(ctx);
        ctx.world.probe().count(Counter::CaptureSkipped, 1);
        let committed = commit(ctx, settled);
        #[cfg(feature = "testing")]
        assert!(committed.is_ok(), "a checked closing commit cannot fail");
        return committed.map(|()| true);
    }
    let committed = commit(ctx, settled);
    match committed {
        Ok(()) => checkpoint.close(ctx),
        Err(_) => checkpoint.undo(ctx, Counter::RestoreClosing)?,
    }
    committed.map(|()| true)
}

pub(crate) fn operating_commitments(ctx: &SimContext, group: i32) -> bool {
    let owner = Account::Group(group);
    let table = ctx.world.get::<ContractTable>();
    let state = &table.intermediation;
    state.binds(owner)
        || state.supply_ids.iter().enumerate().any(|(index, id)| {
            (table.seller[index] == group || table.buyer[index] == group)
                && (state.supply[id].closed_turn.is_none()
                    || state.supply[id].in_transit_units > 0
                    || table.prepaid[index] > 0)
        })
}

/// Complete a last-row transfer in the opening transaction when the estate can be emptied.
pub(super) fn close_with_member(
    ctx: &mut SimContext,
    group: i32,
    row: i32,
    receiver: i32,
    forced: bool,
    purchase: bool,
) -> Result<bool, SimError> {
    if custody::company_estate_blocked(ctx, row) {
        return Ok(false);
    }
    let commits = check_opening_member_group(&ctx.world, row, receiver).is_ok();
    let book = &ctx.world.get::<ContractTable>().partnership;
    let heir = book.accounts.contains_key(&row).then_some(Heir::Row(row));
    let settle = |ctx: &mut SimContext| {
        if heir.is_some() {
            return_capital(ctx, group, row);
            let settled = settle_final_estate(ctx, group, (row, true), heir);
            return Ok(settled.then_some((true, TaxAmount::default())));
        }
        let paid = settle_consideration(ctx, group, receiver, |ctx, currency| {
            closing_transfer_values(ctx, row, group, currency).map(|value| value.market)
        })?;
        let book = closing_transfer_values(ctx, row, group, currency(ctx, group))
            .ok_or_else(|| SimError::Invalid("missing book value for closing company".into()))?
            .book;
        if !paid && !forced && (purchase || book.raw() < 0) {
            return Ok(None);
        }
        Ok(settle_final_estate(ctx, group, (row, true), None).then_some((paid, book)))
    };
    try_closing(ctx, group, commits, settle, |ctx, (paid, book)| {
        ctx.timed("closing/commit/transfer_title", |ctx| {
            transfer_company_title(ctx, group, row)
        });
        ctx.timed("closing/commit/row_tax_bases", |ctx| {
            super::tax_books::transfer_row_tax_bases(&mut ctx.world, row, group, receiver)
        });
        finish_exit(ctx, row, receiver, true)?;
        if !paid && book.raw() > 0 {
            super::settle_severance(ctx, row, group, receiver, book);
        }
        mark_closed(ctx, group);
        Ok(())
    })
}

pub(super) fn retain_estate(ctx: &mut SimContext, group: i32, row: i32, receiver: i32) {
    research::houses_ended(&mut ctx.world, group);
    ctx.world.get_mut::<GroupTable>().kind[group as usize] = KIND_COMPANY_ESTATE;
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .company_estates
        .insert(group, CompanyEstate { row, receiver });
}

pub(super) fn retry_estate(ctx: &mut SimContext, group: i32) -> Result<(), SimError> {
    let estate = ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .company_estates[&group]
        .clone();
    // Only a company that never had accounts has no form of stakes.
    let forms = &ctx.world.get::<ContractTable>().partnership.forms;
    let heir = forms
        .contains_key(&group)
        .then(|| Heir::of_retained(&ctx.world, group, estate.row));
    let settle = |ctx: &mut SimContext| {
        if heir.is_some() {
            let settled = settle_final_estate(ctx, group, (estate.row, false), heir);
            return Ok(settled.then_some(()));
        }
        let home = ctx.world.get::<AgentTable>().home[estate.row as usize];
        let paid = settle_consideration(ctx, group, estate.receiver, |ctx, currency| {
            company_stock_transfer_value(ctx, group, home, currency)
        })?;
        Ok((paid && settle_final_estate(ctx, group, (estate.row, false), None)).then_some(()))
    };
    try_closing(ctx, group, true, settle, |ctx, ()| {
        match heir {
            Some(Heir::Estate(row)) => inherit_goods(ctx, group, row),
            _ => transfer_company_title(ctx, group, estate.row),
        }
        mark_closed(ctx, group);
        Ok(())
    })?;
    Ok(())
}

/// With an `heir` the unpaid debts pass to it, else they are written off. All that can fail comes
/// before the first debt passes.
fn settle_final_estate(
    ctx: &mut SimContext,
    group: i32,
    (row, attached): (i32, bool),
    heir: Option<Heir>,
) -> bool {
    ctx.timed("closing/final_estate/refunds", |ctx| {
        collect_estate_refunds(ctx, group)
    });
    ctx.timed("closing/final_estate/assess_tax", |ctx| {
        assess_tax(ctx, group, true, true)
    });
    if holds_receivables(ctx, group) {
        return false;
    }
    ctx.timed("closing/final_estate/custody", |ctx| {
        if attached {
            custody::settle_company_estate(ctx, group, row);
        } else {
            custody::settle_memberless_estate(ctx, group);
        }
    });
    let limit = heir.map(|_| property_above_debts(ctx, group));
    ctx.timed("closing/final_estate/spin_off", |ctx| {
        service_spin_off(ctx, group, &[], true)
    });
    if let (Some(heir), Some(limit)) = (heir, limit) {
        let holder = heir.open(ctx);
        let swept = sweep_company(ctx, group, holder);
        if swept {
            pass_company(ctx, group, (heir, holder), limit);
        }
        return swept;
    }
    ctx.timed("closing/final_estate/write_offs", |ctx| {
        write_off_liquidation_debts(ctx, Account::Group(group));
        if !attached {
            custody::write_off_memberless_claims(ctx, group);
        }
    });
    sweep_company(ctx, group, Account::Merchant(row))
}

pub(crate) fn holds_receivables(ctx: &SimContext, group: i32) -> bool {
    let owner = Account::Group(group);
    let state = &ctx.world.get::<ContractTable>().intermediation;
    scans::any_debt(ctx, |debt| debt.creditor == owner && debt.outstanding > 0)
        || state
            .spin_off_claims
            .values()
            .any(|claim| claim.creditor == group && !claim.closed)
        || ctx
            .world
            .get::<ContractTable>()
            .custody
            .claims
            .iter()
            .any(|claim| claim.debt.creditor == owner && claim.remaining() > 0)
}

fn is_refund_to(debt: &Debt, creditor: Account) -> bool {
    debt.kind == DebtKind::TaxRefund && debt.creditor == creditor
}

fn collect_estate_refunds(ctx: &mut SimContext, group: i32) {
    // Without a refund to pay or a settled debt to drop the pass changes nothing.
    let creditor = Account::Group(group);
    if !scans::any_debt(ctx, |debt| {
        debt.outstanding <= 0 || is_refund_to(debt, creditor)
    }) {
        #[cfg(feature = "testing")]
        assert!(
            ctx.world
                .get::<ContractTable>()
                .intermediation
                .debts
                .iter()
                .all(|debt| debt.outstanding > 0 && !is_refund_to(debt, creditor)),
            "skipped estate refunds of group {group} would have changed debts"
        );
        ctx.world.probe().count(Counter::ClosingDebtPassSkipped, 1);
        return;
    }
    ctx.world.probe().count(Counter::ClosingDebtPassRun, 1);
    let mut debts = std::mem::take(&mut ctx.world.get_mut::<ContractTable>().intermediation.debts);
    let mut refunds: Vec<_> = debts
        .iter_mut()
        .filter(|debt| is_refund_to(debt, creditor))
        .collect();
    if !refunds.is_empty() {
        refunds.sort_by_key(|debt| (debt.accrual_turn, debt.debtor, debt.currency));
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: ctx.services.database.config.exchange_fee,
        };
        for debt in refunds {
            debt.outstanding -= pay_company_refund(
                &mut ctx.world,
                ctx.services.get::<NodeTable>(),
                &mut conversion,
                debt,
            );
        }
        budget.put_back(&mut ctx.world);
    }
    debts.retain(|debt| debt.outstanding > 0);
    ctx.world.get_mut::<ContractTable>().intermediation.debts = debts;
}

const LIQUIDATED: [DebtKind; 8] = [
    DebtKind::Wage,
    DebtKind::Tax,
    DebtKind::EmployerUpkeep,
    DebtKind::EmployerRouteFee,
    DebtKind::Toll,
    DebtKind::Claim,
    DebtKind::Commission,
    DebtKind::AdvanceRefund,
];

fn is_liquidated_of(debt: &Debt, debtor: Account) -> bool {
    debt.debtor == debtor && LIQUIDATED.contains(&debt.kind.collection_kind())
}

pub(crate) fn write_off_liquidation_debts(ctx: &mut SimContext, debtor: Account) {
    // With no liquidated debt of the debtor the pass keeps every debt and writes nothing off.
    if scans::debt_amounts(ctx, |debt| is_liquidated_of(debt, debtor)).is_empty() {
        ctx.world.probe().count(Counter::ClosingDebtPassSkipped, 1);
        return;
    }
    ctx.world.probe().count(Counter::ClosingDebtPassRun, 1);
    let (mut debts, links) = take_tolls(ctx.world.get_mut::<ContractTable>());
    let tolls = debts.split_off(debts.len() - links.len());
    let mut unpaid = BTreeMap::<_, Debt>::new();
    let mut stays = |debt: &Debt| {
        if !is_liquidated_of(debt, debtor) {
            return true;
        }
        crate::agents::intermediation::tax::discard_company_tax_allotment(&mut ctx.world, debt);
        unpaid
            .entry((debt.creditor, debt.currency, rank_of(debt.kind)))
            .and_modify(|amount| {
                amount.outstanding += debt.outstanding;
                amount.row = None;
            })
            .or_insert_with(|| debt.clone());
        false
    };
    debts.retain(&mut stays);
    let tolls = tolls.into_iter().zip(links);
    let (tolls, links) = tolls.filter(|(toll, _)| stays(toll)).unzip();
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.debts = debts;
    restore_linked_tolls(table, tolls, links);
    for debt in unpaid.into_values() {
        write_off(ctx, debt);
    }
}

fn sweep_company(ctx: &mut SimContext, group: i32, payee: Account) -> bool {
    let cash = ctx.world.get::<GroupTable>().cash[group as usize];
    if cash == 0 {
        return true;
    }
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let from = currency(ctx, group);
    let to = node_currency(ctx.services.get::<NodeTable>(), payee.node(&ctx.world));
    let payment = ExchangePayment {
        pair: (from, to),
        payer: Account::Group(group),
        payee,
        amount: cash,
        destination_limit: i64::MAX,
        rate: ctx
            .world
            .get::<CurrencyState>()
            .rate(from as usize, to as usize),
        fee_rate: ctx.services.database.config.exchange_fee,
        fee_payer: FeePayer::Recipient,
        kind: TransferKind::InternalFunding,
        turn: ctx.turn(),
    };
    let paid = budget
        .convert_and_pay(&mut ctx.world, payment)
        .map_or(0, |fill| fill.source);
    budget.put_back(&mut ctx.world);
    paid == cash
}

fn mark_closed(ctx: &mut SimContext, group: i32) {
    let turn = ctx.turn();
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.kind[group as usize] = KIND_CLOSED_COMPANY;
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.groups.remove(&group);
    state.company_estates.remove(&group);
    assert!(state.record_regime_boundary(group, turn, TaxRegime::Quarterly, TaxRegime::Annual));
    research::group_ended(&mut ctx.world, group);
    debug_assert!(!crate::agents::plots::holds_plot(
        &ctx.world,
        Account::Group(group)
    ));
}

/// Drops the losses of earlier openings and the spin-off claims of closed companies: only the
/// opening that writes them can read them.
pub(super) fn forget_closed_companies(world: &mut WorldState) {
    let turn = world.get::<SimClock>().turn;
    let state = &world.get::<ContractTable>().intermediation;
    let kind = &world.get::<GroupTable>().kind;
    let closed: Vec<i32> = state
        .spin_off_claims
        .iter()
        .filter(|&(&debtor, claim)| claim.closed && kind[debtor as usize] == KIND_CLOSED_COMPANY)
        .map(|(&debtor, _)| debtor)
        .collect();
    let state = &mut world.get_mut::<ContractTable>().intermediation;
    for debtor in closed {
        state.spin_off_claims.remove(&debtor);
    }
    let lost = &mut state.liquidation_write_offs;
    lost.retain(|debt| debt.accrual_turn >= turn);
}

pub(crate) fn write_off(ctx: &mut SimContext, mut debt: Debt) {
    debt.accrual_turn = ctx.turn();
    let (rank, creditor) = (rank_of(debt.kind), debt.creditor);
    MerchantExitStats::lost(&mut ctx.world, rank, creditor, debt.outstanding);
    ctx.world.journal.accrue(Accrual {
        week: debt.accrual_turn,
        payer: debt.debtor,
        payee: debt.creditor,
        amount: debt.outstanding,
        kind: TransferKind::WriteOff,
    });
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .liquidation_write_offs
        .push(debt);
}

pub(super) fn finish_exit(
    ctx: &mut SimContext,
    row: i32,
    receiver: i32,
    was_quarterly: bool,
) -> Result<(), SimError> {
    set_opening_member_group(&mut ctx.world, row, receiver)?;
    clear_employment(ctx, row);
    leave_book(&mut ctx.world, row);
    if was_quarterly && quarterly_taxpayer(&ctx.world, Account::Merchant(row), ctx.turn()).is_none()
    {
        let turn = ctx.turn();
        reopen_merchant_annual_window(&mut ctx.world, row);
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .annual_merchant_openings
            .insert(row, turn);
    }
    Ok(())
}
