//! Pre-posting membership decisions. Callers own the dated loads and offers.
use super::payroll_employer;
use super::valuation::row_transfer_values;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
use crate::agents::income_tax::close_annual_tax_window;
use crate::agents::intermediation::carriage::{
    direct_hire_cost, hire_row_upkeep, CarriageLoad, CarriageMode, CarriageQuote,
};
use crate::agents::intermediation::tax::{quarterly_taxpayer, settle_severance, TaxAmount};
use crate::agents::intermediation::{custody, set_opening_member_group, tax_books, Employment};
use crate::agents::orders::MerchantTripStats;
use crate::agents::{AgentTable, ContractTable, GroupTable, RequestBoard};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::lot_owner_currency;
use crate::economy::settlement::exchange::{
    source_to_cover, ExchangeBudget, ExchangePayment, FeePayer,
};
use crate::economy::CurrencyState;
use crate::stats::{Account, Record, TransferKind};
use crate::world::{node_currency, NodeTable, RoadDistances, StartMark};
use crate::{SimContext, SimError};
use fes_save::RawSection;
use std::collections::BTreeSet;

/// One load and its occupied interval. Trip costs are in employer currency
/// and exclude wages and weekly upkeep. An outside quote is in shipper currency.
pub struct DatedHireLoad {
    pub load: CarriageLoad,
    pub departure: i32,
    pub available_again: i32,
    pub trip_cost: TaxAmount,
    pub outside: Option<CarriageQuote>,
}

/// A candidate available to carry the caller's dated loads next quarter.
pub struct HireRequest {
    pub employer: i32,
    pub row: i32,
    pub loads: Vec<DatedHireLoad>,
}

/// Outcomes of the most recent quarter opening.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct OpeningEmployment {
    pub forced_releases: usize,
    pub insolvent_pending: usize,
}

#[derive(Default)]
struct OpeningRequests {
    hires: Vec<HireRequest>,
    releases: Vec<i32>,
    outcome: OpeningEmployment,
}

fn request_window_is_open(ctx: &SimContext, facility_opening: bool) -> bool {
    let turn = ctx.turn();
    if turn % WEEKS_PER_QUARTER != 0 {
        return false;
    }
    let journal = &ctx.world.journal;
    let placement_turn = facility_opening
        && ctx
            .world
            .try_get::<StartMark>()
            .is_some_and(|mark| mark.turn == turn);
    let has_postings = if placement_turn {
        journal
            .records()
            .iter()
            .any(|entry| entry.turn >= turn && !placement_transfer(entry, turn))
            || journal.accruals().iter().any(|entry| entry.week >= turn)
            || journal.goods().iter().any(|entry| entry.turn >= turn)
    } else {
        journal
            .records()
            .last()
            .is_some_and(|entry| entry.turn >= turn)
            || journal
                .accruals()
                .last()
                .is_some_and(|entry| entry.week >= turn)
            || journal
                .goods()
                .last()
                .is_some_and(|entry| entry.turn >= turn)
    };
    !has_postings
}

fn requests(
    ctx: &mut SimContext,
    facility_opening: bool,
) -> Result<&mut OpeningRequests, SimError> {
    if !request_window_is_open(ctx, facility_opening) {
        return Err(SimError::Invalid(
            "employment requests must precede the quarter opening".into(),
        ));
    }
    if ctx.services.try_get::<OpeningRequests>().is_none() {
        ctx.services.add(OpeningRequests::default())?;
    }
    Ok(ctx.services.get_mut::<OpeningRequests>())
}

fn placement_transfer(entry: &Record, turn: i32) -> bool {
    entry.turn == turn
        && entry.kind == TransferKind::Transfer
        && matches!(
            (entry.payer, entry.payee),
            (Account::Households(_), Account::Player(_))
                | (Account::Player(_), Account::Households(_))
        )
}

