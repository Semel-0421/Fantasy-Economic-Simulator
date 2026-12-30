//! `agents.demand_forecast` (C# `DemandForecastSystem`, DEC-085, DEC-091): quarterly, with
//! `production.forecast_enabled`, the share of capacity makers selling at each market plan to run
//! at. Households' wants are carried up the chain through the inputs and aids of the makers they
//! set running; makers serve their own market first, then what the nation's other markets lack.
use super::buildings::temple::{chest_of, payable};
use super::eras::TradeState;
use super::facilities::closing::is_closing;
use super::facilities::{FacilityTable, OWNER_PLAYER};
use super::investment::output_scale;
use super::order_system::QUARTER_WEEKS;
use super::orders::{DemandForecast, OrderTable, RecipePlan};
use super::production::lines::{input_cells, output_cells, Lines};
use super::purses::PurseState;
use super::requests::post::fillable_units;
use super::splendour::{place_pace, shows};
use crate::context::{Services, SimContext};
use crate::economy::markets::ShelfView;
use crate::economy::pricing::demand::{cell_base, weekly, DemandParams, WeeklyWish};
use crate::economy::pricing::fresh::FreshGroups;
use crate::economy::pricing::luxury::luxury_weights;
use crate::economy::pricing::luxury_share;
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketFlows, MarketStore};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::schedule::TierSchedule;
use crate::seasons::offer::{free_stock, shelf_weeks};
use crate::stats::Account;
use crate::world::{NodeTable, RoadDistances, WorldState};
use fes_core::{Fx, IndustryTier};
use fes_data::database::GameDatabase;
use fes_data::defs::{GoodDef, RecipeLine};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

mod bid_pass;
pub(crate) use bid_pass::{RetailRegions, RetailScratch};

/// C# `FinanceOrder.DemandForecast`.
pub const ORDER: i32 = sim_order::LATE + 24;
/// Enough for the longest chain, tools to bars to ore.
const CHAIN_PASSES: usize = 6;

/// C# `HouseholdDemand.AtAnchor`: units a week a cell's households take of a good at what the
/// markets say it usually costs, if it is in trade.
pub fn at_anchor(
    p: &DemandParams,
    config: &SimulationConfig,
    level: usize,
    (good, markets): (&GoodDef, &MarketStore),
    price_index: i64,
    necessity_weight: i64,
    luxury_weight: i64,
) -> i64 {
    let need = markets.need_of(good);
    if need <= 0 {
        return 0;
    }
    let (base, anchor) = cell_base(
        need,
        good.base_price,
        config.level_demand_weight[level].raw(),
        Fx::ONE_RAW,
        price_index,
    );
    let usual = i64::from(markets.good_usual_price[good.id.0 as usize]);
    let price = Fx::round_shift(usual.wrapping_mul(price_index));
    weekly(
        p,
        base,
        price.min(i64::from(i32::MAX)) as i32,
        anchor,
        luxury_share(config, good).raw(),
        necessity_weight,
        luxury_weight,
    )
    .units
}

/// The share of its capacity each facility plans to run at: the plan of its recipe at the market
/// of its first output, full where it has none.
pub(crate) fn facility_plans(world: &WorldState, db: &GameDatabase, lines: &Lines) -> Vec<i64> {
    let facilities = world.get::<FacilityTable>();
    let forecast = world.get::<DemandForecast>();
    let plan = |f| {
        let cell = output_cells(lines, f).next().filter(|&cell| cell >= 0)?;
        let recipe = facilities.recipe_of(db, f).index as usize;
        Some(forecast.plan_of(db, cell as usize, recipe))
    };
    let planned = |f| plan(f).unwrap_or(DemandForecast::START_PLAN);
    (0..facilities.count()).map(planned).collect()
}

/// One kind of maker selling at one market, keyed by the cell of its first output and its recipe.
#[derive(Clone, Copy)]
struct Makers {
    cell: usize,
    recipe: usize,
    /// Raw Fx: recipe runs a quarter at full capacity.
    runs: i64,
    /// Where its output cells start in the line list, then its inputs and aids.
    first_line: usize,
    planned: RecipePlan,
    /// Raw Fx: the plan by what they sell at their cell, which may not be what makers of machines
    /// run for.
    sells: i64,
}

