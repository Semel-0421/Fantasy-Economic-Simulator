//! Read-only carriage offers and the selection of a signed shipment.
use super::dispatch::{
    agency_leg_room, screen_opening_facility_order, screen_order, screen_order_with_inputs, sign,
    DetailedOrder,
};
use super::settlement::aggregate_fixed_cost;
use super::utilisation::group_utilisation;
use super::{encounter_chance_at, expected_raid_loss, AggregateRoute};
use crate::agents::intermediation::expected_profit::{
    freight_revenue, FreightForecast, FreightRisk, RetailDelivery,
};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount};
use crate::agents::intermediation::{CarriageIntake, RiskTerms};
use crate::agents::production::lines::find_nearest_market;
use crate::agents::travel_costs::TravelCosts;
use crate::agents::{AgentTable, ContractTable, GroupTable, LodState, PolicyState};
use crate::economy::{markets::LotFill, CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeBanks, NodeSpecialties, NodeTable, NodeTolls, RouteTable};
use crate::{SimContext, SimError};
use fes_core::{det::det_hash, DetRandom, Fx, QualityGrade, SimDetail};
use fes_data::SimulationConfig;
use inputs::VehicleCosts;
use std::sync::Arc;

const FACILITY_MARKET_HOLDER: i32 = 4 << 28;

pub(super) mod inputs;
pub(crate) mod role;
pub(crate) use inputs::{CarriageQuoteInputs, StagedTitle};

/// Temporary quote stock at the actual shelf can be above the producer's own node.
pub(crate) fn facility_market_holder(node: i32) -> i32 {
    FACILITY_MARKET_HOLDER + node
}

pub(super) fn facility_market_node(holder: i32) -> Option<i32> {
    let node = holder.checked_sub(FACILITY_MARKET_HOLDER)?;
    (0..(1 << 28)).contains(&node).then_some(node)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarriageMode {
    Detailed,
    Aggregate,
}

impl CarriageMode {
    pub(crate) fn aggregate(self) -> bool {
        self == Self::Aggregate
    }

    pub(crate) fn for_row(ctx: &SimContext, row: i32) -> Option<Self> {
        let agents = ctx.world.get::<AgentTable>();
        let home = *agents.home.get(row as usize)?;
        Some(Self::at_location(ctx, agents.node[row as usize], home))
    }

    pub(crate) fn at_location(ctx: &SimContext, node: i32, home: i32) -> Self {
        let detail = &ctx.services.get::<LodState>().detail;
        let detailed = SimDetail::Detailed as u8;
        if detail.get(node as usize) == Some(&detailed)
            || detail.get(home as usize) == Some(&detailed)
        {
            Self::Detailed
        } else {
            ctx.world
                .probe()
                .count(crate::probe::Counter::AggregateCarriageMode, 1);
            Self::Aggregate
        }
    }
}

/// Compare identical titled goods and a named intake against a common latest deadline.
/// `unit_value` is the forecast destination value in the principal's currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarriageLoad {
    pub shipper: Account,
    pub source_holder: i32,
    pub origin: i32,
    pub destination: i32,
    pub intake: CarriageIntake,
    pub good: i32,
    pub units: i32,
    pub unit_value: i64,
    pub latest_deadline: i32,
}

/// A forecast of known carrier-fault exposure. A feasible uninterrupted trip
/// has zero fault exposure. Raid risk and an intake wait do not form part of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarriageFaultForecast {
    /// Expected carrier-funded claims in the principal currency, after allowance.
    pub damages: TaxAmount,
    /// Expected carrier-fault weeks. Use only delay after the quoted deadline.
    pub weeks_late: i32,
}

/// A non-binding quote. No money, title or vehicle capacity is committed until accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarriageQuote {
    load: CarriageLoad,
    order: DetailedOrder,
    mode: CarriageMode,
    issued: i32,
    currency: i32,
    deadline: i32,
}

impl CarriageQuote {
    pub fn order(&self) -> &DetailedOrder {
        &self.order
    }

    pub fn deadline(&self) -> i32 {
        self.deadline
    }

    pub fn currency(&self) -> i32 {
        self.currency
    }

