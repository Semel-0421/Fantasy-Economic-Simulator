//! Pre-posting membership decisions. Callers own the dated loads and offers.
use super::payroll_employer;
use super::valuation::row_transfer_values;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{
    KIND_CARRIER, KIND_PRIVATE_ENTERPRISE, KIND_STOPPED_COMPANY, KIND_TRADING_COMPANY,
};
use crate::agents::income_tax::close_annual_tax_window;
use crate::agents::intermediation::carriage::{
    direct_hire_cost, hire_row_upkeep, CarriageLoad, CarriageMode, CarriageQuote,
};
use crate::agents::intermediation::partnership::closing::retained_company_of;
use crate::agents::intermediation::partnership::entry::{enter_hire, is_partnership, may_enter};
use crate::agents::intermediation::partnership::leaving::{hand_over, may_receive, settle_leaving};
use crate::agents::intermediation::partnership::quarter::{pay_out, settle_members};
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::tax::{
    close_entering_facility_annual_windows, facility_groups_returning_to_annual,
    quarterly_taxpayer, retire_closings, settle_severance, update_facility_tax_regimes, TaxAmount,
};
use crate::agents::intermediation::{
    set_opening_member_group, tax_books, Employment, LoadAssignment, PendingCompanyExit,
};
use crate::agents::merchants::exits::{dormancy::end_dormancy, waits::end_wait};
use crate::agents::{AgentTable, ContractTable, GroupTable, RequestBoard};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::lot_owner_currency;
use crate::economy::settlement::exchange::{
    source_to_cover, ExchangeBudget, ExchangePayment, FeePayer,
};
use crate::economy::CurrencyState;
use crate::probe::Counter;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{Account, Record, TransferKind};
use crate::world::{node_currency, NodeTable, RoadDistances, StartMark, WorldState};
use crate::{SimContext, SimError};
use std::collections::{BTreeMap, BTreeSet};

#[path = "checkpoint.rs"]
mod checkpoint;
#[path = "mandatory.rs"]
mod mandatory;
#[path = "succession.rs"]
mod succession;
use checkpoint::OpeningCheckpoint;
pub(crate) use succession::{
    holds_receivables, operating_commitments, service_spin_off, write_off,
    write_off_liquidation_debts,
};
pub use succession::{
    queue_quarter_company_exit, queue_quarter_role, Formation, QuarterlyCompanyExit,
    QuarterlyRoleCandidate,
};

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
    roles: Vec<QuarterlyRoleCandidate>,
    role_reservations: crate::agents::seeding::RoleReservations,
    company_exits: Vec<QuarterlyCompanyExit>,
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

/// The opening assigns only rows already owned by the employer. The planned load
/// records the workload without reserving stock or signing carriage.
pub(crate) fn install_opening_hires(
    ctx: &mut SimContext,
    hires: impl IntoIterator<Item = (i32, HireRequest)>,
) {
    assert_eq!(ctx.turn(), 0);
    for (load, hire) in hires {
        if old_owner(ctx, hire.row) != Some(hire.employer) || !eligible_hire(ctx, &hire) {
            continue;
        }
        mark_hire(ctx, &hire, hire.employer);
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .loads
            .insert(
                hire.row,
                LoadAssignment {
                    employer: hire.employer,
                    load,
                },
            );
    }
    update_facility_tax_regimes(ctx);
}