/// Supply a new-quarter candidate immediately before running the opening transaction.
/// The caller retains the schedule until the opening; this input is transient.
pub fn queue_quarter_hire(ctx: &mut SimContext, request: HireRequest) -> Result<(), SimError> {
    requests(ctx, false)?.hires.push(request);
    Ok(())
}

pub(crate) fn facility_hire_window_is_open(ctx: &SimContext) -> bool {
    request_window_is_open(ctx, true)
}

/// R-48 allows only the initial placement transfers before an R-42 hire request.
pub(crate) fn queue_facility_opening_hire(
    ctx: &mut SimContext,
    request: HireRequest,
) -> Result<(), SimError> {
    requests(ctx, true)?.hires.push(request);
    Ok(())
}

/// Supply an ordinary release for the next opening transaction on this turn.
pub fn queue_quarter_release(ctx: &mut SimContext, row: i32) -> Result<(), SimError> {
    requests(ctx, false)?.releases.push(row);
    Ok(())
}

/// Counts from the most recent quarter-opening processing.
pub fn opening_employment(ctx: &SimContext) -> OpeningEmployment {
    ctx.services
        .try_get::<OpeningRequests>()
        .map_or_else(OpeningEmployment::default, |state| state.outcome)
}

pub(crate) fn open_quarter(ctx: &mut SimContext) -> Result<(), SimError> {
    let now = ctx.turn();
    if now % WEEKS_PER_QUARTER != 0 {
        return Ok(());
    }
    let Some(table) = ctx.world.try_get::<ContractTable>() else {
        return Ok(());
    };
    let mut forced: Vec<_> = table
        .dismissals
        .iter()
        .filter(|(_, dismissal)| dismissal.trigger.is_some_and(|turn| turn < now))
        .map(|(&row, obligation)| (obligation.employer, row))
        .collect();
    let (mut hires, mut ordinary) = ctx.services.try_get_mut::<OpeningRequests>().map_or_else(
        || (Vec::new(), Vec::new()),
        |state| {
            (
                std::mem::take(&mut state.hires),
                std::mem::take(&mut state.releases),
            )
        },
    );
    if forced.is_empty() && hires.is_empty() && ordinary.is_empty() {
        if let Some(state) = ctx.services.try_get_mut::<OpeningRequests>() {
            state.outcome = OpeningEmployment {
                forced_releases: 0,
                insolvent_pending: table.custody.pending_rows.len(),
            };
        }
        return Ok(());
    }
    forced.sort_unstable();
    hires.sort_by_key(|request| (request.employer, request.row));
    let mandatory: BTreeSet<_> = forced.iter().map(|&(_, row)| row).collect();
    hires.retain(|hire| !mandatory.contains(&hire.row) && eligible_hire(ctx, hire));
    ordinary.sort_by_key(|&row| (payroll_employer(&ctx.world, row), row));
    ordinary.dedup();

    // Earlier stages can consume a candidate's funds. Replay the opening
    // without failed candidates whose old annual windows were closed.
    let checkpoint = hires
        .iter()
        .any(|hire| old_owner(ctx, hire.row) != Some(hire.employer))
        .then(|| OpeningCheckpoint::capture(ctx));
    let forced_releases = loop {
        let result = apply_opening(ctx, &forced, &ordinary, &mandatory, &hires);
        let (releases, declined) = match result {
            Ok(result) => result,
            Err(error) => {
                if let Some(checkpoint) = &checkpoint {
                    checkpoint.restore(ctx)?;
                }
                return Err(error);
            }
        };
        if declined.is_empty() {
            break releases;
        }
        checkpoint
            .as_ref()
            .expect("group-changing hires have an opening checkpoint")
            .restore(ctx)?;
        hires.retain(|hire| !declined.contains(&hire.row));
    };
    let insolvent_pending = ctx.world.get::<ContractTable>().custody.pending_rows.len();
    if ctx.services.try_get::<OpeningRequests>().is_none() {
        ctx.services.add(OpeningRequests::default())?;
    }
    ctx.services.get_mut::<OpeningRequests>().outcome = OpeningEmployment {
        forced_releases,
        insolvent_pending,
    };
    Ok(())
}

