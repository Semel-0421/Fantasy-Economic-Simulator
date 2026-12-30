//! Activity forecast for new-world facility hiring. All stock and cash draws are estimates.
use super::planned_load_id;
use crate::agents::demand_forecast::{wholesale_retail, RetailPrice, RetailProjection};
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::{
    facility_direct_forecast, facility_market_holder, facility_vehicle_room,
    quote_opening_facility_carriage, CarriageLoad, FacilityTrip,
};
use crate::agents::intermediation::expected_profit::ExpectedProfit;
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::tax::TaxAmount;
use crate::agents::intermediation::{CarriageIntake, DatedHireLoad, HireRequest};
use crate::agents::production::job::capacity_output;
use crate::agents::production::lines::{
    input_grades, quality_applies, AidTerms, Lines, AID_LINE, AID_QUALITY, AID_QUANTITY, INPUT_LINE,
};
use crate::agents::production::{facility_quality, lines_of};
use crate::agents::{AgentTable, FacilityTable, GroupTable, InputStore};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::markets::{lot_owner_currency, LotFill};
use crate::economy::{CurrencyState, MarketFlows, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeBanks, NodeTable, RoadDistances};
use crate::SimContext;
use fes_core::{Fx, GoodId, QualityGrade};
use std::collections::{BTreeMap, BTreeSet};

const QUARTER: usize = WEEKS_PER_QUARTER as usize;
type Weeks = [i64; QUARTER];
type Production = BTreeMap<(usize, usize), Weeks>;

pub(crate) struct OpeningFacilityHire {
    pub(crate) id: i32,
    pub(crate) request: HireRequest,
}

pub(crate) struct OpeningFacilityPlan {
    pub(crate) trip_weeks: BTreeMap<i32, i64>,
    loads: Vec<PlannedLoad>,
    rows: Vec<Vec<i32>>,
}

struct PlannedLoad {
    load: CarriageLoad,
    source_cell: usize,
    employer: i32,
    departure: i32,
    remaining_cash: i64,
}

impl OpeningFacilityPlan {
    pub(crate) fn loads(&self) -> impl Iterator<Item = (CarriageLoad, i64)> + '_ {
        self.loads
            .iter()
            .map(|planned| (planned.load, planned.remaining_cash))
    }

    /// Price outside offers against the frozen opening utilisation, then match each row once.
    pub(crate) fn hires(&self, ctx: &SimContext) -> Vec<OpeningFacilityHire> {
        let retail = FacilityRetailQuotes::default();
        let mut assigned = BTreeSet::new();
        self.loads
            .iter()
            .filter_map(|planned| {
                let load = planned.load;
                let Account::Facility(facility) = load.shipper else {
                    return None;
                };
                let id = planned_load_id(ctx, facility, load.good)?;
                let rows = &self.rows[load.origin as usize];
                let outside = rows
                    .iter()
                    .copied()
                    .filter(|&row| offers_freight(ctx, row, planned.employer))
                    .filter_map(|row| {
                        quote_opening_facility_carriage(
                            ctx,
                            load,
                            row,
                            planned.departure,
                            planned.remaining_cash,
                        )
                    })
                    .min_by_key(|quote| {
                        (
                            quote.order().freight,
                            quote.order().carrier,
                            quote.order().row,
                        )
                    });
                let outside_cost = outside
                    .as_ref()
                    .map(|quote| TaxAmount::from_coins(quote.order().freight));
                let (row, trip) = planned.best_hire(ctx, &retail, rows, &assigned, outside_cost)?;
                assigned.insert(row);
                Some(OpeningFacilityHire {
                    id,
                    request: HireRequest {
                        employer: planned.employer,
                        row,
                        loads: vec![DatedHireLoad {
                            load,
                            departure: planned.departure,
                            available_again: planned.departure + trip.delivery.weeks,
                            trip_cost: trip.opening_cost,
                            outside,
                        }],
                    },
                })
            })
            .collect()
    }
}