fn has_members(world: &WorldState) -> bool {
    let book = &world.get::<ContractTable>().partnership;
    !book.accounts.is_empty()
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
    let mut plan = ctx
        .services
        .try_get_mut::<OpeningRequests>()
        .map_or_else(OpeningRequests::default, std::mem::take);
    if now > 0 {
        let contracts = ctx.world.get_mut::<ContractTable>();
        contracts
            .intermediation
            .loads
            .retain(|_, assignment| assignment.load >= 0);
        succession::forget_closed_companies(&mut ctx.world);
    }
    forced.sort_unstable();
    plan.hires
        .sort_by_key(|request| (request.employer, request.row));
    let mandatory: BTreeSet<_> = forced.iter().map(|&(_, row)| row).collect();
    plan.hires
        .retain(|hire| !mandatory.contains(&hire.row) && eligible_hire(ctx, hire));
    if now > 0 {
        let probe = ctx.world.probe();
        probe.time("open_quarter/entrant_candidates", || {
            append_entrant_candidates(ctx, &mut plan, &mandatory)
        });
    }
    let (probe, roles) = (ctx.world.probe(), plan.roles.len() as u64);
    probe.count(Counter::OpeningRoleCandidates, roles);
    plan.roles
        .sort_by_key(|request| (old_owner(ctx, request.row), request.row));
    plan.company_exits.retain(|exit| exit.turn == now);

    // Earlier stages can consume a candidate's funds. Replay the opening
    // without failed candidates whose old annual windows were closed.
    let guard = has_members(&ctx.world)
        || !plan.hires.is_empty()
        || !plan.roles.is_empty()
        || !plan.company_exits.is_empty();
    let site = Counter::CaptureOpenQuarter;
    let forced_releases = OpeningCheckpoint::guarded(ctx, site, guard, |ctx, checkpoint| loop {
        ctx.world.probe().count(Counter::OpeningApplyRounds, 1);
        let apply = |ctx: &mut SimContext| apply_opening(ctx, &forced, &mandatory, &plan);
        let result = ctx.timed("open_quarter/apply_opening", apply);
        let (releases, declined) = match result {
            Ok(result) => result,
            Err(error) => {
                if let Some(checkpoint) = checkpoint {
                    checkpoint.restore(ctx, Counter::RestoreOpeningError)?;
                }
                return Err(error);
            }
        };
        if declined.hires.is_empty() && declined.roles.is_empty() {
            break Ok(releases);
        }
        checkpoint
            .expect("group-changing hires have an opening checkpoint")
            .restore(ctx, Counter::RestoreOpeningDeclined)?;
        plan.hires
            .retain(|hire| !declined.hires.contains(&hire.row));
        plan.roles
            .retain(|role| !declined.roles.contains(&role.row));
    })?;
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

fn append_entrant_candidates(
    ctx: &SimContext,
    plan: &mut OpeningRequests,
    mandatory: &BTreeSet<i32>,
) {
    let supplied: BTreeSet<_> = plan
        .roles
        .iter()
        .map(|candidate| candidate.row)
        .chain(plan.hires.iter().map(|hire| hire.row))
        .chain(mandatory.iter().copied())
        .filter_map(|row| old_owner(ctx, row).map(|group| (group, row)))
        .collect();
    plan.roles
        .extend(crate::agents::seeding::quarterly_role_candidates(
            ctx,
            true,
            &supplied,
            &mut plan.role_reservations,
        ));
}

#[derive(Default)]
struct DeclinedOpening {
    hires: BTreeSet<i32>,
    roles: BTreeSet<i32>,
}

fn apply_opening(
    ctx: &mut SimContext,
    forced: &[(i32, i32)],
    mandatory: &BTreeSet<i32>,
    plan: &OpeningRequests,
) -> Result<(usize, DeclinedOpening), SimError> {
    ctx.timed("open_quarter/settle_members", settle_members);
    let prepared = ctx.timed("open_quarter/prepare_hires", |ctx| {
        prepare_hires(ctx, &plan.hires)
    })?;
    let ordinary = ctx.timed("open_quarter/ordinary_exits", |ctx| {
        ordinary_exits(ctx, plan)
    });
    let occupied = mandatory
        .iter()
        .copied()
        .chain(ordinary.iter().map(|&(_, row, _, _)| row))
        .chain(prepared.eligible.iter().map(|&(_, row)| row))
        .collect();
    let mark = ctx.world.probe().timer();
    let roles = succession::plan_roles(ctx, &plan.roles, &occupied, true);
    let declined_roles = succession::close_entrant_annual_windows(ctx, &roles);
    ctx.world.probe().stop("open_quarter/entrant_roles", mark);
    if !declined_roles.is_empty() {
        return Ok((
            0,
            DeclinedOpening {
                roles: declined_roles,
                ..DeclinedOpening::default()
            },
        ));
    }

    let exits = |ctx: &mut SimContext| apply_exits(ctx, forced, mandatory, ordinary, &prepared);
    let exits = ctx.timed("open_quarter/apply_exits", exits);
    let forced_releases = exits.inspect_err(|_| retire_closings(&mut ctx.world))?;
    let settle = succession::settle_continuing_companies;
    ctx.timed("open_quarter/settle_continuing_companies", settle);
    ctx.timed("open_quarter/pay_out", pay_out);
    let completed = ctx.timed("open_quarter/complete_hires", |ctx| {
        complete_hires(ctx, &plan.hires, &prepared)
    })?;
    let declined: BTreeSet<_> = prepared
        .eligible
        .iter()
        .filter_map(|&(_, row)| (!completed.contains(&row)).then_some(row))
        .collect();
    if !declined.is_empty() {
        return Ok((
            forced_releases,
            DeclinedOpening {
                hires: declined,
                ..DeclinedOpening::default()
            },
        ));
    }
    let mark = ctx.world.probe().timer();
    let mut continuing_candidates = Vec::new();
    if ctx.turn() > 0 {
        let supplied: BTreeSet<_> = plan
            .roles
            .iter()
            .filter_map(|candidate| old_owner(ctx, candidate.row).map(|g| (g, candidate.row)))
            .collect();
        let mut reservations = plan.role_reservations.clone();
        continuing_candidates = crate::agents::seeding::quarterly_role_candidates(
            ctx,
            false,
            &supplied,
            &mut reservations,
        );
    }
    let continuing = succession::plan_roles(
        ctx,
        plan.roles.iter().chain(&continuing_candidates),
        &occupied,
        false,
    );
    ctx.world
        .probe()
        .stop("open_quarter/continuing_roles", mark);
    let mark = ctx.world.probe().timer();
    succession::apply_roles(ctx, roles)?;
    succession::apply_roles(ctx, continuing)?;
    ctx.world.probe().stop("open_quarter/apply_roles", mark);
    ctx.timed("open_quarter/tax_regimes", update_facility_tax_regimes);
    Ok((forced_releases, DeclinedOpening::default()))
}

type OrdinaryExit = (i32, i32, Option<i32>, bool);

enum ExitAction {
    Release {
        row: i32,
        receiver: Option<i32>,
        forced: bool,
        purchase: bool,
    },
    FacilityReturn,
    Estate,
}

fn apply_exits(
    ctx: &mut SimContext,
    forced: &[(i32, i32)],
    mandatory: &BTreeSet<i32>,
    ordinary: Vec<OrdinaryExit>,
    prepared: &PreparedHires,
) -> Result<usize, SimError> {
    let mut actions = Vec::new();
    let mut forced_releases = ctx.timed("open_quarter/apply_exits/mandatory", |ctx| {
        mandatory::release_mandatory(ctx, forced, &mut actions)
    })?;
    let probe = ctx.world.probe();
    let mark = probe.timer();
    actions.extend(
        ordinary
            .into_iter()
            .filter(|&(_, row, _, _)| !mandatory.contains(&row))
            .map(|(group, row, receiver, purchase)| {
                (
                    group,
                    row,
                    ExitAction::Release {
                        row,
                        receiver,
                        forced: false,
                        purchase,
                    },
                )
            }),
    );
    let hire_groups = prepared.eligible.iter().map(|&(group, _)| group).collect();
    actions.extend(
        facility_groups_returning_to_annual(ctx, &hire_groups)
            .into_iter()
            .map(|group| (group, -1, ExitAction::FacilityReturn)),
    );
    actions.extend(
        ctx.world
            .get::<ContractTable>()
            .intermediation
            .company_estates
            .keys()
            .map(|&group| (group, -1, ExitAction::Estate)),
    );
    actions.sort_by_key(|&(group, row, _)| (group, row));
    probe.stop("open_quarter/apply_exits/collect", mark);
    crate::agents::cargo::CargoTable::with_exit_stock(ctx, |ctx| {
        for (group, _, action) in actions {
            let mark = ctx.world.probe().timer();
            let Some((label, forced)) = apply_exit(ctx, group, action)? else {
                continue;
            };
            forced_releases += forced;
            ctx.world.probe().stop(label, mark);
        }
        Ok(forced_releases)
    })
}

/// Applies one exit; the step's label and the forced releases made, or `None` when the row no
/// longer belongs to the group.
fn apply_exit(
    ctx: &mut SimContext,
    group: i32,
    action: ExitAction,
) -> Result<Option<(&'static str, usize)>, SimError> {
    Ok(Some(match action {
        ExitAction::FacilityReturn => {
            succession::assess_tax(ctx, group, true, false);
            ("open_quarter/apply_exits/facility_return_tax", 0)
        }
        ExitAction::Estate => {
            succession::retry_estate(ctx, group)?;
            ("open_quarter/apply_exits/retry_estate", 0)
        }
        ExitAction::Release {
            row,
            receiver,
            forced,
            purchase,
        } => {
            if payroll_employer(&ctx.world, row) != Some(group) {
                return Ok(None);
            }
            let exit = (row, receiver, forced, purchase);
            let released = release_if_available(ctx, group, exit)?;
            ("open_quarter/apply_exits/release", released)
        }
    }))
}

/// Releases a row that is forced or still available; returns 1 when a forced release took place.
fn release_if_available(
    ctx: &mut SimContext,
    group: i32,
    (row, receiver, forced, purchase): (i32, Option<i32>, bool, bool),
) -> Result<usize, SimError> {
    if !(forced || row_available(ctx, row)) {
        return Ok(0);
    }
    let released = release(ctx, row, group, receiver, forced, purchase)?;
    Ok(usize::from(forced && released))
}

fn ordinary_exits(ctx: &SimContext, plan: &OpeningRequests) -> Vec<OrdinaryExit> {
    let mut exits: Vec<_> = plan
        .company_exits
        .iter()
        .map(|exit| (exit.row, exit.receiver, true))
        .chain(plan.releases.iter().map(|&row| (row, None, false)))
        .filter_map(|(row, receiver, purchase)| {
            Some((payroll_employer(&ctx.world, row)?, row, receiver, purchase))
        })
        .collect();
    exits.extend(
        ctx.world
            .get::<ContractTable>()
            .intermediation
            .pending_company_exits
            .iter()
            .filter_map(|(&row, exit)| {
                (payroll_employer(&ctx.world, row) == Some(exit.company)).then_some((
                    exit.company,
                    row,
                    exit.receiver,
                    exit.purchase,
                ))
            }),
    );
    exits.sort_by_key(|&(group, row, _, _)| (group, row));
    exits.dedup_by_key(|exit| exit.1);
    exits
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
    // Coins that reach an employer between this check and the payment do not count here.
    let mut promised = BTreeMap::<i32, i64>::new();
    for hire in hires {
        let Some(previous) = old_owner(ctx, hire.row) else {
            continue;
        };
        if previous != hire.employer {
            let promised = promised
                .entry(hire.employer)
                .or_insert_with(|| succession::pending_tax_cost(ctx, hire.employer));
            let Some(cost) = hire_cost(ctx, hire, previous, *promised) else {
                continue;
            };
            *promised += cost;
        }
        prepared.eligible.insert((hire.employer, hire.row));
    }
    prepared.annual_closes = close_entering_facility_annual_windows(ctx, &prepared.eligible);
    for &(employer, row) in &prepared.eligible {
        if old_owner(ctx, row) != Some(employer)
            && quarterly_taxpayer(&ctx.world, Account::Merchant(row), now - 1).is_none()
            && prepared.annual_closes.insert(row)
        {
            close_annual_tax_window(ctx, Account::Merchant(row));
        }
    }
    Ok(prepared)
}

// Stage 4 preserves the obligation through catch-up and a blocked return or refund.
// Stage 6 rechecks eligibility and funds after earlier opening payments.
fn complete_hires(
    ctx: &mut SimContext,
    hires: &[HireRequest],
    prepared: &PreparedHires,
) -> Result<BTreeSet<i32>, SimError> {
    let mut completed = BTreeSet::new();
    for hire in hires {
        if !eligible_hire(ctx, hire) {
            continue;
        }
        let Some(previous) = old_owner(ctx, hire.row) else {
            continue;
        };
        if !prepared.eligible.contains(&(hire.employer, hire.row))
            || (previous != hire.employer && !pay_hire(ctx, hire, previous))
        {
            continue;
        }
        set_opening_member_group(&mut ctx.world, hire.row, hire.employer)?;
        tax_books::transfer_row_tax_bases(&mut ctx.world, hire.row, previous, hire.employer);
        mark_hire(ctx, hire, previous);
        if prepared.annual_closes.contains(&hire.row)
            && quarterly_taxpayer(&ctx.world, Account::Merchant(hire.row), ctx.turn()).is_some()
        {
            tax_books::enter_merchant_tax(&mut ctx.world, hire.row, hire.employer);
        }
        enter_hire(ctx, hire.row, hire.employer);
        completed.insert(hire.row);
    }
    Ok(completed)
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
    end_dormancy(&mut ctx.world, hire.row);
    ctx.world.get_mut::<AgentTable>().association[hire.row as usize] = -1;
}

fn old_owner(ctx: &SimContext, row: i32) -> Option<i32> {
    let agents = ctx.world.get::<AgentTable>();
    let index = usize::try_from(row).ok()?;
    (*agents.owner.get(index)? == OWNER_NPC).then(|| agents.group[index])
}

fn group_exists(ctx: &SimContext, group: i32) -> bool {
    let groups = ctx.world.get::<GroupTable>();
    groups.is_player.get(group as usize) == Some(&0) && !groups.blocks_new_business(group)
}

pub(crate) fn row_available(ctx: &SimContext, row: i32) -> bool {
    let agents = ctx.world.get::<AgentTable>();
    let Some(index) = usize::try_from(row).ok().filter(|&i| i < agents.count()) else {
        return false;
    };
    let table = ctx.world.get::<ContractTable>();
    agents.destination[index] < 0
        && !row_is_committed(&ctx.world, row)
        && retained_company_of(&ctx.world, row).is_none()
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
        || !may_enter(ctx, hire.row, hire.employer)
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
                && !crate::agents::facilities::closing::is_leaving(&ctx.world, id as usize)
        }
        _ => false,
    }
}