/// `agents.demand_forecast`. Every field is scratch, rebuilt at each run.
#[derive(Default)]
pub struct DemandForecastSystem {
    makers: Vec<Makers>,
    lines: Vec<i32>,
    fed_cells: Vec<usize>,
    cell_purse: Vec<usize>,
    makers_at: Vec<i32>,
    is_fed: Vec<bool>,
    households: Vec<i64>,
    ordered: Vec<i64>,
    /// The cells with machines their buyers did not find, and how many.
    wished: Vec<(usize, i64)>,
    industry: Vec<i64>,
    next_industry: Vec<i64>,
    capacity: Vec<i64>,
    need: Vec<i64>,
    unmet: Vec<i64>,
    spare: Vec<i64>,
    surplus: Vec<i64>,
}

impl System for DemandForecastSystem {
    fn id(&self) -> &'static str {
        "agents.demand_forecast"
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
        if !db.config.forecast_enabled || turn == 0 || turn % QUARTER_WEEKS != 0 {
            return Ok(());
        }
        let lines = super::production::lines_of(ctx);
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        self.size(world, db, nodes);
        self.measure_markets(world, db, nodes);
        self.list_makers(world, db, &lines);
        self.take_wishes(world.get_mut::<TradeState>());
        let markets = world.get::<MarketStore>();
        let state = world.get::<DemandForecast>();
        let run = Run {
            db,
            good_count: db.good_count(),
            cell_good: &markets.cell_good,
            stock: &state.stock_at_start,
            forecast: &state.forecast,
            kept: shelf_weeks(&ctx.services, markets, turn),
        };
        self.measure_needs(&run);
        for pass in 0..CHAIN_PASSES {
            if pass > 0 {
                self.measure_fed_cells(&run);
            }
            self.plan_makers(&run);
        }
        self.write_plans(world.get_mut::<DemandForecast>());
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        self.live_demand()
    }
}
impl DemandForecastSystem {
    #[cfg(feature = "testing")]
    fn live_demand(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        let field = |name, values| LiveValue::new(name, Written::QuarterOpening, values);
        vec![
            field(
                "DemandForecastSystem.makers",
                self.makers
                    .iter()
                    .flat_map(|m| {
                        [
                            m.cell as i64,
                            m.recipe as i64,
                            m.runs,
                            m.first_line as i64,
                            m.planned.plan(),
                        ]
                    })
                    .collect(),
            ),
            field(
                "DemandForecastSystem.lines",
                self.lines.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "DemandForecastSystem.fed_cells",
                self.fed_cells.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "DemandForecastSystem.makers_at",
                self.makers_at.iter().map(|&x| x as i64).collect(),
            ),
            field(
                "DemandForecastSystem.is_fed",
                self.is_fed.iter().map(|&x| x as i64).collect(),
            ),
            field("DemandForecastSystem.households", self.households.clone()),
            field("DemandForecastSystem.ordered", self.ordered.clone()),
            field("DemandForecastSystem.industry", self.industry.clone()),
            field(
                "DemandForecastSystem.next_industry",
                self.next_industry.clone(),
            ),
            field("DemandForecastSystem.capacity", self.capacity.clone()),
            field("DemandForecastSystem.need", self.need.clone()),
            field("DemandForecastSystem.unmet", self.unmet.clone()),
            field("DemandForecastSystem.spare", self.spare.clone()),
            field("DemandForecastSystem.surplus", self.surplus.clone()),
        ]
    }
}

/// What the passes read, looked up once per run rather than per cell.
struct Run<'a> {
    db: &'a GameDatabase,
    good_count: usize,
    cell_good: &'a [i32],
    stock: &'a [i64],
    forecast: &'a [i64],
    /// Per cell: weeks a kept seasonal stock must last.
    kept: Vec<Option<i32>>,
}

impl Run<'_> {
    fn good_of(&self, c: usize) -> usize {
        self.cell_good[c] as usize
    }
}