impl PlannedLoad {
    fn best_hire(
        &self,
        ctx: &SimContext,
        retail: &FacilityRetailQuotes,
        rows: &[i32],
        assigned: &BTreeSet<i32>,
        outside_cost: Option<TaxAmount>,
    ) -> Option<(i32, FacilityTrip)> {
        let agents = ctx.world.get::<AgentTable>();
        let load = self.load;
        let mut best = None;
        for &row in rows {
            if agents.group[row as usize] != self.employer
                || assigned.contains(&row)
                || payroll_employer(&ctx.world, row).is_some()
                || room(ctx, load, row) < load.units
            {
                continue;
            }
            let Some(trip) = facility_direct_forecast(ctx, load, row, self.employer) else {
                continue;
            };
            if outside_cost.is_some_and(|quote| trip.quarter_cost.raw() > quote.raw()) {
                continue;
            }
            let mut delivery = trip.delivery;
            delivery.weeks += self.departure;
            let gain = retail.proceeds(
                ctx,
                self.source_cell,
                projected_fill(load),
                load.units,
                delivery,
            );
            if gain > ExpectedProfit::ZERO
                && best.as_ref().is_none_or(|&(value, _, _)| gain > value)
            {
                best = Some((gain, row, trip));
            }
        }
        best.map(|(_, row, trip)| (row, trip))
    }
}

pub(crate) fn plan_opening(ctx: &SimContext) -> OpeningFacilityPlan {
    let nodes = ctx.services.get::<NodeTable>();
    let agents = ctx.world.get::<AgentTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    let mut plan = OpeningFacilityPlan {
        trip_weeks: BTreeMap::new(),
        loads: Vec::new(),
        rows: vec![Vec::new(); nodes.count()],
    };
    if ctx.turn() != 0 {
        return plan;
    }
    for row in 0..agents.count() {
        if agents.owner[row] == OWNER_NPC && agents.mode[row] == MODE_AUTOMATED {
            plan.rows[agents.node[row] as usize].push(row as i32);
        }
    }
    let mut markets = OpeningMarkets::new(ctx);
    let (production, cash) = opening_production(ctx, &mut markets);
    let mut surplus = Vec::new();
    for ((facility, cell), mut weeks) in production {
        let origin = markets.store.market_for_cell(cell);
        if plan.rows[origin as usize].is_empty() {
            continue;
        }
        for (week, units) in weeks.iter_mut().enumerate() {
            *units -= markets.serve(cell, origin, week, *units);
        }
        if weeks.iter().any(|&units| units > 0) {
            surplus.push((facility, cell, origin, weeks));
        }
    }
    let banks = ctx.services.get::<NodeBanks>();
    let retail = FacilityRetailQuotes::default();
    let mut workload = BTreeSet::new();
    for (facility, source, origin, units) in surplus {
        let employer = facilities.group[facility];
        let good = markets.store.cell_good[source];
        if workload.contains(&(facility, good)) {
            continue;
        }
        let load = CarriageLoad {
            shipper: Account::Facility(facility as i32),
            source_holder: facility_market_holder(origin),
            origin,
            destination: origin,
            intake: CarriageIntake::MarketShelf,
            good,
            units: 0,
            unit_value: 0,
            latest_deadline: WEEKS_PER_QUARTER - 1,
        };
        let Some(candidate) = best_load(&mut markets, &retail, &plan.rows, load, employer, units)
        else {
            continue;
        };
        workload.insert((facility, good));
        markets.serve(
            candidate.cell,
            candidate.load.destination,
            candidate.arrival,
            i64::from(candidate.load.units),
        );
        let nation = banks.nation_of(nodes, facilities.node[facility]);
        *plan.trip_weeks.entry(nation).or_default() += i64::from(candidate.weeks);
        plan.loads.push(PlannedLoad {
            load: candidate.load,
            source_cell: source,
            employer,
            departure: candidate.departure as i32,
            remaining_cash: cash[facility],
        });
    }
    plan
}

struct Candidate {
    direct_gain: ExpectedProfit,
    gain: ExpectedProfit,
    load: CarriageLoad,
    cell: usize,
    departure: usize,
    arrival: usize,
    weeks: i32,
}

struct OpeningRoute {
    load: CarriageLoad,
    source: usize,
    cell: usize,
    weeks: i32,
}

