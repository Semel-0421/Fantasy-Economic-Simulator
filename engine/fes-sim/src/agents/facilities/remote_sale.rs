//! Quarterly decisions on unsold facility output, before and after clearing.
use super::{FacilityTable, MODE_AUTOMATED};
use crate::agents::cargo::{CargoLot, CargoTable};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::utilisation::record_compared_load;
use crate::agents::intermediation::carriage::{
    dispatch_facility_direct, facility_market_holder, CarriageQuoteInputs,
};
use crate::agents::intermediation::hiring::lifecycle::{
    facility_hire_window_is_open, queue_facility_opening_hire,
};
use crate::agents::intermediation::{DatedHireLoad, HireRequest};
use crate::agents::production::lines::build_lines;
use crate::agents::{AgentTable, ContractTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::LotFill;
use crate::economy::settlement::accept_facility_wholesale;
use crate::economy::MarketStore;
use crate::pipeline::{SimPhase, System};
use crate::probe::Counter;
use crate::stats::Account;
use crate::{SimContext, SimError};
use std::collections::BTreeSet;

mod destinations;
mod opening;
mod quotes;
mod scratch;

pub(crate) use opening::plan_opening;

pub(crate) struct FacilityRemoteSale;

impl System for FacilityRemoteSale {
    fn id(&self) -> &'static str {
        "agents.facility_remote_sale"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let planned = if (0..WEEKS_PER_QUARTER).contains(&ctx.turn()) {
            ctx.timed("facility_remote_sale/planned_loads", sell_planned_loads)?
        } else {
            BTreeSet::new()
        };
        if !quarter_opening(ctx) {
            return Ok(());
        }
        let lots = ctx.timed("facility_remote_sale/stock", |ctx| stock(ctx));
        if lots.is_empty() {
            return Ok(());
        }
        count_origin_goods(ctx, Counter::SaleLotKeys, &lots);
        let mut retail = FacilityRetailQuotes::default();
        let mut inputs = ctx.timed("facility_remote_sale/inputs", |ctx| {
            quotes::QuoteInputs::for_lots(ctx, &lots)
        });
        let mut scratch = scratch::QuoteScratch::default();
        for lot in lots {
            if planned.contains(&(lot.facility, lot.good)) {
                continue;
            }
            if lot.sell(ctx, &retail, &mut inputs, &mut scratch)? {
                retail = FacilityRetailQuotes::default();
            }
        }
        Ok(())
    }
}

/// A never-signed first-quarter workload, keyed by facility and grade across save/reload.
pub(crate) fn planned_load_id(ctx: &SimContext, facility: i32, good: i32) -> Option<i32> {
    let goods = i32::try_from(ctx.services.database.good_count()).ok()?;
    if facility < 0 || !(0..goods).contains(&good) {
        return None;
    }
    facility
        .checked_mul(goods)?
        .checked_add(good)?
        .checked_add(2)?
        .checked_neg()
}

fn planned_workload(ctx: &SimContext, id: i32) -> Option<(i32, i32)> {
    let slot = id.checked_neg()?.checked_sub(2)?;
    let goods = i32::try_from(ctx.services.database.good_count()).ok()?;
    (slot >= 0 && goods > 0).then(|| (slot / goods, slot % goods))
}

/// Depart at most once per opening assignment, from its actual surviving shelf title.
fn sell_planned_loads(ctx: &mut SimContext) -> Result<BTreeSet<(i32, i32)>, SimError> {
    let Some(table) = ctx.world.try_get::<ContractTable>() else {
        return Ok(BTreeSet::new());
    };
    let assignments: Vec<_> = table
        .intermediation
        .loads
        .iter()
        .filter_map(|(&row, assignment)| {
            let workload = planned_workload(ctx, assignment.load)?;
            Some((row, assignment.employer, workload))
        })
        .collect();
    if assignments.is_empty() {
        return Ok(BTreeSet::new());
    }
    let planned = assignments
        .iter()
        .map(|&(_, _, workload)| workload)
        .collect();
    let mut retail = FacilityRetailQuotes::default();
    let lots = stock(ctx);
    if lots.is_empty() {
        return Ok(planned);
    }
    let mut inputs = quotes::QuoteInputs::new(ctx);
    for (row, employer, (facility, good)) in assignments {
        for &lot in &lots {
            if lot.facility != facility || lot.good != good || lot.group != employer {
                continue;
            }
            let choice = lot.with_staged(ctx, lot.fill, |ctx| {
                quotes::opening_direct(ctx, lot, row, &retail, Some(&inputs))
            });
            if lot.sell_choice(ctx, choice, &mut inputs)? {
                ctx.world
                    .get_mut::<ContractTable>()
                    .intermediation
                    .loads
                    .remove(&row);
                retail = FacilityRetailQuotes::default();
                break;
            }
        }
    }
    Ok(planned)
}

