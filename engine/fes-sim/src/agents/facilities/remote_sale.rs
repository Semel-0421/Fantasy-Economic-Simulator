//! Quarterly decisions on unsold facility output, before and after clearing.
use super::{FacilityTable, MODE_AUTOMATED};
use crate::agents::cargo::{CargoLot, CargoTable};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::{
    dispatch_facility_direct, facility_market_holder, CarriageQuoteInputs, StagedTitle,
};
use crate::agents::intermediation::hiring::lifecycle::facility_hire_window_is_open;
#[cfg(any(test, feature = "testing"))]
use crate::agents::production::lines::build_lines;
use crate::agents::production::lines::Lines;
use crate::agents::production::lines_cache::shared_lines;
use crate::agents::{AgentTable, ContractTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::LotFill;
use crate::economy::settlement::accept_facility_wholesale;
use crate::economy::MarketStore;
use crate::pipeline::{SimPhase, System};
use crate::probe::Counter;
use crate::stats::Account;
use crate::{SimContext, SimError};
use std::collections::{BTreeMap, BTreeSet};

mod destinations;
mod hire_pass;
mod opening;
mod quotes;
mod sale_pass;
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
        let lots = ctx.timed("facility_remote_sale/stock", shared_stock);
        if lots.is_empty() {
            return Ok(());
        }
        count_origin_goods(ctx, Counter::SaleLotKeys, &lots);
        let inputs = ctx.timed("facility_remote_sale/inputs", |ctx| {
            quotes::QuoteInputs::for_lots(ctx, &lots)
        });
        let mut lots = lots;
        lots.retain(|lot| !planned.contains(&(lot.facility, lot.good)));
        sale_pass::SalePass::new(lots, inputs).run(ctx)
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
    let lots = shared_stock(ctx);
    if lots.is_empty() {
        return Ok(planned);
    }
    let mut shelves: BTreeMap<_, Vec<FacilityLot>> = assignments
        .iter()
        .map(|&(_, employer, load)| ((employer, load), vec![]))
        .collect();
    for lot in lots {
        if let Some(shelf) = shelves.get_mut(&(lot.group, (lot.facility, lot.good))) {
            shelf.push(lot);
        }
    }
    let horizon = WEEKS_PER_QUARTER - ctx.turn();
    let mut inputs = quotes::QuoteInputs::at_horizon(ctx, shelves.values().flatten(), horizon);
    for (row, employer, load) in assignments {
        for lot in &shelves[&(employer, load)] {
            let Some(lot) = lot.on_shelf(ctx) else {
                continue;
            };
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
    let lots = ctx.timed("queue_facility_hires/stock", shared_stock);
    if lots.is_empty() {
        return Ok(());
    }
    count_origin_goods(ctx, Counter::HireLotKeys, &lots);
    let inputs = ctx.timed("queue_facility_hires/inputs", |ctx| {
        quotes::QuoteInputs::for_lots(ctx, &lots)
    });
    hire_pass::HirePass::new(ctx, lots, inputs).run(ctx)
}

/// Probe counter: how many distinct (origin, good) pairs the lots span.
fn count_origin_goods(ctx: &SimContext, counter: Counter, lots: &[FacilityLot]) {
    ctx.world.probe().count_with(counter, || {
        let mut keys: Vec<_> = lots.iter().map(|lot| (lot.origin, lot.good)).collect();
        keys.sort_unstable();
        keys.dedup();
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

    /// The lot with the units that are free on the shelf now; `None` once none is.
    fn on_shelf(self, ctx: &SimContext) -> Option<Self> {
        let LotFill {
            owner, sequence, ..
        } = self.fill;
        let fill =
            ctx.world
                .get::<MarketStore>()
                .quote_named_lot(self.cell, owner, sequence, i32::MAX)?;
        Some(Self { fill, ..self })
    }

    /// The lot after a load of `units` left it; `None` without a load or once nothing is left.
    fn after_load(self, units: i32) -> Option<Self> {
        let fill = (units > 0).then(|| self.fill.without(units))??;
        Some(Self { fill, ..self })
    }

    /// Every field, for comparing lot lists.
    #[cfg(feature = "testing")]
    fn key(&self) -> (i32, i32, i32, usize, i32, LotFill) {
        (
            self.facility,
            self.group,
            self.origin,
            self.cell,
            self.good,
            self.fill,
        )
    }

    fn holder(self) -> i32 {
        facility_market_holder(self.origin)
    }

    fn cargo_lot(fill: LotFill) -> CargoLot {
        CargoLot::in_currency(fill.units, fill.basis, fill.basis_currency)
    }

    /// The whole lot as `stage` would put it in the cargo table.
    fn staged_title(self) -> StagedTitle {
        StagedTitle {
            holder: self.holder(),
            good: self.good,
            owner: self.fill.owner,
            lot: Self::cargo_lot(self.fill),
        }
    }

    fn stage(self, ctx: &mut SimContext, fill: LotFill) {
        ctx.world.get_mut::<CargoTable>().add_titled_lot(
            self.holder(),
            self.good,
            fill.owner,
            None,
            Self::cargo_lot(fill),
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

/// The facility lots a pass compares. The lines come from the shared lines cache: `lines_of` is
/// `build_lines` with the same inputs, then crop yields, which change only `output_mul`; this
/// reads `start`, `is_input` and `output_grades`. The cache reuses a build only while its inputs
/// are unchanged, so the hiring pass, the remote sale and production of one turn build at most
/// once between changes. Testing builds compare the lots with those of a fresh `build_lines`.
fn shared_stock(ctx: &mut SimContext) -> Vec<FacilityLot> {
    if ctx
        .world
        .try_get::<AgentTable>()
        .is_none_or(|rows| rows.count() == 0)
    {
        return Vec::new();
    }
    let lines = shared_lines(ctx);
    ctx.world
        .probe()
        .count(Counter::FacilityStockSharedLines, 1);
    let lots = stock_with(ctx, &lines);
    #[cfg(feature = "testing")]
    assert!(
        lots.iter()
            .map(FacilityLot::key)
            .eq(stock(ctx).iter().map(FacilityLot::key)),
        "facility stock from the shared lines"
    );
    lots
}

/// The facility lots from freshly built lines; the reference of `shared_stock`.
#[cfg(any(test, feature = "testing"))]
fn stock(ctx: &SimContext) -> Vec<FacilityLot> {
    if ctx
        .world
        .try_get::<AgentTable>()
        .is_none_or(|rows| rows.count() == 0)
    {
        return Vec::new();
    }
    let lines = build_lines(
        &ctx.services.database,
        ctx.services.get(),
        ctx.world.get(),
        ctx.services.get(),
        ctx.services.get(),
        ctx.services.get(),
        ctx.world.get(),
        ctx.world.get(),
    );
    stock_with(ctx, &lines)
}

fn eligible_output(
    facilities: &FacilityTable,
    lines: &Lines,
    facility: usize,
    cell: usize,
) -> bool {
    facilities.level[facility] > 0
        && facilities.mode[facility] == MODE_AUTOMATED
        && (lines.start[facility]..lines.start[facility + 1])
            .filter(|&line| lines.is_input[line] == 0)
            .any(|line| {
                lines.output_grades[line]
                    .iter()
                    .any(|&(_, output, _, _)| output == cell as i32)
            })
}

/// The facility lots of `lines`, ordered by facility, cell and sequence. Each cell is looked up
/// once, the origin is found once per cell, and the lots, read in cell and sequence order, are
/// grouped by facility with a stable counting sort. Testing builds compare with
/// `stock_with_reference`.
fn stock_with(ctx: &SimContext, lines: &Lines) -> Vec<FacilityLot> {
    let markets = ctx.world.get::<MarketStore>();
    let facilities = ctx.world.get::<FacilityTable>();
    let keep = |cell: usize, owner: Account| matches!(owner, Account::Facility(id) if eligible_output(facilities, lines, id as usize, cell));
    let mut stock = Vec::new();
    let mut origin = (usize::MAX, 0);
    markets.for_each_named_lot(keep, |cell, fill| {
        let Account::Facility(id) = fill.owner else {
            unreachable!("only facility lots are kept");
        };
        if origin.0 != cell {
            let at = markets
                .market_cell_start
                .partition_point(|&start| start <= cell as i32)
                - 1;
            origin = (cell, at as i32);
        }
        stock.push(FacilityLot {
            facility: id,
            group: facilities.group[id as usize],
            origin: origin.1,
            cell,
            good: markets.cell_good[cell],
            fill,
        });
    });
    // Stable: lots arrive in (cell, sequence) order, so this orders by (facility, cell, sequence).
    stock.sort_by_key(|lot| lot.facility);
    #[cfg(feature = "testing")]
    assert!(
        stock
            .iter()
            .map(FacilityLot::key)
            .eq(stock_with_reference(ctx, lines)
                .iter()
                .map(FacilityLot::key)),
        "facility stock read cell by cell"
    );
    stock
}

/// The facility lots of `lines` read lot by lot; the reference of `stock_with`.
#[cfg(any(test, feature = "testing"))]
fn stock_with_reference(ctx: &SimContext, lines: &Lines) -> Vec<FacilityLot> {
    let markets = ctx.world.get::<MarketStore>();
    let facilities = ctx.world.get::<FacilityTable>();
    let mut stock = Vec::new();
    for (cell, fill) in markets.titled_lots() {
        let Account::Facility(id) = fill.owner else {
            continue;
        };
        let facility = id as usize;
        if !eligible_output(facilities, lines, facility, cell) {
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

#[cfg(test)]
fn definitions() -> (fes_data::database::GameDatabase, fes_data::MapDef) {
    use fes_core::testing::flat_free_data_dir;
    use fes_data::{database::GameDatabase, FileDataSource, MapDef};

    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    (db, MapDef::load(&source).unwrap())
}

/// A world of `definitions` where the first quarter after the opening one begins.
#[cfg(test)]
fn opening() -> crate::Simulation {
    let (db, map) = definitions();
    let builder = crate::SimulationBuilder::new(db, map, 42);
    let mut sim = builder.with_default_modules().unwrap().build().unwrap();
    sim.set_workers(1);
    while sim.turn() < WEEKS_PER_QUARTER {
        sim.step().unwrap();
    }
    sim
}

/// The first lot of each facility on each shelf.
#[cfg(test)]
fn shelves(ctx: &SimContext) -> Vec<FacilityLot> {
    let mut lots = stock(ctx);
    lots.dedup_by_key(|lot| (lot.facility, lot.cell));
    lots
}

/// Two worlds read from `opening`, each with ten more deliveries to the shelf of `lot` by its
/// owner, each more than a vehicle carries: apart in the first, joined in the second. With those
/// deliveries as the passes see them.
#[cfg(test)]
fn delivered(opening: &[u8], lot: FacilityLot) -> [(crate::Simulation, Vec<FacilityLot>); 2] {
    [false, true].map(|joined| {
        let (db, map) = definitions();
        let mut sim = crate::Simulation::load(db, map, opening).unwrap();
        sim.set_workers(1);
        let ctx = sim.context_mut();
        let markets = ctx.world.get_mut::<MarketStore>();
        let first = markets.lots.arrival_cutoff();
        for _ in 0..10 {
            assert!(markets.consign_owned(lot.cell, lot.fill.owner, 1_000));
        }
        if joined {
            crate::economy::markets::join_deliveries(ctx);
        }
        let mut lots = stock(ctx);
        lots.retain(|lot| lot.fill.sequence >= first);
        assert_eq!(lots.len(), if joined { 1 } else { 10 });
        (sim, lots)
    })
}
