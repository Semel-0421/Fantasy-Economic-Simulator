//! Quarterly decisions on unsold facility output, before and after clearing.
use super::{FacilityTable, MODE_AUTOMATED};
use crate::agents::cargo::{CargoLot, CargoTable};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::{dispatch_facility_direct, facility_market_holder};
use crate::agents::intermediation::hiring::lifecycle::{
    facility_hire_window_is_open, queue_facility_opening_hire,
};
use crate::agents::intermediation::{DatedHireLoad, HireRequest};
use crate::agents::production::lines::build_lines;
use crate::agents::AgentTable;
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::LotFill;
use crate::economy::settlement::accept_facility_wholesale;
use crate::economy::MarketStore;
use crate::pipeline::{SimPhase, System};
use crate::stats::Account;
use crate::{SimContext, SimError};
use std::collections::BTreeSet;

mod quotes;

pub(crate) struct FacilityRemoteSale;

impl System for FacilityRemoteSale {
    fn id(&self) -> &'static str {
        "agents.facility_remote_sale"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if !quarter_opening(ctx) {
            return Ok(());
        }
        let mut retail = FacilityRetailQuotes::default();
        for lot in stock(ctx) {
            if lot.sell(ctx, &retail)? {
                retail = FacilityRetailQuotes::default();
            }
        }
        Ok(())
    }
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
    let mut assigned = BTreeSet::new();
    let retail = FacilityRetailQuotes::default();
    for lot in stock(ctx) {
        if lot.group < 0 {
            continue;
        }
        let candidate = lot.with_staged(ctx, lot.fill, |ctx| {
            quotes::plan_direct(ctx, lot, &assigned, &retail)
        });
        let Some((row, hire)) = candidate else {
            continue;
        };
        assigned.insert(row);
        let Some(load) = hire else {
            continue;
        };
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
    }
    Ok(())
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
    fn sell(self, ctx: &mut SimContext, retail: &FacilityRetailQuotes) -> Result<bool, SimError> {
        let choice = self.with_staged(ctx, self.fill, |ctx| quotes::best_sale(ctx, self, retail));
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
        self.ship(ctx, fill, choice.method)?;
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
                self.with_staged(ctx, self.fill, |ctx| quote.accept_market_fill(ctx, fill))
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
