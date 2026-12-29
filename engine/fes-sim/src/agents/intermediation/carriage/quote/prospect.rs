//! R-44 read-only prospective carriage costs.
use super::*;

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
/// minimum profitable freight and what it asks; an own row costs route fees, travel-week upkeep
/// and wages, guard and expected loss at cost. A merchant row carrying for itself (R-46) is booked
/// for the round trip, so its travel weeks count twice.
pub(crate) fn prospective_cost(ctx: &SimContext, prospect: Prospect) -> Option<FreightAsk> {
    let live = &mut |carrier| group_utilisation(ctx, carrier);
    prospective_cost_with(ctx, prospect, live)
}

/// `prospective_cost` with the carrier group's utilisation read from `utilisation`, which must
/// answer what `group_utilisation` answers now.
pub(crate) fn prospective_cost_with(
    ctx: &SimContext,
    prospect: Prospect,
    utilisation: &mut dyn FnMut(i32) -> (i64, i64),
) -> Option<FreightAsk> {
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
        let routes = (&route, return_route.as_ref());
        let cost = prospect
            .own
            .then(|| self_carriage_cost(ctx, mode, load, routes, currency));
        return cost.flatten().map(FreightAsk::at_cost);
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
    let fault = if prospect.own {
        CarriageFaultForecast::default()
    } else {
        recorded_fault(&ctx.world, carrier, load)
    };
    let forecast = operating_forecast(
        ctx,
        &order,
        mode,
        load,
        (deadline, currency),
        fault,
        (&route, return_route.as_ref(), None, ratio),
    )?;
    if prospect.own {
        let value = load.unit_value.checked_mul(i64::from(load.units))?;
        let expected_loss =
            i128::from(value) * (i128::from(Fx::ONE_RAW) - freight_revenue(1, forecast.risk).raw());
        let raw = forecast.costs.raw() + expected_loss + route_tolls(ctx, load, &route, currency);
        Some(FreightAsk::at_cost(ceil_coins(raw)))
    } else {
        FreightAsk::of(ctx, carrier, &forecast, PROSPECT_CASH_CAP)
    }
}

pub(super) fn ceil_coins(raw: i128) -> i64 {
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
    let ratio = crate::agents::intermediation::carriage::utilisation::entrant_utilisation(
        ctx,
        agents.home[row as usize],
        &[row],
    );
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