fn best_load(
    markets: &mut OpeningMarkets<'_>,
    retail: &FacilityRetailQuotes,
    rows: &[Vec<i32>],
    mut load: CarriageLoad,
    employer: i32,
    production: Weeks,
) -> Option<Candidate> {
    let ctx = markets.ctx;
    let nodes = ctx.services.get::<NodeTable>();
    let roads = ctx.services.get::<RoadDistances>();
    let fx = ctx.world.get::<CurrencyState>();
    let currency = lot_owner_currency(&ctx.world, nodes, load.shipper)?;
    let source = markets
        .store
        .try_find_cell(load.origin as usize, load.good)?;
    let mut best: Option<Candidate> = None;
    for &(destination, weeks) in roads.within(load.origin, WEEKS_PER_QUARTER - 2) {
        let Some(cell) = markets.store.try_find_cell(destination as usize, load.good) else {
            continue;
        };
        if markets.remaining(cell, destination, weeks as usize + 1) <= 0 {
            continue;
        }
        load.destination = destination;
        load.unit_value = fx.convert(
            markets.price(cell, destination),
            node_currency(nodes, destination) as usize,
            currency as usize,
        );
        let route = OpeningRoute {
            load,
            source,
            cell,
            weeks,
        };
        if let Some(candidate) = route.best_candidate(
            markets,
            retail,
            &rows[load.origin as usize],
            employer,
            production,
        ) {
            Candidate::consider(&mut best, candidate);
        }
    }
    best
}

impl Candidate {
    fn consider(best: &mut Option<Self>, candidate: Self) {
        let profit = |c: &Self| (c.direct_gain, c.gain);
        if best
            .as_ref()
            .is_none_or(|other| profit(&candidate) > profit(other))
        {
            *best = Some(candidate);
        }
    }
}

impl OpeningRoute {
    fn best_candidate(
        &self,
        markets: &mut OpeningMarkets<'_>,
        retail: &FacilityRetailQuotes,
        rows: &[i32],
        employer: i32,
        production: Weeks,
    ) -> Option<Candidate> {
        let ctx = markets.ctx;
        let agents = ctx.world.get::<AgentTable>();
        let mut vehicles: Vec<_> = rows
            .iter()
            .filter_map(|&row| {
                let cap = room(ctx, self.load, row);
                (cap > 0).then_some((row, cap))
            })
            .collect();
        // A representative leg uses a family vehicle when one can take the route. Other
        // available vehicles expose demand that can remain unsent or support carrier entry.
        if vehicles
            .iter()
            .any(|&(row, _)| agents.group[row as usize] == employer)
        {
            vehicles.retain(|&(row, _)| agents.group[row as usize] == employer);
        }
        let mut best = None;
        for vehicle in vehicles {
            if let Some(candidate) =
                self.best_departure(markets, retail, vehicle, employer, production)
            {
                Candidate::consider(&mut best, candidate);
            }
        }
        best
    }

    fn best_departure(
        &self,
        markets: &mut OpeningMarkets<'_>,
        retail: &FacilityRetailQuotes,
        (row, capacity): (i32, i32),
        employer: i32,
        production: Weeks,
    ) -> Option<Candidate> {
        let ctx = markets.ctx;
        let mut load = self.load;
        let mut best = None;
        let mut stock = 0;
        let mut previous_units = 0;
        for (departure, units) in production.into_iter().enumerate() {
            let arrival = departure + self.weeks as usize + 1;
            if arrival >= QUARTER {
                break;
            }
            stock += units;
            if stock <= 0 {
                continue;
            }
            let demand = markets.remaining(self.cell, load.destination, arrival);
            load.units = stock.min(demand).min(i64::from(capacity)) as i32;
            if load.units <= 0 || load.units == previous_units {
                continue;
            }
            previous_units = load.units;
            if let Some(candidate) =
                self.quote_candidate(ctx, retail, load, row, employer, departure)
            {
                Candidate::consider(&mut best, candidate);
            }
        }
        best
    }