struct OpeningCheckpoint {
    sections: Vec<RawSection>,
    stats: RawSection,
    budget: Option<(i32, ExchangeBudget)>,
    trip_stats: MerchantTripStats,
    events: usize,
}

impl OpeningCheckpoint {
    fn capture(ctx: &SimContext) -> Self {
        Self {
            sections: ctx.world.sections(),
            stats: crate::stats::save_section(&ctx.world),
            budget: ctx.world.exchange_budget.clone(),
            trip_stats: ctx.services.get::<MerchantTripStats>().clone(),
            events: ctx.events.pending_len(),
        }
    }

    fn restore(&self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.world.load_sections(&self.sections)?;
        crate::stats::load_section(
            &mut ctx.world,
            &RawSection {
                key: self.stats.key.clone(),
                version: self.stats.version,
                bytes: self.stats.bytes.as_slice(),
            },
        )?;
        ctx.world.exchange_budget = self.budget.clone();
        *ctx.services.get_mut::<MerchantTripStats>() = self.trip_stats.clone();
        ctx.events.truncate_pending(self.events);
        Ok(())
    }
}

fn apply_opening(
    ctx: &mut SimContext,
    forced: &[(i32, i32)],
    ordinary: &[i32],
    mandatory: &BTreeSet<i32>,
    hires: &[HireRequest],
) -> Result<(usize, BTreeSet<i32>), SimError> {
    let mut prepared = prepare_hires(ctx, hires)?;
    let forced_releases = release_mandatory(ctx, forced)?;
    for &row in ordinary {
        let Some(employer) = payroll_employer(&ctx.world, row) else {
            continue;
        };
        if !mandatory.contains(&row) && row_available(ctx, row) {
            release(ctx, row, employer, false)?;
        }
    }
    complete_hires(ctx, hires, &mut prepared)?;
    Ok((forced_releases, prepared.annual_closes))
}

#[derive(Default)]
struct PreparedHires {
    eligible: BTreeSet<(i32, i32)>,
    annual_closes: BTreeSet<i32>,
}

// Stage 3 closes annual windows under the old ownership.
fn prepare_hires(ctx: &mut SimContext, hires: &[HireRequest]) -> Result<PreparedHires, SimError> {
    let now = ctx.turn();
    let mut prepared = PreparedHires::default();
    for hire in hires {
        let Some(previous) = old_owner(ctx, hire.row) else {
            continue;
        };
        if previous == hire.employer || !hire_available(ctx, hire, previous, false)? {
            continue;
        }
        prepared.eligible.insert((hire.employer, hire.row));
        if quarterly_taxpayer(&ctx.world, Account::Merchant(hire.row), now).is_none()
            && prepared.annual_closes.insert(hire.row)
        {
            close_annual_tax_window(ctx, Account::Merchant(hire.row));
        }
    }
    Ok(prepared)
}

// Stage 4 preserves the obligation through catch-up and a blocked return or refund.
fn release_mandatory(ctx: &mut SimContext, forced: &[(i32, i32)]) -> Result<usize, SimError> {
    let mut total = 0;
    for &(employer, row) in forced {
        if payroll_employer(&ctx.world, row) != Some(employer) {
            ctx.world.get_mut::<ContractTable>().dismissals.remove(&row);
            continue;
        }
        if ctx.world.get::<RequestBoard>().lot_of(row).is_some() {
            crate::agents::requests::settle::end_lot_of_bankrupt(&mut ctx.world, row as usize);
        }
        if !custody::close(ctx, row) {
            ctx.world
                .get_mut::<ContractTable>()
                .dismissals
                .get_mut(&row)
                .unwrap()
                .pending = true;
            continue;
        }
        total += usize::from(release(ctx, row, employer, true)?);
    }
    Ok(total)
}