fn currency(ctx: &SimContext, group: i32) -> i32 {
    let node = ctx.world.get::<GroupTable>().node[group as usize];
    node_currency(ctx.services.get::<NodeTable>(), node)
}

fn hire_price(ctx: &SimContext, hire: &HireRequest, previous: i32) -> Option<i64> {
    row_transfer_values(ctx, hire.row, previous, currency(ctx, previous)).map(|v| v.market)
}

/// The employer's coins the hire takes, if they are there beside those `promised` to its tax and
/// its other hires.
fn hire_cost(
    ctx: &mut SimContext,
    hire: &HireRequest,
    previous: i32,
    promised: i64,
) -> Option<i64> {
    let price = hire_price(ctx, hire, previous)?;
    consideration_cost(ctx, hire.employer, previous, price, promised)
}

fn pay_hire(ctx: &mut SimContext, hire: &HireRequest, previous: i32) -> bool {
    hire_price(ctx, hire, previous)
        .is_some_and(|price| pay_consideration(ctx, hire.employer, previous, price))
}

/// What `pay_consideration` would take from the payer, fee included, with `promised` of its coins
/// already spoken for; `None` when it would not pay.
fn consideration_cost(
    ctx: &mut SimContext,
    payer: i32,
    receiver: i32,
    amount: i64,
    promised: i64,
) -> Option<i64> {
    if amount <= 0 {
        return (amount == 0).then_some(0);
    }
    let payment = consideration(ctx, payer, receiver, amount);
    let budget = ExchangeBudget::take(&mut ctx.world);
    let fill = budget.quote_exactly(&ctx.world, payment, promised);
    budget.put_back(&mut ctx.world);
    fill.map(|fill| fill.source + fill.fee)
}