    pub(crate) fn facility_delivery(
        &self,
        ctx: &SimContext,
        inputs: Option<&CarriageQuoteInputs>,
    ) -> Option<RetailDelivery> {
        let route = route_between(ctx, self.load.origin, self.load.destination, inputs)?;
        let forecast = operating_forecast(
            ctx,
            &self.order,
            self.mode,
            self.load,
            (self.deadline, self.currency),
            CarriageFaultForecast::default(),
            (&route, None, inputs, None),
        )?;
        Some(RetailDelivery {
            market: self.load.destination,
            weeks: route.weeks + 1,
            surviving_share: freight_revenue(1, forecast.risk).raw(),
            freight: TaxAmount::from_raw(
                freight_revenue(self.order.freight, forecast.risk).raw()
                    + route_tolls(ctx, self.load, &route, self.currency),
            ),
        })
    }

    pub(crate) fn covers(
        &self,
        load: CarriageLoad,
        currency: i32,
        opening: i32,
        departure: i32,
    ) -> bool {
        self.currency == currency
            && self.issued == opening
            && self
                .deadline
                .saturating_add(departure.saturating_sub(opening))
                <= load.latest_deadline
            && CarriageLoad {
                latest_deadline: load.latest_deadline,
                ..self.load
            } == load
    }

    /// Commit the same terms and row. Recheck the current cash, title, licence,
    /// accepted intake and capacity before creating the escrow.
    pub fn accept(self, ctx: &mut SimContext) -> Result<i32, SimError> {
        self.accept_order(ctx, None)
    }

    pub(crate) fn accept_market_fill(
        self,
        ctx: &mut SimContext,
        fill: LotFill,
    ) -> Result<i32, SimError> {
        self.accept_order(ctx, Some(fill))
    }

    fn accept_order(self, ctx: &mut SimContext, fill: Option<LotFill>) -> Result<i32, SimError> {
        let row = self.order.row;
        let aggregate = self.mode.aggregate();
        if self.issued != ctx.turn()
            || CarriageMode::for_row(ctx, row) != Some(self.mode)
            || ctx.world.get::<AgentTable>().node[row as usize] != self.load.origin
            || screen_order(ctx, &self.order, aggregate)? != (self.deadline, self.currency)
            || !licensed_for_load(ctx, row, self.load)
        {
            return Err(SimError::Invalid(
                "the carriage quote is no longer feasible".into(),
            ));
        }
        sign(ctx, self.order, aggregate, fill)
    }
}

/// Quote the minimum profitable whole-coin freight for this particular row.
/// This query does not record comparison evidence or mutate the simulation.
pub fn quote_carriage(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    fault: CarriageFaultForecast,
) -> Option<CarriageQuote> {
    quote_carriage_with_inputs(ctx, load, row, fault, None)
}

pub(crate) fn quote_carriage_with_inputs(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    fault: CarriageFaultForecast,
    inputs: Option<&CarriageQuoteInputs>,
) -> Option<CarriageQuote> {
    quote_carriage_with(ctx, load, row, fault, inputs, |order, aggregate| {
        screen_order_with_inputs(ctx, order, aggregate, inputs).ok()
    })
}

/// Estimate opening freight without reserving or promising future factory output.
pub(crate) fn quote_opening_facility_carriage(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    departure: i32,
    budget: i64,
) -> Option<CarriageQuote> {
    let quoted_load = CarriageLoad {
        latest_deadline: load.latest_deadline.checked_sub(departure)?,
        ..load
    };
    let mut quote = quote_carriage_with(
        ctx,
        quoted_load,
        row,
        CarriageFaultForecast::default(),
        None,
        |order, aggregate| screen_opening_facility_order(ctx, order, aggregate),
    )?;
    if quote.order.freight > budget {
        return None;
    }
    quote.load = load;
    Some(quote)
}