    fn quote_candidate(
        &self,
        ctx: &SimContext,
        retail: &FacilityRetailQuotes,
        load: CarriageLoad,
        row: i32,
        employer: i32,
        departure: usize,
    ) -> Option<Candidate> {
        let trip = facility_direct_forecast(ctx, load, row, employer)?;
        let mut delivery = trip.variable_delivery();
        delivery.weeks += departure as i32;
        let fill = projected_fill(load);
        let gain = retail.proceeds(ctx, self.source, fill, load.units, delivery);
        if gain <= ExpectedProfit::ZERO {
            return None;
        }
        let direct_gain = if ctx.world.get::<AgentTable>().group[row as usize] == employer {
            delivery.freight = trip.delivery.freight;
            retail
                .proceeds(ctx, self.source, fill, load.units, delivery)
                .max(ExpectedProfit::ZERO)
        } else {
            ExpectedProfit::ZERO
        };
        Some(Candidate {
            direct_gain,
            gain,
            load,
            cell: self.cell,
            departure,
            arrival: departure + self.weeks as usize + 1,
            weeks: self.weeks,
        })
    }
}

fn room(ctx: &SimContext, load: CarriageLoad, row: i32) -> i32 {
    facility_vehicle_room(ctx, row, load.origin, load.destination, load.good)
}

fn offers_freight(ctx: &SimContext, row: i32, employer: i32) -> bool {
    payroll_employer(&ctx.world, row).is_some_and(|group| {
        group != employer
            && matches!(
                ctx.world.get::<GroupTable>().kind[group as usize],
                KIND_CARRIER | KIND_TRADING_COMPANY
            )
    })
}

fn projected_fill(load: CarriageLoad) -> LotFill {
    LotFill {
        sequence: u64::MAX,
        owner: load.shipper,
        units: load.units,
        intake_price: 0,
        basis: None,
        basis_currency: None,
        agency: None,
        on_order: false,
        mark: None,
    }
}

struct OpeningMarkets<'a> {
    ctx: &'a SimContext,
    store: &'a MarketStore,
    demand: BTreeMap<usize, Weeks>,
    anchors: BTreeMap<usize, i64>,
}

impl<'a> OpeningMarkets<'a> {
    fn new(ctx: &'a SimContext) -> Self {
        Self {
            ctx,
            store: ctx.world.get(),
            demand: BTreeMap::new(),
            anchors: BTreeMap::new(),
        }
    }

    fn price(&mut self, cell: usize, node: i32) -> i64 {
        *self.anchors.entry(cell).or_insert_with(|| {
            let (RetailPrice::Anchor(price) | RetailPrice::Observed(price)) =
                wholesale_retail(self.ctx, node as usize, cell);
            price.max(0)
        })
    }

    fn demand(&mut self, cell: usize, node: i32) -> &mut Weeks {
        self.demand.entry(cell).or_insert_with(|| {
            let projection = RetailProjection::at(self.ctx, node, cell);
            Self::weekly_demand(projection)
        })
    }

    fn weekly_demand(projection: RetailProjection) -> Weeks {
        let mut weeks = [0; QUARTER];
        let mut ahead = projection.queue.ahead.max(0);
        for week in
            (projection.next_clearance as usize..QUARTER).step_by(projection.period as usize)
        {
            let from_shelf = projection.funded_sales.min(ahead);
            weeks[week] = projection.funded_sales - from_shelf;
            ahead -= from_shelf;
        }
        weeks
    }

    fn remaining(&mut self, cell: usize, node: i32, arrival: usize) -> i64 {
        self.demand(cell, node)[arrival..].iter().sum()
    }

    fn serve(&mut self, cell: usize, node: i32, arrival: usize, mut units: i64) -> i64 {
        if units <= 0 {
            return 0;
        }
        let original = units;
        for demand in &mut self.demand(cell, node)[arrival..] {
            let sold = (*demand).min(units);
            *demand -= sold;
            units -= sold;
            if units == 0 {
                break;
            }
        }
        original - units
    }
}