/// Pays exactly `amount` of the receiver's coins, or nothing.
fn pay_consideration(ctx: &mut SimContext, payer: i32, receiver: i32, amount: i64) -> bool {
    if amount <= 0 {
        return amount == 0;
    }
    let payment = consideration(ctx, payer, receiver, amount);
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let paid = budget.pay_exactly(&mut ctx.world, payment);
    budget.put_back(&mut ctx.world);
    paid.is_some()
}

fn consideration(ctx: &SimContext, payer: i32, receiver: i32, amount: i64) -> ExchangePayment {
    let pair = (currency(ctx, payer), currency(ctx, receiver));
    let rate = ctx
        .world
        .get::<CurrencyState>()
        .rate(pair.0 as usize, pair.1 as usize);
    ExchangePayment {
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
    }
}

/// A row whose receiver is a trading company or a carrier enters it as a paid hire.
pub(crate) fn release(
    ctx: &mut SimContext,
    row: i32,
    employer: i32,
    target: Option<i32>,
    forced: bool,
    purchase: bool,
) -> Result<bool, SimError> {
    let released = release_row(ctx, row, employer, target, forced, purchase)?;
    if released {
        let receiver = ctx.world.get::<AgentTable>().group[row as usize];
        enter_hire(ctx, row, receiver);
    }
    Ok(released)
}