fn quote_carriage_with(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    fault: CarriageFaultForecast,
    inputs: Option<&CarriageQuoteInputs>,
    screen: impl FnOnce(&DetailedOrder, bool) -> Option<(i32, i32)>,
) -> Option<CarriageQuote> {
    let mode = CarriageMode::for_row(ctx, row)?;
    let carrier = payroll_employer(&ctx.world, row)?;
    if ctx.world.get::<AgentTable>().node[row as usize] != load.origin
        || fault.weeks_late < 0
        || fault.damages.raw() < 0
    {
        return None;
    }
    let mut order = DetailedOrder {
        shipper: load.shipper,
        carrier,
        row,
        source_holder: load.source_holder,
        destination: load.destination,
        intake: load.intake,
        good: load.good,
        units: load.units,
        unit_price: load.unit_value,
        freight: 0,
        risk: approved_terms(&ctx.services.database.config),
    };
    let (deadline, currency) = screen(&order, mode.aggregate())?;
    if deadline > load.latest_deadline || !licensed_for_load(ctx, row, load) {
        return None;
    }
    let forecast = freight_forecast(ctx, &order, mode, load, (deadline, currency), fault, inputs)?;
    order.freight = forecast.minimum_freight(load.shipper.spendable(&ctx.world)?)?;
    Some(CarriageQuote {
        load,
        order,
        mode,
        issued: ctx.turn(),
        currency,
        deadline,
    })
}

pub(crate) fn facility_carriage_room(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    inputs: Option<&CarriageQuoteInputs>,
) -> i32 {
    let Some(carrier) = payroll_employer(&ctx.world, row) else {
        return 0;
    };
    let Some(mode) = CarriageMode::for_row(ctx, row) else {
        return 0;
    };
    let order = DetailedOrder {
        shipper: load.shipper,
        carrier,
        row,
        source_holder: load.source_holder,
        destination: load.destination,
        intake: load.intake,
        good: load.good,
        units: load.units,
        unit_price: load.unit_value,
        freight: 0,
        risk: approved_terms(&ctx.services.database.config),
    };
    agency_leg_room(ctx, &order, mode.aggregate(), inputs)
}

pub(crate) struct FacilityTrip {
    pub delivery: RetailDelivery,
    pub quarter_cost: TaxAmount,
    pub opening_cost: TaxAmount,
    pub variable_cost: TaxAmount,
}

impl FacilityTrip {
    /// Estimate the volume worth comparing before charging the full quarter's payroll.
    pub(crate) fn variable_delivery(&self) -> RetailDelivery {
        RetailDelivery {
            freight: TaxAmount::from_raw(
                self.delivery.freight.raw() - self.quarter_cost.raw() + self.variable_cost.raw(),
            ),
            ..self.delivery
        }
    }
}

/// Compare direct hire using the route's actual costs plus the V45 quarter
/// commitment. Tolls enter the facility's sale forecast outside the V45 costs.
pub(crate) fn facility_direct_forecast(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    employer: i32,
) -> Option<FacilityTrip> {
    facility_direct_forecast_with_inputs(ctx, load, row, employer, None)
}

pub(crate) fn facility_direct_forecast_with_inputs(
    ctx: &SimContext,
    load: CarriageLoad,
    row: i32,
    employer: i32,
    inputs: Option<&CarriageQuoteInputs>,
) -> Option<FacilityTrip> {
    let mode = CarriageMode::for_row(ctx, row)?;
    let route = route_between(ctx, load.origin, load.destination, inputs)?;
    let nodes = ctx.services.get::<NodeTable>();
    let agents = ctx.world.get::<AgentTable>();
    let shipper = node_currency(nodes, load.shipper.node(&ctx.world));
    let employer = node_currency(nodes, ctx.world.get::<GroupTable>().node[employer as usize]);
    let home = node_currency(nodes, agents.home[row as usize]);
    let fx = ctx.world.get::<CurrencyState>();
    let value = fx.convert(
        load.unit_value.checked_mul(i64::from(load.units))?,
        shipper as usize,
        home as usize,
    );
    let vehicle = vehicle_costs(ctx, row, inputs);
    let config = &ctx.services.database.config;
    let travel = TravelCosts {
        config,
        routes: ctx.services.get(),
        hazards: ctx.services.get(),
        roads: ctx.world.get(),
        development: ctx.world.get(),
        purses: ctx.world.get(),
    };
    let route_cost: i64 = route
        .roads
        .iter()
        .map(|&road| vehicle.road_cost(&travel, road as usize, load.units))
        .sum();
    let money = |coins, to| {
        TaxAmount::from_raw(
            i128::from(coins) * i128::from(fx.rate(home as usize, to as usize).raw()),
        )
    };
    let quarter_cost = direct_hire_cost(
        mode,
        money(config.labor_weekly_wage, shipper),
        money(vehicle.upkeep, shipper),
        route.weeks,
        money(route_cost, shipper),
    );
    let risk = route_risk(ctx, mode, &travel, &route.roads, vehicle.danger, value);
    Some(FacilityTrip {
        delivery: RetailDelivery {
            market: load.destination,
            weeks: route.weeks + 1,
            surviving_share: freight_revenue(1, risk).raw(),
            freight: TaxAmount::from_raw(
                quarter_cost.raw() + route_tolls(ctx, load, &route, shipper),
            ),
        },
        quarter_cost,
        opening_cost: money(route_cost, employer),
        variable_cost: money(
            route_cost
                + if mode.aggregate() {
                    vehicle.upkeep * i64::from(route.weeks)
                } else {
                    0
                },
            shipper,
        ),
    })
}