impl DemandForecastSystem {
    fn size(&mut self, world: &WorldState, db: &GameDatabase, nodes: &NodeTable) {
        let markets = world.get::<MarketStore>();
        let purses = world.get::<PurseState>();
        let cells = markets.cell_count();
        let per_good = purses.count() * db.good_count();
        if self.cell_purse.len() == cells && self.unmet.len() == per_good {
            return;
        }
        self.cell_purse = vec![0; cells];
        for n in 0..nodes.count() {
            let start = markets.market_cell_start[n] as usize;
            let end = start + markets.market_cell_count[n] as usize;
            for c in start..end {
                self.cell_purse[c] = purses.node_float[n] as usize;
            }
        }
        self.makers_at = vec![-1; cells];
        self.is_fed = vec![false; cells];
        self.fed_cells.clear();
        for v in [
            &mut self.households,
            &mut self.ordered,
            &mut self.industry,
            &mut self.next_industry,
            &mut self.capacity,
            &mut self.need,
        ] {
            *v = vec![0; cells];
        }
        for v in [&mut self.unmet, &mut self.spare, &mut self.surplus] {
            *v = vec![0; per_good];
        }
    }

    /// C# `MeasureMarkets`.
    fn measure_markets(&mut self, world: &mut WorldState, db: &GameDatabase, nodes: &NodeTable) {
        let config = &db.config;
        let demand = DemandParams::from_config(config);
        self.ordered.fill(0);
        let markets = world.get::<MarketStore>();
        let population = world.get::<HouseholdState>();
        let currency = world.get::<CurrencyState>();
        for n in 0..nodes.count() {
            let level = usize::from(nodes.level[n]);
            let start = markets.market_cell_start[n] as usize;
            let end = start + markets.market_cell_count[n] as usize;
            let index = currency.price_index[nodes.continent[n] as usize].raw();
            let necessity = population.necessity_weight(n, level, config).raw();
            let luxury = population.luxury_weight(n, level, config).raw();
            for c in start..end {
                let good = (&db.goods[markets.cell_good[c] as usize], markets);
                let at = at_anchor(&demand, config, level, good, index, necessity, luxury);
                self.households[c] = at * i64::from(QUARTER_WEEKS);
            }
        }
        // `need` is scratch here (measure_needs rewrites every cell): the stock, so the forecast
        // state can be written without holding the market store.
        for (c, need) in self.need.iter_mut().enumerate() {
            let node = markets.market_for_cell(c);
            *need = fillable_units(world, nodes, c, node, Account::Genesis);
        }
        let state = world.get_mut::<DemandForecast>();
        for (c, &stock) in self.need.iter().enumerate() {
            let supplied = state.stock_at_start[c] + state.produced[c] - state.spoiled[c];
            let left = (supplied - stock).max(0);
            state.stock_at_start[c] = stock;
            state.produced[c] = 0;
            state.spoiled[c] = 0;
            state.forecast[c] = (state.forecast[c] + left) / 2;
        }
        let orders = world.get::<OrderTable>();
        for r in 0..orders.count() {
            if orders.ready_turn[r] < 0 {
                self.ordered[orders.cell[r] as usize] += i64::from(orders.quantity[r]);
            }
        }
    }

    /// What industry asks for before any maker is planned: the machines wished for (era change M3).
    fn take_wishes(&mut self, trade: &mut TradeState) {
        let wishes = std::mem::take(&mut trade.wishes).into_iter();
        self.wished = wishes.map(|(cell, units)| (cell as usize, units)).collect();
        self.industry.fill(0);
        for &(cell, units) in &self.wished {
            self.industry[cell] = units;
        }
    }