/// The work considered for employment is transient. Market orders can still
/// consume every unit before the Finance phase evaluates the remaining stock.
pub(crate) fn queue_facility_hires(ctx: &mut SimContext) -> Result<(), SimError> {
    if !quarter_opening(ctx)
        || ctx.world.try_get::<FacilityTable>().is_none()
        || !facility_hire_window_is_open(ctx)
    {
        return Ok(());
    }
    if ctx.turn() == 0
        && ctx
            .world
            .try_get::<ContractTable>()
            .is_some_and(|contracts| !contracts.intermediation.opening_utilisation.is_empty())
    {
        return Ok(());
    }
    let mut assigned = BTreeSet::new();
    let retail = FacilityRetailQuotes::default();
    let lots = ctx.timed("queue_facility_hires/stock", |ctx| stock(ctx));
    if lots.is_empty() {
        return Ok(());
    }
    count_origin_goods(ctx, Counter::HireLotKeys, &lots);
    let inputs = ctx.timed("queue_facility_hires/inputs", |ctx| {
        quotes::QuoteInputs::for_lots(ctx, &lots)
    });
    // Nothing the scratch depends on changes inside this loop.
    let scratch = scratch::QuoteScratch::default();
    let lot_loop = ctx.world.probe().timer();
    for lot in lots {
        if lot.group < 0 {
            ctx.world.probe().count(Counter::HireLotsWithoutGroup, 1);
            continue;
        }
        let mark = ctx.world.probe().timer();
        lot.stage(ctx, lot.fill);
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/stage", mark);
        let mark = ctx.world.probe().timer();
        let candidate =
            quotes::plan_direct(ctx, lot, &assigned, &retail, Some(&inputs), Some(&scratch));
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/plan_direct", mark);
        let mark = ctx.world.probe().timer();
        lot.unstage(ctx, lot.fill.units);
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/unstage", mark);
        let Some(candidate) = candidate else {
            continue;
        };
        if ctx.turn() > 0 {
            if let Some(weeks) = candidate.travel_weeks {
                let home = ctx.world.get::<FacilityTable>().node[lot.facility as usize];
                let mark = ctx.world.probe().timer();
                record_compared_load(ctx, home, weeks);
                ctx.world
                    .probe()
                    .stop("queue_facility_hires/lot_loop/record_compared_load", mark);
            }
        }
        let Some((row, hire)) = candidate.hire else {
            continue;
        };
        assigned.insert(row);
        let Some(load) = hire else {
            continue;
        };
        let mark = ctx.world.probe().timer();
        queue_facility_opening_hire(
            ctx,
            HireRequest {
                employer: lot.group,
                row,
                loads: vec![DatedHireLoad {
                    load: load.load,
                    departure: ctx.turn(),
                    available_again: ctx.turn() + load.weeks,
                    trip_cost: load.trip_cost,
                    outside: load.outside,
                }],
            },
        )?;
        ctx.world
            .probe()
            .stop("queue_facility_hires/lot_loop/opening_hire", mark);
    }
    ctx.world
        .probe()
        .stop("queue_facility_hires/lot_loop", lot_loop);
    Ok(())
}

/// Probe counter: how many distinct (origin, good) pairs the lots span.
fn count_origin_goods(ctx: &SimContext, counter: Counter, lots: &[FacilityLot]) {
    ctx.world.probe().count_with(counter, || {
        let keys: BTreeSet<_> = lots.iter().map(|lot| (lot.origin, lot.good)).collect();
        keys.len() as u64
    });
}

fn quarter_opening(ctx: &SimContext) -> bool {
    ctx.turn() >= 0 && ctx.turn() % WEEKS_PER_QUARTER == 0
}

#[derive(Clone, Copy)]
struct FacilityLot {
    facility: i32,
    group: i32,
    origin: i32,
    cell: usize,
    good: i32,
    fill: LotFill,
}

impl FacilityLot {
    fn sell(
        self,
        ctx: &mut SimContext,
        retail: &FacilityRetailQuotes,
        inputs: &mut quotes::QuoteInputs,
        scratch: &mut scratch::QuoteScratch,
    ) -> Result<bool, SimError> {
        let choice = ctx.timed("facility_remote_sale/best_sale", |ctx| {
            self.with_staged(ctx, self.fill, |ctx| {
                quotes::best_sale(ctx, self, retail, Some(inputs), Some(scratch))
            })
        });
        if choice.is_some() {
            // A sale attempt may change contracts, cargo, rows and shelves.
            scratch.clear();
        }
        let sell = |ctx: &mut SimContext| self.sell_choice(ctx, choice, inputs);
        ctx.timed("facility_remote_sale/sell", sell)
    }

