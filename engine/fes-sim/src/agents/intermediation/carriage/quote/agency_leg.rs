//! What it costs a sales agent to bring its consignor's goods to the market.
use super::*;

pub(crate) struct AgencyLegEconomics {
    pub cost: TaxAmount,
    pub delivery_ratio: i128,
}

/// A leg before its freight is settled.
pub(crate) struct AgencyLeg {
    /// None: the agent's own vehicle, at its cost.
    ask: Option<FreightAsk>,
    forecast: FreightForecast,
    tolls: i128,
}

/// The carrier and the sales agent price the same route, costs and raid exposure.
/// The agency also projects its own toll bill and any unused freight refund.
pub(crate) fn agency_leg(
    ctx: &SimContext,
    order: &DetailedOrder,
    mode: CarriageMode,
    load: CarriageLoad,
    (deadline, currency): (i32, i32),
    own_vehicle: bool,
    inputs: Option<&CarriageQuoteInputs>,
) -> Option<AgencyLeg> {
    let route = route_between(ctx, load.origin, load.destination, inputs)?;
    let fault = if own_vehicle {
        CarriageFaultForecast::default()
    } else {
        recorded_fault(&ctx.world, order.carrier, load)
    };
    let forecast = operating_forecast(
        ctx,
        order,
        mode,
        load,
        (deadline, currency),
        fault,
        (&route, None, inputs, None),
    )?;
    let ask = if own_vehicle {
        None
    } else {
        let purse = order.shipper.spendable(&ctx.world)?;
        Some(FreightAsk::of(ctx, order.carrier, &forecast, purse)?)
    };
    Some(AgencyLeg {
        ask,
        forecast,
        tolls: route_tolls(ctx, load, &route, currency),
    })
}

impl AgencyLeg {
    /// The freight, its economics and what `counter` makes of them: at the price the carrier asks,
    /// or at the highest under it that `counter` takes.
    pub fn agree<T>(
        &self,
        counter: impl Fn(&AgencyLegEconomics) -> Option<T>,
    ) -> Option<(i64, AgencyLegEconomics, T)> {
        let at = |freight| {
            let economics = self.economics(freight);
            counter(&economics).map(|taken| (freight, economics, taken))
        };
        let Some(ask) = self.ask else {
            return at(0);
        };
        at(ask.asked).or_else(|| at(ask.come_down(|freight| at(freight).is_some())?))
    }

    fn economics(&self, freight: i64) -> AgencyLegEconomics {
        let haul = if self.ask.is_some() {
            freight_revenue(freight, self.forecast.risk)
        } else {
            self.forecast.costs
        };
        AgencyLegEconomics {
            cost: TaxAmount::from_raw(haul.raw() + self.tolls),
            delivery_ratio: freight_revenue(1, self.forecast.risk).raw(),
        }
    }
}