    /// C# `ListMakers`.
    fn list_makers(&mut self, world: &WorldState, db: &GameDatabase, lines: &Lines) {
        self.makers.clear();
        self.lines.clear();
        for &cell in &self.fed_cells {
            self.is_fed[cell] = false;
        }
        self.fed_cells.clear();
        self.makers_at.fill(-1);
        self.capacity.fill(0);
        let facilities = world.get::<FacilityTable>();
        let makes = |&f: &usize| facilities.level[f] > 0 && !is_closing(world, f);
        for f in (0..facilities.count()).filter(makes) {
            self.list_maker(facilities, db, lines, f);
        }
        for m in &self.makers {
            let outputs = &db.recipes[m.recipe].outputs;
            let cells = &self.lines[m.first_line..m.first_line + outputs.len()];
            for (output, &cell) in outputs.iter().zip(cells).filter(|(_, &c)| c >= 0) {
                self.capacity[cell as usize] += Fx::mul_int_raw(i64::from(output.quantity), m.runs);
            }
        }
    }

    /// C# `ListMaker`.
    fn list_maker(
        &mut self,
        facilities: &FacilityTable,
        db: &GameDatabase,
        lines: &Lines,
        f: usize,
    ) {
        let config = &db.config;
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = facilities.recipe_of(db, f);
        let made_by = recipe.index as usize;
        if facilities.owner[f] == OWNER_PLAYER || recipe.outputs.is_empty() {
            return;
        }
        if def.tier == IndustryTier::Primary && !config.forecast_primary {
            return;
        }
        let Some(cell) = output_cells(lines, f).next().filter(|&c| c >= 0) else {
            return;
        };
        let cell = cell as usize;
        // `makers_at` is the cell's first maker; another recipe there is its own maker after it.
        let first = self.makers_at[cell];
        let mut at = if first < 0 {
            -1
        } else {
            self.makers[first as usize..]
                .iter()
                .position(|m| m.cell == cell && m.recipe == made_by)
                .map_or(-1, |i| first + i as i32)
        };
        if at < 0 {
            at = self.makers.len() as i32;
            if first < 0 {
                self.makers_at[cell] = at;
            }
            self.makers.push(Makers {
                cell,
                recipe: made_by,
                runs: 0,
                first_line: self.lines.len(),
                planned: RecipePlan::default(),
                sells: 0,
            });
            self.add_lines(lines, f);
            self.add_fed_lines(lines, f);
        }
        self.makers[at as usize].runs +=
            output_scale(facilities.level[f], config).raw() * i64::from(QUARTER_WEEKS);
    }

    fn add_lines(&mut self, lines: &Lines, f: usize) {
        self.lines.extend(output_cells(lines, f));
    }

    /// The cells the facility's inputs, then its aids are bought at.
    fn add_fed_lines(&mut self, lines: &Lines, f: usize) {
        let first = self.lines.len();
        self.lines.extend(input_cells(lines, f));
        for k in first..self.lines.len() {
            let cell = self.lines[k];
            if cell < 0 || self.is_fed[cell as usize] {
                continue;
            }
            self.is_fed[cell as usize] = true;
            self.fed_cells.push(cell as usize);
        }
    }

    /// C# `PlanMakers`: one step up the chain.
    fn plan_makers(&mut self, run: &Run) {
        for &cell in &self.fed_cells {
            self.next_industry[cell] = 0;
        }
        for &(cell, units) in &self.wished {
            self.next_industry[cell] = units;
        }
        for m in 0..self.makers.len() {
            let makers = self.makers[m];
            let recipe = &run.db.recipes[makers.recipe];
            let machine = run.db.machine_output(makers.recipe);
            let own = match machine.filter(|_| recipe.outputs.len() > 1) {
                None => self.plan_for(run, &makers, |_| true),
                Some(machine) => RecipePlan::of_machine(
                    self.plan_for(run, &makers, |i| i == machine),
                    self.plan_for(run, &makers, |i| i != machine),
                ),
            };
            let is_first = machine == Some(0);
            let sells = if is_first { own.asked } else { own.rest };
            (self.makers[m].planned, self.makers[m].sells) = (own, sells);
            let mut line = makers.first_line + recipe.outputs.len();
            let planned = (Fx::from_raw(own.plan()) * Fx::from_raw(makers.runs)).raw();
            line = self.add_industry(&recipe.inputs, line, planned);
            self.add_industry(&recipe.aids, line, planned);
        }
        std::mem::swap(&mut self.industry, &mut self.next_industry);
    }