    fn sell_choice(
        self,
        ctx: &mut SimContext,
        choice: Option<quotes::Choice>,
        inputs: &mut quotes::QuoteInputs,
    ) -> Result<bool, SimError> {
        let Some(choice) = choice else {
            return Ok(false);
        };
        if let quotes::Method::Wholesale(quote) = choice.method {
            return Ok(accept_facility_wholesale(ctx, quote));
        }
        let Some(fill) = ctx.world.get::<MarketStore>().quote_named_lot(
            self.cell,
            self.fill.owner,
            self.fill.sequence,
            choice.units,
        ) else {
            return Ok(false);
        };
        let first_id = ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .next_contract_id;
        self.ship(ctx, fill, choice.method, &inputs.carriage)?;
        inputs.carriage.add_commitments(ctx, first_id);
        Ok(true)
    }

    fn holder(self) -> i32 {
        facility_market_holder(self.origin)
    }

    fn stage(self, ctx: &mut SimContext, fill: LotFill) {
        ctx.world.get_mut::<CargoTable>().add_titled_lot(
            self.holder(),
            self.good,
            fill.owner,
            None,
            CargoLot::in_currency(fill.units, fill.basis, fill.basis_currency),
        );
    }

    fn unstage(self, ctx: &mut SimContext, units: i32) {
        ctx.world.get_mut::<CargoTable>().take_available_title(
            self.holder(),
            self.good,
            self.fill.owner,
            units,
        );
    }

    fn with_staged<T>(
        self,
        ctx: &mut SimContext,
        fill: LotFill,
        operation: impl FnOnce(&mut SimContext) -> T,
    ) -> T {
        self.stage(ctx, fill);
        let result = operation(ctx);
        self.unstage(ctx, fill.units);
        result
    }

    fn ship(
        self,
        ctx: &mut SimContext,
        fill: LotFill,
        method: quotes::Method,
        inputs: &CarriageQuoteInputs,
    ) -> Result<(), SimError> {
        match method {
            quotes::Method::Direct { row, destination } => {
                self.stage(ctx, fill);
                let result = dispatch_facility_direct(
                    ctx,
                    row,
                    self.facility,
                    self.holder(),
                    destination,
                    self.good,
                    fill.units,
                );
                if result.is_err() {
                    self.unstage(ctx, fill.units);
                }
                result
            }
            quotes::Method::Outside(quote) => self
                .with_staged(ctx, fill, |ctx| quote.accept_market_fill(ctx, fill))
                .map(|_| ()),
            quotes::Method::Agency(quote) => {
                // The requote needs the whole offered lot even when the leg takes part of it.
                self.with_staged(ctx, self.fill, |ctx| {
                    quote.accept_market_fill(ctx, fill, Some(inputs))
                })
                .map(|_| ())
            }
            quotes::Method::Wholesale(_) => unreachable!("wholesale consumes shelf stock itself"),
        }?;
        assert!(ctx
            .world
            .get_mut::<MarketStore>()
            .withdraw_named_lot(self.cell, fill));
        Ok(())
    }
}

fn stock(ctx: &SimContext) -> Vec<FacilityLot> {
    if ctx
        .world
        .try_get::<AgentTable>()
        .is_none_or(|rows| rows.count() == 0)
    {
        return Vec::new();
    }
    let markets = ctx.world.get::<MarketStore>();
    let facilities = ctx.world.get::<FacilityTable>();
    let lines = build_lines(
        &ctx.services.database,
        ctx.services.get(),
        markets,
        ctx.services.get(),
        ctx.services.get(),
        ctx.services.get(),
        facilities,
        ctx.world.get(),
    );
    let eligible = |facility: usize, cell: usize| {
        facilities.level[facility] > 0
            && facilities.mode[facility] == MODE_AUTOMATED
            && (lines.start[facility]..lines.start[facility + 1])
                .filter(|&line| lines.is_input[line] == 0)
                .any(|line| {
                    lines.output_grades[line]
                        .iter()
                        .any(|&(_, output, _, _)| output == cell as i32)
                })
    };
    let mut stock = Vec::new();
    for (cell, fill) in markets.titled_lots() {
        let Account::Facility(id) = fill.owner else {
            continue;
        };
        let facility = id as usize;
        if !eligible(facility, cell) {
            continue;
        }
        let Some(fill) = markets.quote_named_lot(cell, fill.owner, fill.sequence, fill.units)
        else {
            continue;
        };
        let origin = markets
            .market_cell_start
            .partition_point(|&start| start <= cell as i32)
            - 1;
        stock.push(FacilityLot {
            facility: id,
            group: facilities.group[facility],
            origin: origin as i32,
            cell,
            good: markets.cell_good[cell],
            fill,
        });
    }
    stock.sort_by_key(|lot| (lot.facility, lot.cell, lot.fill.sequence));
    stock
}