// Stage 6 rechecks eligibility and funds after earlier opening payments.
fn complete_hires(
    ctx: &mut SimContext,
    hires: &[HireRequest],
    prepared: &mut PreparedHires,
) -> Result<(), SimError> {
    for hire in hires {
        if !eligible_hire(ctx, hire) {
            continue;
        }
        let Some(previous) = old_owner(ctx, hire.row) else {
            continue;
        };
        if previous != hire.employer
            && (!prepared.eligible.contains(&(hire.employer, hire.row))
                || !hire_available(ctx, hire, previous, true)?)
        {
            continue;
        }
        set_opening_member_group(&mut ctx.world, hire.row, hire.employer)?;
        tax_books::transfer_row_tax_bases(&mut ctx.world, hire.row, previous, hire.employer);
        mark_hire(ctx, hire, previous);
        prepared.annual_closes.remove(&hire.row);
    }
    Ok(())
}

fn mark_hire(ctx: &mut SimContext, hire: &HireRequest, previous: i32) {
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .employment
        .insert(
            hire.row,
            Employment {
                employer: hire.employer,
                pre_hire_group: (previous != hire.employer).then_some(previous),
            },
        );
    ctx.world.get_mut::<AgentTable>().association[hire.row as usize] = -1;
}

fn old_owner(ctx: &SimContext, row: i32) -> Option<i32> {
    let agents = ctx.world.get::<AgentTable>();
    let index = usize::try_from(row).ok()?;
    (*agents.owner.get(index)? == OWNER_NPC).then(|| agents.group[index])
}

fn group_exists(ctx: &SimContext, group: i32) -> bool {
    ctx.world.get::<GroupTable>().is_player.get(group as usize) == Some(&0)
}

fn row_available(ctx: &SimContext, row: i32) -> bool {
    let agents = ctx.world.get::<AgentTable>();
    let Some(index) = usize::try_from(row).ok().filter(|&i| i < agents.count()) else {
        return false;
    };
    let table = ctx.world.get::<ContractTable>();
    agents.destination[index] < 0
        && ctx.world.get::<RequestBoard>().lot_of(row).is_none()
        && !table.custody.pending_rows.contains_key(&row)
        && !table.detailed_carriage.iter().any(|(&id, assignment)| {
            assignment.row == row && table.intermediation.carriage[&id].closed_turn.is_none()
        })
        && !table
            .intermediation
            .agencies
            .values()
            .any(|agency| agency.agent_row == row && agency.closed_turn.is_none())
}

fn eligible_hire(ctx: &SimContext, hire: &HireRequest) -> bool {
    let now = ctx.turn();
    if !group_exists(ctx, hire.employer)
        || !old_owner(ctx, hire.row)
            .is_some_and(|group| group_exists(ctx, group) && (now != 0 || group == hire.employer))
        || payroll_employer(&ctx.world, hire.row).is_some()
        || !row_available(ctx, hire.row)
        || hire.loads.is_empty()
    {
        return false;
    }
    let Some(schedule) = affordable_schedule(ctx, hire, now) else {
        return false;
    };
    let agents = ctx.world.get::<AgentTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let row = hire.row as usize;
    let group_currency = currency(ctx, hire.employer);
    let config = &ctx.services.database.config;
    let rates = ctx.world.get::<CurrencyState>();
    let home_currency = node_currency(nodes, agents.home[row]) as usize;
    let rate = i128::from(rates.rate(home_currency, group_currency as usize).raw());
    let convert = |coins| TaxAmount::from_raw(i128::from(coins) * rate);
    let cost = direct_hire_cost(
        CarriageMode::for_row(ctx, hire.row).unwrap(),
        convert(config.labor_weekly_wage),
        convert(hire_row_upkeep(ctx, row)),
        schedule.weeks,
        TaxAmount::from_raw(schedule.cost),
    );
    schedule.quotes < hire.loads.len() || cost.raw() <= schedule.outside
}