pub(crate) fn approved_terms(config: &SimulationConfig) -> RiskTerms {
    RiskTerms {
        allowance_permille: config.carriage_allowance_permille,
        replacement_weeks: config.carriage_replacement_weeks,
        weekly_penalty_permille: config.carriage_weekly_penalty_permille,
        deadline_margin: config.carriage_deadline_margin_weeks,
        ..RiskTerms::default()
    }
}

pub(crate) fn licensed_for_load(ctx: &SimContext, row: i32, load: CarriageLoad) -> bool {
    ctx.world
        .probe()
        .count(crate::probe::Counter::LicensedForLoad, 1);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let config = &ctx.services.database.config;
    let policy = ctx.world.get::<PolicyState>();
    let goods = ctx.services.database.base_good_count();
    let needs_licence = [load.origin, load.destination].into_iter().any(|node| {
        let nation = banks.nation_of(nodes, node);
        let index = usize::try_from(nation).unwrap_or(policy.nation_count);
        policy.licensed[index * goods + load.good as usize / QualityGrade::COUNT] != 0
    });
    !needs_licence
        || DetRandom::for_key(
            ctx.seed(),
            0,
            det_hash::of("agents.licenses.merchants"),
            row,
            0,
        )
        .chance_permille(config.licensed_merchant_permille)
}

fn freight_forecast(
    ctx: &SimContext,
    order: &DetailedOrder,
    mode: CarriageMode,
    load: CarriageLoad,
    (deadline, currency): (i32, i32),
    fault: CarriageFaultForecast,
    inputs: Option<&CarriageQuoteInputs>,
) -> Option<FreightForecast> {
    let route = route_between(ctx, load.origin, load.destination, inputs)?;
    operating_forecast(
        ctx,
        order,
        mode,
        load,
        (deadline, currency),
        fault,
        (&route, None, inputs, None),
    )
}

fn route_for(ctx: &SimContext, load: CarriageLoad) -> Option<AggregateRoute> {
    AggregateRoute::between(
        ctx.services.get(),
        ctx.services.get(),
        load.origin,
        load.destination,
    )
}

pub(super) fn route_between(
    ctx: &SimContext,
    origin: i32,
    destination: i32,
    inputs: Option<&CarriageQuoteInputs>,
) -> Option<Arc<AggregateRoute>> {
    if let Some(inputs) = inputs {
        return inputs.route(ctx, origin, destination);
    }
    AggregateRoute::between(ctx.services.get(), ctx.services.get(), origin, destination)
        .map(Arc::new)
}

/// The route, return route, cached quote inputs and, when known, the carrier's utilisation.
type QuoteSources<'a> = (
    &'a AggregateRoute,
    Option<&'a AggregateRoute>,
    Option<&'a CarriageQuoteInputs>,
    Option<(i64, i64)>,
);