/// Estimate dated output using the same lines and capacity calculation as Production. A run
/// may spend only opening cash and draw inputs from the facility's store and reachable title.
fn opening_production(
    ctx: &SimContext,
    markets: &mut OpeningMarkets<'_>,
) -> (Production, Vec<i64>) {
    let facilities = ctx.world.get::<FacilityTable>();
    let config = &ctx.services.database.config;
    let lines = lines_of(ctx);
    let levels = facility_quality(&ctx.world, &ctx.services.database);
    let capacity: Vec<_> = (0..facilities.count())
        .filter(|&f| {
            facilities.owner[f] == OWNER_NPC
                && facilities.mode[f] == MODE_AUTOMATED
                && facilities.level[f] > 0
                && facilities.group[f] >= 0
                && !crate::agents::facilities::closing::is_leaving(&ctx.world, f)
        })
        .map(|f| {
            let output = capacity_output(
                facilities.efficiency[f],
                facilities.level[f],
                config.facility_expansion_bonus.raw(),
            );
            (f, output)
        })
        .collect();
    let mut inputs = OpeningInputs::default();
    let mut output = Production::new();
    let mut cash = facilities.cash.clone();
    for week in 0..QUARTER {
        for &(facility, scale) in &capacity {
            let range = lines.start[facility]..lines.start[facility + 1];
            if !range
                .clone()
                .any(|line| lines.is_input[line] == 0 && lines.cell[line] >= 0)
            {
                continue;
            }
            let Some((lowest, unaided)) =
                inputs.fund_run(markets, &lines, facility, scale, &mut cash[facility])
            else {
                continue;
            };
            let mut saleable: Vec<(usize, i64)> = range
                .filter(|&line| lines.is_input[line] == 0)
                .flat_map(|line| {
                    forecast_output(
                        ctx,
                        &lines,
                        line,
                        scale,
                        lowest,
                        unaided,
                        levels.get(facility).copied().unwrap_or(0),
                    )
                })
                .flatten()
                .collect();
            inputs.keep_seed(markets, &lines, facility, &mut saleable);
            for (cell, units) in saleable {
                output.entry((facility, cell)).or_insert([0; QUARTER])[week] += units;
            }
        }
    }
    (output, cash)
}

fn forecast_output(
    ctx: &SimContext,
    lines: &Lines,
    line: usize,
    scale: Fx,
    lowest: QualityGrade,
    unaided: bool,
    level: i64,
) -> [Option<(usize, i64)>; 2] {
    let db = &ctx.services.database;
    let config = &db.config;
    let flows = ctx.services.get::<MarketFlows>();
    let base = scale.mul_int(i64::from(lines.quantity[line]));
    let mut units = Fx::mul_int_raw(base, lines.output_mul[line]);
    let kind = lines.aid_kind[line];
    if unaided && kind == AID_QUANTITY {
        units = config.facility_unaided_output.mul_int(units);
    }
    let upgraded = if lines.up_good[line] >= 0 {
        let specialty = lines.specialty[line] != 0;
        let aided = !unaided && kind == AID_QUALITY;
        let share = |on: bool, share: Fx| if on { share.mul_int(units) } else { 0 };
        let specialty = share(specialty, config.specialty_grade_up_chance);
        let quality = if level > 0 && quality_applies(db, GoodId(lines.good[line])) {
            crate::economy::metals_math::permille_of(units, level)
        } else {
            0
        };
        (specialty + share(aided, config.facility_aided_grade_up) + quality).min(units)
    } else {
        0
    };
    let normal = (lines.good[line], lines.cell[line], lines.modifier[line]);
    let better = (
        lines.up_good[line],
        lines.up_cell[line],
        lines.up_modifier[line],
    );
    [(normal, units - upgraded), (better, upgraded)].map(|((good, cell, modifier), quantity)| {
        if quantity <= 0 || good < 0 {
            return None;
        }
        let (_, cell, modifier, _) = lines.capped(line, (good, cell, modifier, 0), lowest);
        (cell >= 0).then(|| {
            (
                cell as usize,
                Fx::mul_int_raw(quantity, flows.multipliers[modifier as usize]),
            )
        })
    })
}

type Stored = BTreeMap<(usize, i32), i64>;
type Shelf = BTreeMap<(usize, u64), i64>;

#[derive(Default)]
struct OpeningInputs {
    stored: Stored,
    drawn: Shelf,
    lots: BTreeMap<usize, Vec<LotFill>>,
}