struct HireSchedule {
    weeks: i32,
    cost: i128,
    quotes: usize,
    outside: i128,
}

fn affordable_schedule(ctx: &SimContext, hire: &HireRequest, now: i32) -> Option<HireSchedule> {
    let mut dated: Vec<_> = hire.loads.iter().collect();
    dated.sort_by_key(|d| d.departure);
    if dated[0].load.origin != ctx.world.get::<AgentTable>().node[hire.row as usize] {
        return None;
    }
    let group_currency = currency(ctx, hire.employer);
    let nodes = ctx.services.get::<NodeTable>();
    let rates = ctx.world.get::<CurrencyState>();
    let mut end = now;
    let mut schedule = HireSchedule {
        weeks: 0,
        cost: 0,
        quotes: 0,
        outside: 0,
    };
    for load in dated {
        if !fits_hire_window(ctx, hire.employer, load, end, now + WEEKS_PER_QUARTER) {
            return None;
        }
        if let Some(quote) = &load.outside {
            let shipper = lot_owner_currency(&ctx.world, nodes, load.load.shipper)?;
            if !quote.covers(load.load, shipper, now, load.departure) {
                return None;
            }
            let rate = rates.rate(shipper as usize, group_currency as usize).raw();
            schedule.outside = schedule
                .outside
                .checked_add(i128::from(quote.order().freight) * i128::from(rate))?;
            schedule.quotes += 1;
        }
        end = load.available_again;
        schedule.weeks += end - load.departure;
        schedule.cost = schedule.cost.checked_add(load.trip_cost.raw())?;
    }
    Some(schedule)
}

fn fits_hire_window(
    ctx: &SimContext,
    employer: i32,
    load: &DatedHireLoad,
    start: i32,
    end: i32,
) -> bool {
    let nodes = ctx.services.get::<NodeTable>();
    let from = load.load.origin;
    let to = load.load.destination;
    if !(0..nodes.count() as i32).contains(&from) || !(0..nodes.count() as i32).contains(&to) {
        return false;
    }
    let Some(travel) = ctx.services.get::<RoadDistances>().turns(from, to) else {
        return false;
    };
    load.departure >= start
        && load.available_again > load.departure
        && load.available_again <= end
        && load.available_again - load.departure >= travel
        && load.load.latest_deadline >= load.departure.saturating_add(travel)
        && load.load.units > 0
        && load.trip_cost.raw() >= 0
        && group_controls(ctx, employer, load.load.shipper)
}

fn group_controls(ctx: &SimContext, group: i32, account: Account) -> bool {
    match account {
        Account::Group(owner) => owner == group,
        Account::Facility(id) => {
            ctx.world
                .get::<crate::agents::FacilityTable>()
                .group
                .get(id as usize)
                == Some(&group)
        }
        _ => false,
    }
}

fn currency(ctx: &SimContext, group: i32) -> i32 {
    let node = ctx.world.get::<GroupTable>().node[group as usize];
    node_currency(ctx.services.get::<NodeTable>(), node)
}

fn hire_available(
    ctx: &mut SimContext,
    hire: &HireRequest,
    previous: i32,
    post: bool,
) -> Result<bool, SimError> {
    let Some(values) = row_transfer_values(ctx, hire.row, previous, currency(ctx, previous)) else {
        return Ok(false);
    };
    pay_consideration(ctx, hire.employer, previous, values.market, post)
}