fn operating_forecast(
    ctx: &SimContext,
    order: &DetailedOrder,
    mode: CarriageMode,
    load: CarriageLoad,
    (deadline, currency): (i32, i32),
    fault: CarriageFaultForecast,
    (route, return_route, inputs, known): QuoteSources,
) -> Option<FreightForecast> {
    let row = order.row as usize;
    let agents = ctx.world.get::<AgentTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let groups = ctx.world.get::<GroupTable>();
    let home = node_currency(nodes, agents.home[row]);
    let owner = node_currency(nodes, groups.node[order.carrier as usize]);
    let fx = ctx.world.get::<CurrencyState>();
    let config = &ctx.services.database.config;
    let vehicle = vehicle_costs(ctx, order.row, inputs);
    let cargo_value = fx.convert(
        load.unit_value.checked_mul(i64::from(load.units))?,
        currency as usize,
        home as usize,
    );
    let travel = TravelCosts {
        config,
        routes: ctx.services.get(),
        hazards: ctx.services.get(),
        roads: ctx.world.get(),
        development: ctx.world.get(),
        purses: ctx.world.get(),
    };
    let (weeks, route_cost) = vehicle.trip_cost(&travel, load.units, route, return_route);
    let risk = route_risk(
        ctx,
        mode,
        &travel,
        &route.roads,
        vehicle.danger,
        cargo_value,
    );
    let ratio = known.unwrap_or_else(|| {
        inputs.map_or_else(
            || group_utilisation(ctx, order.carrier),
            |inputs| inputs.utilisation(ctx, order.carrier),
        )
    });
    let cost = projected_cost(
        mode,
        config.labor_weekly_wage,
        vehicle.upkeep,
        weeks,
        ratio,
        route_cost,
    );
    let to_principal = fx.rate(home as usize, currency as usize);
    let raw = cost * i128::from(to_principal.raw()) / i128::from(Fx::ONE_RAW);
    let funding_fee = if owner == home {
        0
    } else {
        raw * i128::from(config.exchange_fee.raw()) / i128::from(Fx::ONE_RAW)
    };
    Some(FreightForecast {
        risk,
        costs: TaxAmount::from_raw(raw + funding_fee),
        fault_damages: fault.damages,
        fault_weeks: fault.weeks_late,
        weekly_penalty_permille: order.risk.weekly_penalty_permille,
        receipt_fee: if owner == currency {
            Fx::ZERO
        } else {
            config.exchange_fee
        },
        tax_permille: company_rate(ctx, order.carrier, deadline),
    })
}

pub(crate) struct AgencyLegEconomics {
    pub cost: TaxAmount,
    pub delivery_ratio: i128,
}

/// The carrier and the sales agent price the same route, costs and raid exposure.
/// The agency also projects its own toll bill and any unused freight refund.
pub(crate) fn agency_leg_economics(
    ctx: &SimContext,
    order: &mut DetailedOrder,
    mode: CarriageMode,
    load: CarriageLoad,
    (deadline, currency): (i32, i32),
    own_vehicle: bool,
    inputs: Option<&CarriageQuoteInputs>,
) -> Option<AgencyLegEconomics> {
    let route = route_between(ctx, load.origin, load.destination, inputs)?;
    let forecast = operating_forecast(
        ctx,
        order,
        mode,
        load,
        (deadline, currency),
        CarriageFaultForecast::default(),
        (&route, None, inputs, None),
    )?;
    let haul = if own_vehicle {
        forecast.costs
    } else {
        order.freight = forecast.minimum_freight(order.shipper.spendable(&ctx.world)?)?;
        freight_revenue(order.freight, forecast.risk)
    };
    Some(AgencyLegEconomics {
        cost: TaxAmount::from_raw(haul.raw() + route_tolls(ctx, load, &route, currency)),
        delivery_ratio: freight_revenue(1, forecast.risk).raw(),
    })
}

fn route_tolls(
    ctx: &SimContext,
    load: CarriageLoad,
    route: &AggregateRoute,
    currency: i32,
) -> i128 {
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let tolls = ctx.services.get::<NodeTolls>();
    let specialties = ctx.services.get::<NodeSpecialties>();
    let markets = ctx.world.get::<MarketStore>();
    let fx = ctx.world.get::<CurrencyState>();
    let category = markets.good_category[load.good as usize];
    let config = &ctx.services.database.config;
    route
        .roads
        .iter()
        .filter_map(|&road| {
            let node = routes.to[road as usize];
            let (_, cell) = find_nearest_market(nodes, markets, node, load.good)?;
            let at = node as usize;
            let start = specialties.start[at] as usize;
            let stop = start + specialties.count[at] as usize;
            let surcharge = specialties.base_good[start..stop].iter().any(|&base| {
                markets.good_category[base as usize * QualityGrade::COUNT] == category
            });
            let toll_rate = tolls.tariff[at] + i64::from(surcharge) * tolls.specialty_surcharge[at];
            let value = i64::from(load.units) * i64::from(markets.price[cell]);
            let due = Fx::mul_int_raw(value, toll_rate);
            let toll_currency = node_currency(nodes, node);
            let rate = fx.rate(toll_currency as usize, currency as usize).raw();
            let cost = i128::from(due) * i128::from(rate);
            let fee = if toll_currency == currency {
                0
            } else {
                cost * i128::from(config.exchange_fee.raw()) / i128::from(Fx::ONE_RAW)
            };
            Some(cost + fee)
        })
        .sum()
}