#[derive(Clone)]
struct InputDraws {
    stored: Stored,
    drawn: Shelf,
    cost: i64,
    lowest: QualityGrade,
}

impl InputDraws {
    fn new() -> Self {
        Self {
            stored: Stored::new(),
            drawn: Shelf::new(),
            cost: 0,
            lowest: QualityGrade::Best,
        }
    }

    fn take_shelf(&mut self, lot: (usize, u64), good: i32, units: i64, price: i64, haul: i32) {
        if units <= 0 {
            return;
        }
        let delivered = i64::from(haul).max(0) + price;
        self.cost = self.cost.saturating_add(units.saturating_mul(delivered));
        *self.drawn.entry(lot).or_default() += units;
        self.lowest = self.lowest.min(GoodId(good).grade());
    }
}

impl OpeningInputs {
    fn fund_run(
        &mut self,
        markets: &mut OpeningMarkets<'_>,
        lines: &Lines,
        facility: usize,
        scale: Fx,
        cash: &mut i64,
    ) -> Option<(QualityGrade, bool)> {
        let range = lines.start[facility]..lines.start[facility + 1];
        let mut draws = InputDraws::new();
        let mut required = range
            .clone()
            .filter(|&line| lines.is_input[line] == INPUT_LINE);
        if !required.all(|line| self.draw(markets, &mut draws, facility, lines, line, scale))
            || draws.cost > *cash
        {
            return None;
        }
        let lowest = draws.lowest;
        let mut aids = range.filter(|&line| lines.is_input[line] == AID_LINE);
        let has_aids = aids.clone().next().is_some();
        let mut aided_draws = draws.clone();
        let terms = AidTerms::of(&markets.ctx.services.database.config);
        let aided = aids
            .all(|line| self.draw(markets, &mut aided_draws, facility, lines, line, scale))
            && aided_draws.cost <= *cash
            && lines.aid_gain(facility, scale, &markets.store.price, terms, lowest)
                > aided_draws.cost - draws.cost;
        if aided {
            draws = aided_draws;
        }
        *cash -= draws.cost;
        self.commit(draws);
        Some((lowest, has_aids && !aided))
    }

    /// The job's `plan_seed`: a required input of an output's base takes back from the harvest
    /// what refills its store to the cap, lowest grade first; the rest is saleable.
    fn keep_seed(
        &mut self,
        markets: &OpeningMarkets<'_>,
        lines: &Lines,
        facility: usize,
        saleable: &mut [(usize, i64)],
    ) {
        let store = markets.ctx.world.get::<InputStore>();
        let good_of = |cell: usize| markets.store.cell_good[cell];
        for k in lines.start[facility]..lines.start[facility + 1] {
            if lines.is_input[k] != INPUT_LINE {
                continue;
            }
            let line = lines.good[k];
            let base = GoodId(line).base_index();
            let held: i64 = input_grades(line)
                .iter()
                .map(|&g| store.held(facility, g) - self.stored.get(&(facility, g)).unwrap_or(&0))
                .sum();
            let mut room = (store.cap(facility, line) - held).max(0);
            let mut seeds: Vec<usize> = (0..saleable.len())
                .filter(|&i| GoodId(good_of(saleable[i].0)).base_index() == base)
                .collect();
            seeds.sort_by_key(|&i| good_of(saleable[i].0));
            for i in seeds {
                let kept = room.min(saleable[i].1);
                saleable[i].1 -= kept;
                room -= kept;
                *self
                    .stored
                    .entry((facility, good_of(saleable[i].0)))
                    .or_default() -= kept;
            }
        }
    }

    fn commit(&mut self, draws: InputDraws) {
        for (key, units) in draws.stored {
            *self.stored.entry(key).or_default() += units;
        }
        for (key, units) in draws.drawn {
            *self.drawn.entry(key).or_default() += units;
        }
    }