    /// What these makers plan for the outputs of their recipe that `counts` picks by index.
    fn plan_for(&self, run: &Run, makers: &Makers, counts: impl Fn(usize) -> bool) -> RecipePlan {
        let outputs = run.db.recipes[makers.recipe].outputs.iter().enumerate();
        let (mut target, mut capacity) = (0i64, 0i64);
        for (i, output) in outputs.filter(|&(i, _)| counts(i)) {
            let cell = self.lines[makers.first_line + i];
            let share = Fx::mul_int_raw(i64::from(output.quantity), makers.runs);
            capacity += share;
            target += self.target_part(run, cell, share);
        }
        let used = Fx::from_ratio(target, capacity.max(1));
        let plan = Fx::clamp(used, run.db.config.forecast_min_plan, Fx::ONE);
        RecipePlan::new(plan.raw(), used.raw())
    }

    fn write_plans(&self, state: &mut DemandForecast) {
        state.plan.fill(DemandForecast::START_PLAN);
        state.by_recipe.clear();
        for m in &self.makers {
            state.plan[m.cell] = 0;
        }
        for m in &self.makers {
            let of_cell = &mut state.plan[m.cell];
            *of_cell = (*of_cell).max(m.sells);
            let key = (m.cell as i32, m.recipe as u32);
            state.by_recipe.insert(key, m.planned);
        }
    }

    /// What an output line's share of its cell's capacity should make.
    fn target_part(&self, run: &Run, cell: i32, share: i64) -> i64 {
        if cell < 0 {
            return 0;
        }
        let cell = cell as usize;
        self.served(run, cell) * share / self.capacity[cell].max(1)
    }

    /// C# `MeasureNeeds`.
    fn measure_needs(&mut self, run: &Run) {
        self.unmet.fill(0);
        self.spare.fill(0);
        self.surplus.fill(0);
        self.next_industry.fill(0);
        for c in 0..self.need.len() {
            let wanted = self.wanted(run, c, self.industry[c]);
            self.tally(run, c, wanted, 1);
        }
    }

    /// C# `MeasureFedCells`: after a pass `next_industry` holds what the cells were measured with.
    fn measure_fed_cells(&mut self, run: &Run) {
        for i in 0..self.fed_cells.len() {
            let c = self.fed_cells[i];
            if self.industry[c] == self.next_industry[c] {
                continue;
            }
            let old = self.wanted(run, c, self.next_industry[c]);
            self.tally(run, c, old, -1);
            let new = self.wanted(run, c, self.industry[c]);
            self.tally(run, c, new, 1);
        }
    }

    fn wanted(&self, run: &Run, c: usize, industry: i64) -> i64 {
        let config = &run.db.config;
        let households = config.forecast_household_weight;
        let forecast = households.mul_int(self.households[c] + industry)
            + (Fx::ONE - households).mul_int(run.forecast[c]);
        let cover = if run.db.goods[run.good_of(c)].traits.made_to_order {
            0
        } else {
            config.forecast_cover.mul_int(forecast)
        };
        forecast + cover + self.ordered[c]
    }

    fn tally(&mut self, run: &Run, c: usize, wanted: i64, sign: i64) {
        let k = self.cell_purse[c] * run.good_count + run.good_of(c);
        let weekly = wanted / i64::from(QUARTER_WEEKS);
        let stock = free_stock(run.stock[c], weekly, run.kept[c]);
        let need = (wanted - stock).max(0);
        self.need[c] = need;
        self.surplus[k] += sign * (stock - wanted).max(0);
        self.unmet[k] += sign * (need - self.capacity[c]).max(0);
        self.spare[k] += sign * (self.capacity[c] - need).max(0);
    }

    /// C# `Served`: the cell's own need, and its makers' part of what other markets lack.
    fn served(&self, run: &Run, cell: usize) -> i64 {
        let k = self.cell_purse[cell] * run.good_count + run.good_of(cell);
        let own = self.need[cell].min(self.capacity[cell]);
        let spare = self.capacity[cell] - own;
        let lacking = (self.unmet[k] - self.surplus[k]).max(0);
        if self.spare[k] <= 0 {
            own
        } else {
            own + spare.min(lacking * spare / self.spare[k])
        }
    }