pub(crate) fn hire_row_upkeep(ctx: &SimContext, row: usize) -> i64 {
    VehicleCosts::new(ctx, row).upkeep
}

fn vehicle_costs(ctx: &SimContext, row: i32, inputs: Option<&CarriageQuoteInputs>) -> VehicleCosts {
    inputs.map_or_else(
        || VehicleCosts::new(ctx, row as usize),
        |inputs| inputs.vehicle(ctx, row),
    )
}

pub(crate) fn company_rate(ctx: &SimContext, group: i32, week: i32) -> i32 {
    if quarterly_taxpayer(&ctx.world, Account::Group(group), week).is_none() {
        return 0;
    }
    let contracts = ctx.world.get::<ContractTable>();
    let groups = ctx.world.get::<GroupTable>();
    let home = contracts
        .intermediation
        .groups
        .get(&group)
        .map_or(groups.node[group as usize], |metadata| {
            metadata.headquarters
        });
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get(), home);
    if nation < 0 {
        return 0;
    }
    let initial = ctx.services.database.config.tax_company.mul_int(1_000) as i32;
    contracts.company_tax.rate_at(nation, week, initial)
}

fn route_risk(
    ctx: &SimContext,
    mode: CarriageMode,
    travel: &TravelCosts,
    roads: &[i32],
    vehicle: i64,
    value: i64,
) -> FreightRisk {
    let share = travel.config.encounter_cargo_loss;
    let rates = roads.iter().map(|&road| {
        let danger = travel.route_danger(road as usize);
        match mode {
            CarriageMode::Aggregate => {
                Fx::round_shift(((danger * share).raw() / 2).wrapping_mul(vehicle))
            }
            CarriageMode::Detailed if crate::scenario::rules::encounters_off(&ctx.services) => 0,
            CarriageMode::Detailed => {
                let chance = encounter_chance_at(
                    danger.raw(),
                    vehicle,
                    value,
                    travel.config.danger_value_scale,
                );
                (i128::from(Fx::ONE_RAW)
                    - freight_revenue(
                        1,
                        FreightRisk::Detailed {
                            encounter_chance: Fx::from_raw(chance),
                            cargo_loss_share: share,
                        },
                    )
                    .raw()) as i64
            }
        }
    });
    let route_loss = Fx::from_raw(i64::from(expected_raid_loss(Fx::ONE_RAW as i32, rates)));
    FreightRisk::Aggregate { route_loss }
}

pub(crate) fn projected_cost(
    mode: CarriageMode,
    wage: i64,
    upkeep: i64,
    travel: i32,
    ratio: (i64, i64),
    route: i64,
) -> i128 {
    let (numerator, denominator) = match mode {
        CarriageMode::Detailed => (
            (i128::from(wage) + i128::from(upkeep)) * i128::from(travel) * i128::from(ratio.1),
            ratio.0,
        ),
        CarriageMode::Aggregate => aggregate_fixed_cost(wage, upkeep, travel, ratio),
    };
    let scale = i128::from(Fx::ONE_RAW);
    let denominator = i128::from(denominator);
    (numerator * scale + denominator - 1) / denominator + i128::from(route) * scale
}

