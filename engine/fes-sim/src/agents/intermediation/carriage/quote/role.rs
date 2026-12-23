//! Common carriage inputs for a candidate that may still be an independent merchant.
use super::prospect::ceil_coins;
use super::*;
use crate::agents::intermediation::carriage::utilisation::group_headquarters;
use crate::agents::intermediation::carriage::CarriageQuoteInputs;
use crate::agents::intermediation::expected_profit::{
    CarrierRoleForecast, ProfitForecast, RoleCarriage, RoleForecast,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::settlement::exchange::source_to_cover;

#[derive(Clone, Copy)]
pub(crate) struct RolePosition {
    pub home: i32,
    pub headquarters: i32,
    pub projected_home: bool,
}

/// R8 treats this as a cash-feasible opportunity. It only prices an unsigned load.
pub(crate) fn carrier_opportunity(
    ctx: &SimContext,
    inputs: &CarriageQuoteInputs,
    (row, company, utilisation): (i32, Option<i32>, (i64, i64)),
    (load, shipper_cash): (CarriageLoad, i64),
    working_cash: i64,
    rate_permille: i32,
    position: Option<RolePosition>,
) -> Option<(CarrierRoleForecast, i64, i64)> {
    let projected = position.is_some_and(|at| at.projected_home);
    let mode = role_mode(ctx, row, projected.then_some(load.origin))?;
    let route = inputs.route(ctx, load.origin, load.destination)?;
    let config = &ctx.services.database.config;
    let deadline = route.weeks + approved_terms(config).deadline_margin;
    if deadline > WEEKS_PER_QUARTER
        || ctx.turn() + deadline > load.latest_deadline
        || role_vehicle_room(
            ctx,
            inputs,
            row,
            (load.origin, load.destination, load.good),
            projected,
        ) < load.units
    {
        return None;
    }
    let nodes = ctx.services.get::<NodeTable>();
    let fx = ctx.world.get::<CurrencyState>();
    let (home_node, headquarters) = role_locations(ctx, row, company, position);
    let home = node_currency(nodes, home_node) as usize;
    let currency = node_currency(nodes, headquarters) as usize;
    let shipper = node_currency(nodes, load.shipper.node(&ctx.world)) as usize;
    let value = load.unit_value.checked_mul(i64::from(load.units))?;
    let vehicle = inputs.vehicle(ctx, row);
    let travel = role_travel(ctx);
    let (weeks, route_cost) = vehicle.trip_cost(&travel, load.units, &route, None);
    let risk = route_risk(
        ctx,
        mode,
        &travel,
        &route.roads,
        vehicle.danger,
        fx.convert(value, shipper, home),
    );
    let raw = projected_cost(
        mode,
        config.labor_weekly_wage,
        vehicle.upkeep,
        weeks,
        utilisation,
        route_cost,
    );
    let budget = ceil_coins(raw);
    if budget > working_cash {
        return None;
    }
    let base_cost = raw * i128::from(fx.rate(home, currency).raw()) / i128::from(Fx::ONE_RAW);
    let finance = if home == currency {
        0
    } else {
        base_cost * i128::from(config.exchange_fee.raw()) / i128::from(Fx::ONE_RAW)
    };
    let receipt_fee = if shipper == currency {
        Fx::ZERO
    } else {
        config.exchange_fee
    };
    let costs = TaxAmount::from_raw(base_cost + finance);
    let forecast = FreightForecast {
        risk,
        costs,
        fault_damages: TaxAmount::default(),
        fault_weeks: 0,
        weekly_penalty_permille: approved_terms(config).weekly_penalty_permille,
        receipt_fee,
        tax_permille: rate_permille,
    };
    let cap = shipper_cash.min(value);
    let trip = RoleCarriage {
        row,
        travel_weeks: weeks,
        route_cost,
    };
    let (forecast, price) =
        at_affordable_freight(forecast, fx.convert(cap, shipper, currency), finance, trip)?;
    let shipper_payment = source_to_cover(price, fx.rate(shipper, currency));
    (shipper_payment <= cap).then_some((forecast, budget, shipper_payment))
}

fn role_locations(
    ctx: &SimContext,
    row: i32,
    company: Option<i32>,
    position: Option<RolePosition>,
) -> (i32, i32) {
    if let Some(at) = position {
        return (at.home, at.headquarters);
    }
    let home = ctx.world.get::<AgentTable>().home[row as usize];
    let headquarters = company
        .and_then(|group| group_headquarters(ctx, group))
        .unwrap_or(home);
    (home, headquarters)
}

pub(crate) fn role_vehicle_room(
    ctx: &SimContext,
    inputs: &CarriageQuoteInputs,
    row: i32,
    (origin, destination, good): (i32, i32, i32),
    projected: bool,
) -> i32 {
    if projected {
        inputs.projected_vehicle_room(ctx, row, origin, destination, good)
    } else {
        inputs.facility_vehicle_room(ctx, row, origin, destination, good)
    }
}

pub(crate) fn role_mode(
    ctx: &SimContext,
    row: i32,
    projected_home: Option<i32>,
) -> Option<CarriageMode> {
    projected_home.map_or_else(
        || CarriageMode::for_row(ctx, row),
        |home| Some(CarriageMode::at_location(ctx, home, home)),
    )
}

fn at_affordable_freight(
    quote: FreightForecast,
    cap: i64,
    funding_fee: i128,
    trip: RoleCarriage,
) -> Option<(CarrierRoleForecast, i64)> {
    let price = quote.minimum_freight(cap)?;
    let revenue = freight_revenue(price, quote.risk);
    let delivery = freight_revenue(1, quote.risk).raw();
    let receipt_fee = revenue.raw() * i128::from(quote.receipt_fee.raw()) / i128::from(Fx::ONE_RAW);
    Some((
        CarrierRoleForecast {
            base: RoleForecast {
                economics: ProfitForecast {
                    revenue,
                    operating_costs: TaxAmount::from_raw(receipt_fee + funding_fee),
                    ..ProfitForecast::default()
                },
                rate_permille: quote.tax_permille,
                loss_risk: Fx::from_raw(Fx::ONE_RAW - delivery as i64),
            },
            trips: vec![trip],
        },
        price,
    ))
}

/// Quarter planning values the row's own viable trip along `road` with the existing no-margin own
/// freight.
pub(crate) fn trading_trip(
    ctx: &SimContext,
    inputs: &CarriageQuoteInputs,
    row: i32,
    (load, road): (CarriageLoad, usize),
    capacity: i32,
    projected: bool,
) -> Option<(i64, Fx)> {
    let mode = role_mode(ctx, row, projected.then_some(load.origin))?;
    let route = AggregateRoute::direct(ctx.services.get(), road);
    let back = inputs.route(ctx, load.destination, load.origin)?;
    let trips = (load.units - 1) / capacity + 1;
    if trips * (route.weeks + back.weeks) > WEEKS_PER_QUARTER {
        return None;
    }
    let vehicle = inputs.vehicle(ctx, row);
    let travel = role_travel(ctx);
    let currency = node_currency(ctx.services.get::<NodeTable>(), load.origin);
    let mut route_cost = 0;
    let mut weeks = 0;
    let mut loss_cost = 0;
    let mut tolls = 0;
    for leg in 0..trips {
        let units = capacity.min(load.units - leg * capacity);
        let (duration, fees) = vehicle.trip_cost(
            &travel,
            units,
            &route,
            (!mode.aggregate()).then_some(back.as_ref()),
        );
        let value = load.unit_value.checked_mul(i64::from(units))?;
        let risk = route_risk(ctx, mode, &travel, &route.roads, vehicle.danger, value);
        let lost = Fx::ONE_RAW - freight_revenue(1, risk).raw() as i64;
        loss_cost += i128::from(value) * i128::from(lost);
        tolls += route_tolls(ctx, CarriageLoad { units, ..load }, &route, currency);
        weeks += duration;
        route_cost += fees;
    }
    let operating = direct_hire_cost(
        mode,
        TaxAmount::from_coins(ctx.services.database.config.labor_weekly_wage),
        TaxAmount::from_coins(vehicle.upkeep),
        weeks,
        TaxAmount::from_coins(route_cost),
    );
    let value = load.unit_value.checked_mul(i64::from(load.units))?;
    Some((
        ceil_coins(operating.raw() + loss_cost + tolls),
        Fx::from_raw((loss_cost / i128::from(value)) as i64),
    ))
}

fn role_travel(ctx: &SimContext) -> TravelCosts<'_> {
    TravelCosts {
        config: &ctx.services.database.config,
        routes: ctx.services.get(),
        hazards: ctx.services.get(),
        roads: ctx.world.get(),
        development: ctx.world.get(),
        purses: ctx.world.get(),
    }
}