    fn add_industry(&mut self, lines: &[RecipeLine], line: usize, planned: i64) -> usize {
        let cells = &self.lines[line..line + lines.len()];
        for (input, &cell) in lines.iter().zip(cells).filter(|(_, &c)| c >= 0) {
            self.next_industry[cell as usize] +=
                Fx::mul_int_raw(i64::from(input.quantity), planned);
        }
        line + lines.len()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RetailQueue {
    pub room: i32,
    pub units: i64,
    pub ahead: i64,
    pub taxed: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RetailPrice {
    Anchor(i64),
    Observed(i64),
}

/// The same funded retail queue and price signal used by wholesale and agency.
#[derive(Clone, Copy)]
pub(crate) struct RetailProjection {
    pub queue: RetailQueue,
    pub price: RetailPrice,
    pub funded_sales: i64,
    pub next_clearance: i32,
    pub period: i32,
}

impl RetailProjection {
    pub(crate) fn at(ctx: &SimContext, node: i32, cell: usize) -> Self {
        Self::on(ctx, &ShelfView::live(ctx.world.get()), node, cell)
    }

    pub(crate) fn on(ctx: &SimContext, shelf: &ShelfView, node: i32, cell: usize) -> Self {
        let markets = ctx.world.get::<MarketStore>();
        let nodes = ctx.services.get::<NodeTable>();
        let cadence = ctx.schedule.cadence(nodes.level_of(node));
        let turn = ctx.turn();
        let next_clearance = (-(i64::from(turn) + i64::from(cadence.offset)))
            .rem_euclid(i64::from(cadence.period)) as i32;
        let queue = retail_queue_at(
            &ctx.world,
            shelf,
            &ctx.services,
            &ctx.schedule,
            node,
            cell,
            turn.saturating_add(next_clearance),
        );
        let price = wholesale_retail(ctx, node as usize, cell);
        let observed_units = i64::from(markets.weekly_demand[cell]) * i64::from(cadence.period);
        let funded_sales = match price {
            RetailPrice::Anchor(_) => queue.units,
            RetailPrice::Observed(_) => queue.units.min(observed_units),
        };
        Self {
            queue,
            price,
            funded_sales,
            next_clearance,
            period: cadence.period,
        }
    }
}

/// Retail price input for the wholesale forecast. A zero demand observation
/// leaves the market on its usual price and modeled household demand.
pub(crate) fn wholesale_retail(ctx: &SimContext, node: usize, cell: usize) -> RetailPrice {
    let markets = ctx.world.get::<MarketStore>();
    if ctx.turn() > 0 && markets.weekly_demand[cell] > 0 {
        return RetailPrice::Observed(i64::from(markets.price[cell]));
    }
    let nodes = ctx.services.get::<NodeTable>();
    let good = markets.cell_good[cell] as usize;
    let category = markets.good_category[good] as usize;
    let flows = ctx.services.get::<MarketFlows>();
    let index = ctx.world.get::<CurrencyState>().price_index[nodes.continent[node] as usize];
    let mut value =
        Fx::from_raw(flows.multipliers[flows.multiplier_index(node, category, 2)]) * index;
    if markets.cell_specialty[cell] != 0 {
        value = value * ctx.services.database.config.specialty_price_multiplier;
    }
    RetailPrice::Anchor(Fx::round_shift(
        i64::from(markets.good_usual_price[good]) * value.raw(),
    ))
}

/// What the households of a node wish of a cell's good in a week at its price, before their budget.
pub(crate) fn weekly_wish(
    world: &WorldState,
    services: &Services,
    node: usize,
    cell: usize,
) -> WeeklyWish {
    let markets = world.get::<MarketStore>();
    let cash = world.get::<HouseholdCash>();
    let price = markets.price[cell];
    let config = &services.database.config;
    let level = usize::from(services.get::<NodeTable>().level[node]);
    let good = markets.cell_good[cell] as usize;
    let population = world.get::<HouseholdState>();
    let index = world.get::<CurrencyState>().price_index
        [services.get::<NodeTable>().continent[node] as usize]
        .raw();
    let modifiers = services.get::<MarketFlows>();
    let category = markets.good_category[good] as usize;
    let demand_mul = modifiers.multipliers[modifiers.multiplier_index(node, category, 1)];
    let value_mul = modifiers.multipliers[modifiers.multiplier_index(node, category, 2)];
    let mut value = Fx::from_raw(value_mul) * Fx::from_raw(index);
    if markets.cell_specialty[cell] != 0 {
        value = value * config.specialty_price_multiplier;
    }
    let (base, anchor) = cell_base(
        markets.good_base_demand[good],
        markets.good_base_price[good],
        config.level_demand_weight[level].raw(),
        demand_mul,
        value.raw(),
    );
    let pace = place_pace(world, node);
    let luxury = luxury_weights(cash, population, node, level, pace, config);
    let params = DemandParams::from_config(config);
    let grouped = world.get::<FreshGroups>().wish(cell, &params, None, price);
    let own = || {
        weekly(
            &params,
            base,
            price,
            anchor,
            luxury_share(config, &services.database.goods[good]).raw(),
            population.necessity_weight(node, level, config).raw(),
            luxury.of(shows(&services.database, good as i32)),
        )
    };
    grouped.unwrap_or_else(own)
}

/// This week's consumption of household-owned title and remaining market order, in units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Order {
    owned: i64,
    units: i64,
    /// This week's luxuries among the units, and all their necessities.
    luxury: i64,
    needed: i64,
}

impl Order {
    /// What the budgets leave of the week's necessities and luxuries comes to what is still pending.
    fn new(
        cash: &HouseholdCash,
        cell: usize,
        owned: i64,
        (necessities, luxuries): (i64, i64),
    ) -> Self {
        let pending = |units: &[i32]| i64::from(units[cell]);
        let due = (necessities + luxuries).saturating_add(pending(&cash.pending_units));
        let units = i64::from(MarketStore::clamp_to_non_negative_int(due));
        Self {
            owned,
            units,
            luxury: luxuries,
            needed: units.min(necessities + pending(&cash.pending_necessity)),
        }
    }

    /// What is left to buy elsewhere after `taken` units; the necessities come first.
    fn short(self, taken: i64) -> Self {
        Self {
            units: self.units - taken,
            needed: (self.needed - taken).max(0),
            ..Self::default()
        }
    }
}

fn weekly_order(
    world: &WorldState,
    shelf: &ShelfView,
    services: &Services,
    node: usize,
    cell: usize,
    buyer: Account,
) -> Order {
    let cash = world.get::<HouseholdCash>();
    let config = &services.database.config;
    let wish = weekly_wish(world, services, node, cell);
    let home = i64::from(cash.home_grown[cell]).min(wish.met).max(0);
    let owned = i64::from(shelf.owned_by(cell, buyer))
        .min(wish.units - home)
        .max(0);
    let necessity = (wish.met - home - owned).max(0);
    let luxury = (wish.units - home - owned - necessity).max(0);
    let necessities = Fx::mul_int_raw(
        necessity,
        cash.necessity_budget_factor(
            node,
            config.household_budget_weeks,
            config.household_alms_share.raw(),
            chest_of(world, node as i32),
        ),
    );
    let luxuries = Fx::mul_int_raw(
        luxury,
        cash.luxury_budget_factor(node, config.household_budget_weeks),
    );
    Order::new(cash, cell, owned, (necessities, luxuries))
}

fn allocate_shelf(
    shelf: &mut [crate::economy::markets::LotFill],
    buyer: Account,
    funded: i64,
    owned: i64,
) -> i64 {
    let mut left = funded;
    let mut home = owned;
    for lot in shelf {
        let available = if lot.owner == buyer {
            &mut home
        } else {
            &mut left
        };
        let units = (*available).min(i64::from(lot.units));
        *available -= units;
        lot.units -= units as i32;
    }
    left
}

/// Allocate only this good's shelves and household wallets; each unit and coin can be used once.
pub(crate) fn retail_queue_at(
    world: &WorldState,
    shelf: &ShelfView,
    services: &Services,
    schedule: &TierSchedule,
    target: i32,
    cell: usize,
    turn: i32,
) -> RetailQueue {
    let markets = world.get::<MarketStore>();
    let nodes = services.get::<NodeTable>();
    let is_due = |level| schedule.is_due(level, turn);
    if !is_due(nodes.level_of(target)) {
        return RetailQueue::default();
    }
    let roads = services.get::<RoadDistances>();
    let good = markets.cell_good[cell];
    let mut descendants = Vec::new();
    nodes.collect_subtree(target, &mut descendants);
    // Villages may report directly to a region. Pricing serves all origins in node order.
    descendants.sort_unstable();
    let mut service = RetailService {
        world,
        nodes,
        markets,
        shelf,
        target,
        cell,
        shelves: BTreeMap::new(),
        wallets: BTreeMap::new(),
        room: 0,
        units: 0,
        taxed: 0,
    };
    let mut shorts = Vec::new();
    // Mirror pricing's own-market pass before routing shortfalls to reachable ancestors.
    for node in descendants {
        if node != target && (!is_due(nodes.level_of(node)) || roads.cost(node, target).is_none()) {
            continue;
        }
        let Some(own) = markets.try_find_cell(node as usize, good) else {
            continue;
        };
        let payer = world.household_account_node(node);
        let order = weekly_order(
            world,
            shelf,
            services,
            node as usize,
            own,
            Account::Households(payer),
        );
        let short = service.serve(own, payer, order);
        if short.units > 0 && node != target {
            shorts.push((node, payer, short));
        }
    }
    for (node, payer, mut short) in shorts {
        let mut ancestor = nodes.parent[node as usize];
        while short.units > 0 {
            let at = if is_due(nodes.level_of(ancestor)) && roads.cost(node, ancestor).is_some() {
                markets.try_find_cell(ancestor as usize, good)
            } else {
                None
            };
            if let Some(at) = at {
                short = service.serve(at, payer, short);
            }
            if ancestor == target {
                break;
            }
            ancestor = nodes.parent[ancestor as usize];
        }
    }

    service.finish()
}

struct RetailService<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    markets: &'a MarketStore,
    shelf: &'a ShelfView<'a>,
    target: i32,
    cell: usize,
    shelves: BTreeMap<usize, Vec<crate::economy::markets::LotFill>>,
    wallets: BTreeMap<i32, i64>,
    room: i64,
    units: i64,
    taxed: i64,
}

impl RetailService<'_> {
    /// What the shelf at `at` leaves of an order.
    fn serve(&mut self, at: usize, payer: i32, order: Order) -> Order {
        let price = i64::from(self.markets.price[at]);
        if price <= 0 {
            return order.short(0);
        }
        let buyer = Account::Households(payer);
        let currency = self.nodes.continent[self.target as usize];
        let shelf = self.shelves.entry(at).or_insert_with(|| {
            self.shelf
                .quote_owned_where(at, Account::Genesis, i32::MAX, |owner| {
                    self.nodes.continent[owner.node(self.world) as usize] == currency
                })
        });
        let wallet = self
            .wallets
            .entry(payer)
            .or_insert_with(|| self.world.get::<HouseholdCash>().cash[payer as usize]);
        let chest = || chest_of(self.world, payer);
        let funded = payable(*wallet, chest, price, (order.units, order.needed));
        let mut left = allocate_shelf(shelf, buyer, funded, order.owned);
        if at == self.cell {
            self.units += funded;
            if payer == self.target {
                self.taxed += (funded - (order.units - order.luxury)).max(0);
            }
            self.room += left;
            left = 0;
        }
        let taken = funded - left;
        *wallet -= price * taken;
        order.short(taken)
    }

    fn finish(self) -> RetailQueue {
        let shelf_left = self
            .shelves
            .get(&self.cell)
            .into_iter()
            .flatten()
            .map(|lot| i64::from(lot.units))
            .sum::<i64>();
        RetailQueue {
            room: MarketStore::clamp_to_non_negative_int(self.room),
            units: self.units,
            ahead: self.units - self.room + shelf_left,
            taxed: self.taxed,
        }
    }
}