fn release_row(
    ctx: &mut SimContext,
    row: i32,
    employer: i32,
    target: Option<i32>,
    forced: bool,
    purchase: bool,
) -> Result<bool, SimError> {
    let table = ctx.world.get::<ContractTable>();
    let employment = table.intermediation.employment.get(&row);
    let (home, previous) = {
        let agents = ctx.world.get::<AgentTable>();
        (agents.home[row as usize], agents.group[row as usize])
    };
    let return_to = target
        .or_else(|| {
            employment
                .and_then(|work| work.pre_hire_group)
                .or_else(|| succession::return_receiver(ctx, row, employer))
        })
        .filter(|&group| {
            group != employer
                && group_exists(ctx, group)
                && may_receive(ctx, (employer, row), group)
        });
    let was_quarterly =
        quarterly_taxpayer(&ctx.world, Account::Group(employer), ctx.turn()).is_some();
    let same_owner = employment.is_some_and(|work| work.pre_hire_group.is_none())
        && previous == employer
        && !matches!(
            ctx.world.get::<GroupTable>().kind[employer as usize],
            KIND_TRADING_COMPANY | KIND_CARRIER | KIND_STOPPED_COMPANY
        );

    if target.is_none() && same_owner {
        succession::finish_exit(ctx, row, employer, was_quarterly)?;
        return Ok(true);
    }

    let private = ctx.world.get::<GroupTable>().unfunded_private_at(home);
    let receiver = return_to.or(private);
    if receiver == Some(employer)
        && ctx.world.get::<GroupTable>().kind[employer as usize] == KIND_PRIVATE_ENTERPRISE
    {
        succession::finish_exit(ctx, row, employer, was_quarterly)?;
        return Ok(true);
    }

    let final_row = succession::last_specialist_row(ctx, employer, row);
    let accounts = &ctx.world.get::<ContractTable>().partnership.accounts;
    let member = accounts.contains_key(&row);
    let guard = !forced && (receiver.is_none() || member && !final_row);
    let site = Counter::CaptureCompanyExit;
    OpeningCheckpoint::guarded(ctx, site, guard, |ctx, pre_receiver| {
        let mut receiver = receiver.unwrap_or_else(|| private_group(ctx, home));
        if final_row {
            if target.is_none_or(|requested| requested == receiver)
                && succession::close_with_member(ctx, employer, row, receiver, forced, purchase)?
            {
                return Ok(true);
            }
            if !forced {
                defer_final_row_exit(ctx, pre_receiver, row, employer, target, purchase)?;
                return Ok(false);
            }
            // No company takes the row while the retained one may still pass it debts.
            if member && is_partnership(&ctx.world, receiver) {
                receiver = private_group(ctx, home);
            }
        }
        let settle = if final_row { hand_over } else { settle_leaving };
        let leaving = member.then(|| settle(ctx, employer, row));
        let value = row_transfer_values(ctx, row, employer, currency(ctx, employer))
            .ok_or_else(|| SimError::Invalid("missing valuation for departing row".into()))?;
        let paid = succession::pay_exit_consideration(ctx, row, employer, receiver, leaving)?;
        if !paid && !forced && (purchase || value.book.raw() < 0) {
            if let Some(checkpoint) = pre_receiver {
                checkpoint.restore(ctx, Counter::RestoreExitUnpaid)?;
            }
            return Ok(false);
        }
        tax_books::transfer_row_tax_bases(&mut ctx.world, row, employer, receiver);
        succession::finish_exit(ctx, row, receiver, was_quarterly)?;
        let book = leaving.map_or(value.book, |leaving| leaving.sold_book(value.book));
        if !paid && book.raw() > 0 {
            settle_severance(ctx, row, employer, receiver, book);
        }
        if final_row {
            succession::retain_estate(ctx, employer, row, receiver);
        }
        Ok(true)
    })
}