/// Full-quarter operating cost for a feasible direct hire, in principal currency.
/// `route_costs` covers the same planned loads as the competing outside quotes.
pub fn direct_hire_cost(
    mode: CarriageMode,
    wage: TaxAmount,
    upkeep: TaxAmount,
    travel_weeks: i32,
    route_costs: TaxAmount,
) -> TaxAmount {
    let quarter = i128::from(crate::clock::WEEKS_PER_QUARTER);
    let charge_weeks = if mode.aggregate() {
        i128::from(travel_weeks)
    } else {
        quarter
    };
    TaxAmount::from_raw(quarter * wage.raw() + charge_weeks * upkeep.raw() + route_costs.raw())
}

#[derive(Debug, PartialEq, Eq)]
pub enum CarriageChoice {
    DirectHire,
    Outside(CarriageQuote),
}

/// Compare a single load. The optional direct hire must fit the same shipment
/// and covers the full quarter. Equal outside offers use carrier and row ID.
pub fn select_carriage(
    load: CarriageLoad,
    offers: &[CarriageQuote],
    currency: i32,
    direct: Option<TaxAmount>,
) -> Option<CarriageChoice> {
    let outside = offers
        .iter()
        .filter(|quote| {
            quote.currency == currency
                && quote.deadline <= load.latest_deadline
                && (CarriageLoad {
                    latest_deadline: load.latest_deadline,
                    ..quote.load
                }) == load
        })
        .min_by_key(|quote| (quote.order.freight, quote.order.carrier, quote.order.row));
    if direct.is_some_and(|hire| {
        outside.is_none_or(|quote| prefer_direct_hire(hire, std::slice::from_ref(quote), currency))
    }) {
        return Some(CarriageChoice::DirectHire);
    }
    outside.cloned().map(CarriageChoice::Outside)
}

/// Compare a direct hire with a feasible quarterly schedule of outside quotes
/// in the same currency. Callers establish feasibility for all dated loads.
pub fn prefer_direct_hire(hire: TaxAmount, outside: &[CarriageQuote], currency: i32) -> bool {
    outside.iter().all(|quote| quote.currency == currency)
        && hire.raw()
            <= outside
                .iter()
                .map(|quote| TaxAmount::from_coins(quote.order.freight).raw())
                .sum()
}

#[cfg(test)]
#[path = "quote_tests.rs"]
mod tests;

/// R-44: a hypothetical weekly supply load for a read-only prospective quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prospect {
    pub shipper: Account,
    pub row: i32,
    pub origin: i32,
    pub destination: i32,
    pub good: i32,
    pub units: i32,
    /// The forecast unit value in the destination market's currency (R-52).
    pub unit_value: i64,
    /// Price the carrying side's own row at cost, with no margin.
    pub own: bool,
}

/// Cap of the freight search for a quote without a cash check.
const PROSPECT_CASH_CAP: i64 = 1 << 40;

/// R-44: the `quote_carriage` arithmetic on a hypothetical load, without the stock, cash and
/// presence checks, in the shipper's currency and whole coins. An outside row quotes its
/// minimum profitable freight; an own row costs route fees, travel-week upkeep and wages, guard
/// and expected loss at cost. A merchant row carrying for itself (R-46) is booked for the round
/// trip, so its travel weeks count twice.
pub(crate) fn prospective_cost(ctx: &SimContext, prospect: Prospect) -> Option<i64> {
    let live = &mut |carrier| group_utilisation(ctx, carrier);
    prospective_cost_with(ctx, prospect, live)
}