    fn draw(
        &mut self,
        markets: &mut OpeningMarkets<'_>,
        draws: &mut InputDraws,
        facility: usize,
        lines: &Lines,
        line: usize,
        scale: Fx,
    ) -> bool {
        let ctx = markets.ctx;
        let store = ctx.world.get::<InputStore>();
        let mut need = scale.mul_int(i64::from(lines.quantity[line]));
        for good in input_grades(lines.good[line]) {
            let key = (facility, good);
            let left = store.held(facility, good)
                - self.stored.get(&key).copied().unwrap_or(0)
                - draws.stored.get(&key).copied().unwrap_or(0);
            let take = need.min(left.max(0));
            if take > 0 {
                *draws.stored.entry(key).or_default() += take;
                draws.lowest = draws.lowest.min(GoodId(good).grade());
                need -= take;
            }
        }
        let owner = Account::Facility(facility as i32);
        let nodes = ctx.services.get::<NodeTable>();
        let currency = lot_owner_currency(&ctx.world, nodes, owner);
        for (good, cell, haul) in lines.inputs(line) {
            if need <= 0 {
                break;
            }
            let price = markets.price(cell, markets.store.market_for_cell(cell));
            let available = self.lots.entry(cell).or_insert_with(|| {
                markets
                    .store
                    .quote_owned_where(cell, Account::Genesis, i32::MAX, |_| true)
            });
            // A firm's own shelf title is withdrawn before it pays another seller.
            for lot in
                available
                    .iter()
                    .filter(|lot| lot.owner == owner)
                    .chain(available.iter().filter(|lot| {
                        lot.owner != owner
                            && lot_owner_currency(&ctx.world, nodes, lot.owner) == currency
                    }))
            {
                let key = (cell, lot.sequence);
                let left = i64::from(markets.store.units_for(cell, owner, lot))
                    - self.drawn.get(&key).copied().unwrap_or(0)
                    - draws.drawn.get(&key).copied().unwrap_or(0);
                let take = need.min(left.max(0));
                draws.take_shelf(key, good, take, price * i64::from(lot.owner != owner), haul);
                need -= take;
            }
        }
        need == 0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn opening_forecasts_the_owners_upgrade() {
        use crate::agents::research::Research;
        use fes_data::{database::GameDatabase, EraSpan, FileDataSource, MapDef};

        let source = FileDataSource::new(fes_core::testing::free_data_dir());
        let mut db = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 4 }).unwrap();
        db.config.world_prehistory_weeks = 0;
        let trade = db.category("fish").unwrap();
        let fish = db.try_get_good("fish", QualityGrade::Mid).unwrap();
        let mut sim = crate::SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let f = forecast_rows(&sim, |lines, f| makes_base(lines, f, fish))[0];
        let table = sim.context_mut().world.get_mut::<FacilityTable>();
        let group = table.group[f];
        table.level[f] = 1;
        table.efficiency[f] = Fx::ONE_RAW;
        let lines = lines_of(sim.context());
        let k = lines.start[f + 1] - 1;
        let up = lines.up_cell[k] as usize;
        let units = Fx::mul_int_raw(80, lines.output_mul[k]);
        let higher =
            |sim: &crate::Simulation| forecast(sim).get(&(f, up)).map_or(0, |weeks| weeks[0]);
        let before = higher(&sim);
        let quality = &mut sim.context_mut().world.get_mut::<Research>().quality;
        quality.points.insert((group, trade), 25_000);
        quality.best[trade as usize] = 100;
        assert_eq!(higher(&sim) - before, units / 10);
    }

    use super::*;
    use crate::agents::demand_forecast::RetailQueue;

    fn forecast(sim: &crate::Simulation) -> Production {
        let ctx = sim.context();
        opening_production(ctx, &mut OpeningMarkets::new(ctx)).0
    }

    /// The forecast facilities whose lines satisfy `pick`, in table order.
    fn forecast_rows(sim: &crate::Simulation, pick: impl Fn(&Lines, usize) -> bool) -> Vec<usize> {
        let ctx = sim.context();
        let facilities = ctx.world.get::<FacilityTable>();
        let lines = lines_of(ctx);
        (0..facilities.count())
            .filter(|&f| {
                facilities.owner[f] == OWNER_NPC
                    && facilities.mode[f] == MODE_AUTOMATED
                    && facilities.level[f] > 0
                    && facilities.group[f] >= 0
                    && pick(&lines, f)
            })
            .collect()
    }

    fn lines_in(lines: &Lines, f: usize) -> std::ops::Range<usize> {
        lines.start[f]..lines.start[f + 1]
    }

    /// Whether facility `f` makes a good of `good`'s base.
    fn makes_base(lines: &Lines, f: usize, good: GoodId) -> bool {
        lines_in(lines, f).any(|o| {
            lines.is_input[o] == 0 && GoodId(lines.good[o]).base_index() == good.base_index()
        })
    }

    /// Prices each output's higher grade `gap` above it; returns `(f, higher grade's cell)`.
    fn price_up(
        markets: &mut MarketStore,
        lines: &Lines,
        f: usize,
        gap: i32,
    ) -> Vec<(usize, usize)> {
        lines_in(lines, f)
            .filter(|&k| lines.is_input[k] == 0 && lines.up_cell[k] >= 0)
            .map(|k| {
                let up = lines.up_cell[k] as usize;
                markets.price[up] = markets.price[lines.cell[k] as usize] + gap;
                (f, up)
            })
            .collect()
    }

    fn clear_cell(sim: &mut crate::Simulation, cell: usize) {
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
    }

    #[test]
    fn a_farm_forecast_refills_its_seed_from_the_harvest() {
        let mut sim = crate::stats::journal_tests::fixture();
        let seed_line = |lines: &Lines, f: usize| {
            lines_in(lines, f).find(|&k| {
                lines.is_input[k] == INPUT_LINE && makes_base(lines, f, GoodId(lines.good[k]))
            })
        };
        let f = forecast_rows(&sim, |lines, f| seed_line(lines, f).is_some())[0];
        let lines = lines_of(sim.context());
        let k = seed_line(&lines, f).unwrap();
        // Only the store holds seed.
        for (_, cell, _) in lines.inputs(k) {
            clear_cell(&mut sim, cell);
        }
        let mut weeks = [0i64; QUARTER];
        for ((facility, _), made) in forecast(&sim) {
            if facility == f {
                weeks.iter_mut().zip(made).for_each(|(w, m)| *w += m);
            }
        }
        assert!(weeks.iter().all(|&units| units > 0), "{weeks:?}");
    }

    #[test]
    fn a_forecast_takes_the_aid_only_when_it_pays() {
        let quality = |lines: &Lines, f: usize| {
            lines_in(lines, f).any(|k| lines.is_input[k] == AID_LINE && lines.cell[k] >= 0)
                && lines_in(lines, f).any(|k| {
                    lines.is_input[k] == 0
                        && lines.aid_kind[k] == AID_QUALITY
                        && lines.up_cell[k] >= 0
                })
        };
        // Units every quality-aided forecast row moves up when its grades are `gap` apart.
        let moved_up = |gap: i32| {
            let mut sim = crate::stats::journal_tests::fixture();
            let rows = forecast_rows(&sim, quality);
            let lines = lines_of(sim.context());
            let markets = sim.context_mut().world.get_mut::<MarketStore>();
            let ups: BTreeSet<(usize, usize)> = rows
                .iter()
                .flat_map(|&f| price_up(markets, &lines, f, gap))
                .collect();
            let made = forecast(&sim);
            ups.iter()
                .filter_map(|key| made.get(key))
                .map(|weeks| weeks.iter().sum::<i64>())
                .sum::<i64>()
        };
        let (paid, unpaid) = (moved_up(1_000_000), moved_up(0));
        assert!(paid > unpaid, "{paid} vs {unpaid}");
    }

    #[test]
    fn opening_demand_waits_for_clearing_and_competing_title() {
        let weeks = OpeningMarkets::weekly_demand(RetailProjection {
            queue: RetailQueue {
                ahead: 12,
                ..RetailQueue::default()
            },
            price: RetailPrice::Anchor(4),
            funded_sales: 5,
            next_clearance: 2,
            period: 3,
        });
        assert_eq!(weeks.iter().sum::<i64>(), 8);
        assert_eq!(weeks[2], 0);
        assert_eq!(weeks[5], 0);
        assert_eq!(weeks[8], 3);
        assert_eq!(weeks[11], 5);
    }
}