fn pay_consideration(
    ctx: &mut SimContext,
    payer: i32,
    receiver: i32,
    amount: i64,
    post: bool,
) -> Result<bool, SimError> {
    if amount == 0 {
        return Ok(true);
    }
    if amount < 0 {
        return Ok(false);
    }
    let pair = (currency(ctx, payer), currency(ctx, receiver));
    let rate = ctx
        .world
        .get::<CurrencyState>()
        .rate(pair.0 as usize, pair.1 as usize);
    let payment = ExchangePayment {
        pair,
        payer: Account::Group(payer),
        payee: Account::Group(receiver),
        amount: source_to_cover(amount, rate),
        destination_limit: amount,
        rate,
        fee_rate: ctx.services.database.config.exchange_fee,
        fee_payer: FeePayer::Payer,
        kind: TransferKind::Transfer,
        turn: ctx.turn(),
    };
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let funded = budget
        .quote_payment(&mut ctx.world, payment)
        .is_some_and(|fill| fill.destination == amount);
    let paid = if funded && post {
        budget
            .convert_and_pay(&mut ctx.world, payment)
            .map(|fill| fill.destination)
    } else {
        None
    };
    budget.put_back(&mut ctx.world);
    if funded && post && paid != Some(amount) {
        return Err(SimError::Invalid(
            "membership consideration did not match the opening quote".into(),
        ));
    }
    Ok(funded)
}

fn release(ctx: &mut SimContext, row: i32, employer: i32, forced: bool) -> Result<bool, SimError> {
    let table = ctx.world.get::<ContractTable>();
    let employment = table.intermediation.employment.get(&row);
    let (home, previous) = {
        let agents = ctx.world.get::<AgentTable>();
        (agents.home[row as usize], agents.group[row as usize])
    };
    let return_to = employment
        .and_then(|work| work.pre_hire_group)
        .filter(|group| group_exists(ctx, *group));
    let same_owner = employment.is_some_and(|work| work.pre_hire_group.is_none())
        && previous == employer
        && !matches!(
            ctx.world.get::<GroupTable>().kind[employer as usize],
            KIND_TRADING_COMPANY | KIND_CARRIER
        );

    if same_owner
        || return_to == Some(employer)
            && ctx.world.get::<GroupTable>().kind[employer as usize] == KIND_PRIVATE_ENTERPRISE
    {
        clear_employment(ctx, row);
        return Ok(true);
    }

    let private = ctx.world.get::<GroupTable>().unfunded_private_at(home);
    let receiver = return_to.or(private);
    if receiver == Some(employer)
        && ctx.world.get::<GroupTable>().kind[employer as usize] == KIND_PRIVATE_ENTERPRISE
    {
        clear_employment(ctx, row);
        return Ok(true);
    }

    let value = row_transfer_values(ctx, row, employer, currency(ctx, employer))
        .ok_or_else(|| SimError::Invalid("missing valuation for departing row".into()))?;
    let paid = if let Some(group) = receiver {
        pay_consideration(ctx, group, employer, value.market, true)?
    } else {
        value.market == 0
    };
    if !paid && value.book.raw() < 0 && !forced {
        return Ok(false);
    }
    let receiver = receiver.unwrap_or_else(|| {
        ctx.world
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false)
    });
    set_opening_member_group(&mut ctx.world, row, receiver)?;
    clear_employment(ctx, row);
    tax_books::transfer_row_tax_bases(&mut ctx.world, row, employer, receiver);
    if !paid && value.book.raw() > 0 {
        settle_severance(ctx, row, employer, receiver, value.book);
    } else if quarterly_taxpayer(&ctx.world, Account::Group(employer), ctx.turn()).is_some()
        && quarterly_taxpayer(&ctx.world, Account::Merchant(row), ctx.turn()).is_none()
    {
        let cash = ctx.world.get::<AgentTable>().cash[row as usize];
        ctx.world
            .get_mut::<crate::agents::IncomeTaxState>()
            .restart_merchant(row as usize, cash);
    }
    Ok(true)
}

fn clear_employment(ctx: &mut SimContext, row: i32) {
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.employment.remove(&row);
    table.dismissals.remove(&row);
    table.custody.pending_rows.remove(&row);
}
#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