/// The private enterprise at the row's home, founded without coins if there is none.
fn private_group(ctx: &mut SimContext, home: i32) -> i32 {
    let groups = ctx.world.get_mut::<GroupTable>();
    groups
        .unfunded_private_at(home)
        .unwrap_or_else(|| groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false))
}

fn defer_final_row_exit(
    ctx: &mut SimContext,
    pre_receiver: Option<&OpeningCheckpoint>,
    row: i32,
    employer: i32,
    target: Option<i32>,
    purchase: bool,
) -> Result<(), SimError> {
    if let Some(checkpoint) = pre_receiver {
        checkpoint.restore(ctx, Counter::RestoreExitFinalRow)?;
    }
    save_pending_exit(ctx, row, employer, target, purchase);
    Ok(())
}

fn save_pending_exit(
    ctx: &mut SimContext,
    row: i32,
    company: i32,
    receiver: Option<i32>,
    purchase: bool,
) {
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .pending_company_exits
        .insert(
            row,
            PendingCompanyExit {
                company,
                receiver,
                purchase,
            },
        );
}

fn clear_employment(ctx: &mut SimContext, row: i32) {
    let table = ctx.world.get_mut::<ContractTable>();
    table.intermediation.employment.remove(&row);
    let dismissal = table.dismissals.remove(&row);
    table.custody.pending_rows.remove(&row);
    table.intermediation.pending_company_exits.remove(&row);
    if let Some(dismissal) = dismissal.filter(|dismissal| dismissal.trigger.is_some()) {
        MerchantExitStats::dismissed(&mut ctx.world, dismissal.cause);
    }
    end_wait(&mut ctx.world, row);
}

/// The previous opening's outcome may remain after all inputs have been taken.
#[cfg(feature = "testing")]
pub(crate) fn opening_requests_empty(ctx: &SimContext) -> bool {
    ctx.services
        .try_get::<OpeningRequests>()
        .is_none_or(|requests| {
            requests.hires.is_empty()
                && requests.releases.is_empty()
                && requests.roles.is_empty()
                && requests.role_reservations.is_empty()
                && requests.company_exits.is_empty()
        })
}

#[cfg(test)]
#[path = "succession_tests.rs"]
mod succession_tests;
#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