/// `prospective_cost` with the carrier group's utilisation read from `utilisation`, which must
/// answer what `group_utilisation` answers now.
pub(crate) fn prospective_cost_with(
    ctx: &SimContext,
    prospect: Prospect,
    utilisation: &mut dyn FnMut(i32) -> (i64, i64),
) -> Option<i64> {
    ctx.world
        .probe()
        .count(crate::probe::Counter::ProspectiveCost, 1);
    let mode = CarriageMode::for_row(ctx, prospect.row)?;
    let nodes = ctx.services.get::<NodeTable>();
    let currency = node_currency(nodes, prospect.shipper.node(&ctx.world));
    let load = CarriageLoad {
        shipper: prospect.shipper,
        source_holder: crate::agents::cargo::merchant_holder(prospect.row),
        origin: prospect.origin,
        destination: prospect.destination,
        intake: CarriageIntake::MarketShelf,
        good: prospect.good,
        units: prospect.units,
        unit_value: ctx.world.get::<CurrencyState>().convert(
            prospect.unit_value,
            node_currency(nodes, prospect.destination) as usize,
            currency as usize,
        ),
        latest_deadline: i32::MAX,
    };
    let route = route_for(ctx, load)?;
    // Detailed empty movement pays the normal route fee and weekly operating cost.
    // Aggregate own carriage reserves the return's weeks without charging a movement.
    let return_route = if prospect.own && !mode.aggregate() {
        Some(AggregateRoute::between(
            ctx.services.get(),
            ctx.services.get(),
            load.destination,
            load.origin,
        )?)
    } else {
        None
    };
    let Some(carrier) = payroll_employer(&ctx.world, prospect.row) else {
        return prospect
            .own
            .then(|| self_carriage_cost(ctx, mode, load, (&route, return_route.as_ref()), currency))
            .flatten();
    };
    let order = DetailedOrder {
        shipper: prospect.shipper,
        carrier,
        row: prospect.row,
        source_holder: load.source_holder,
        destination: load.destination,
        intake: load.intake,
        good: load.good,
        units: load.units,
        unit_price: load.unit_value,
        freight: 0,
        risk: approved_terms(&ctx.services.database.config),
    };
    let deadline = ctx.turn() + route.weeks + order.risk.deadline_margin;
    let ratio = Some(utilisation(carrier));
    let forecast = operating_forecast(
        ctx,
        &order,
        mode,
        load,
        (deadline, currency),
        CarriageFaultForecast::default(),
        (&route, return_route.as_ref(), None, ratio),
    )?;
    if prospect.own {
        let value = load.unit_value.checked_mul(i64::from(load.units))?;
        let expected_loss =
            i128::from(value) * (i128::from(Fx::ONE_RAW) - freight_revenue(1, forecast.risk).raw());
        let raw = forecast.costs.raw() + expected_loss + route_tolls(ctx, load, &route, currency);
        Some(ceil_coins(raw))
    } else {
        forecast.minimum_freight(PROSPECT_CASH_CAP)
    }
}

fn ceil_coins(raw: i128) -> i64 {
    let scale = i128::from(Fx::ONE_RAW);
    i64::try_from((raw.max(0) + scale - 1) / scale).unwrap_or(i64::MAX)
}

/// R-46 at cost: the row's own vehicle over the booked round trip, its tolls and the expected
/// raid loss of the cargo.
fn self_carriage_cost(
    ctx: &SimContext,
    mode: CarriageMode,
    load: CarriageLoad,
    (route, return_route): (&AggregateRoute, Option<&AggregateRoute>),
    currency: i32,
) -> Option<i64> {
    let row = load.source_holder - crate::agents::cargo::merchant_holder(0);
    let agents = ctx.world.get::<AgentTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let home = node_currency(nodes, agents.home[row as usize]);
    let config = &ctx.services.database.config;
    let vehicle = VehicleCosts::new(ctx, row as usize);
    let fx = ctx.world.get::<CurrencyState>();
    let travel = TravelCosts {
        config,
        routes: ctx.services.get(),
        hazards: ctx.services.get(),
        roads: ctx.world.get(),
        development: ctx.world.get(),
        purses: ctx.world.get(),
    };
    let (weeks, route_cost) = vehicle.trip_cost(&travel, load.units, route, return_route);
    let ratio = super::utilisation::entrant_utilisation(ctx, agents.home[row as usize], &[row]);
    let cost = projected_cost(
        mode,
        config.labor_weekly_wage,
        vehicle.upkeep,
        weeks,
        ratio,
        route_cost,
    );
    let to_principal = fx.rate(home as usize, currency as usize);
    let running = cost * i128::from(to_principal.raw()) / i128::from(Fx::ONE_RAW);
    let value = load.unit_value.checked_mul(i64::from(load.units))?;
    let cargo_value = fx.convert(value, currency as usize, home as usize);
    let FreightRisk::Aggregate { route_loss } = route_risk(
        ctx,
        mode,
        &travel,
        &route.roads,
        vehicle.danger,
        cargo_value,
    ) else {
        return None;
    };
    let expected_loss = i128::from(value) * i128::from(route_loss.raw());
    Some(ceil_coins(
        running + expected_loss + route_tolls(ctx, load, route, currency),
    ))
}
