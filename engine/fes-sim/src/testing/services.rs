use super::{LiveValue, Written};
use crate::agents::intermediation::hiring::lifecycle;
use crate::agents::{bond_desk::offers_of, BondOffers, GroupTable, LodState, MoneyTotals};
use crate::economy::MarketFlows;
use crate::world::NodeTolls;
use crate::Simulation;

pub(super) fn empty(sim: &Simulation) -> bool {
    lifecycle::opening_requests_empty(sim.context())
}

pub(super) fn refresh(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    offers_of(
        &mut offers,
        &ctx.world,
        &ctx.services.database.config,
        ctx.turn(),
    );
    *ctx.services.get_mut::<BondOffers>() = offers;
}

pub(super) fn values(sim: &Simulation) -> Vec<LiveValue> {
    let services = &sim.context().services;
    let tolls = services.get::<NodeTolls>();
    let totals = services.get::<MoneyTotals>();
    let offers = services.get::<BondOffers>();
    // Group slots are allocated in batches. Only existing issuers participate.
    let count = sim.world().get::<GroupTable>().count();
    let mut groups = offers.groups.clone();
    groups.truncate(count);
    vec![
        LiveValue::new(
            "LodState.detail",
            Written::EveryTurn,
            services
                .get::<LodState>()
                .detail
                .iter()
                .copied()
                .map(i64::from)
                .collect(),
        ),
        LiveValue::new(
            "MarketFlows.multipliers",
            Written::EveryTurn,
            services.get::<MarketFlows>().multipliers.clone(),
        ),
        LiveValue::new("NodeTolls.tariff", Written::EveryTurn, tolls.tariff.clone()),
        LiveValue::new(
            "NodeTolls.specialty_surcharge",
            Written::EveryTurn,
            tolls.specialty_surcharge.clone(),
        ),
        LiveValue::new(
            "MoneyTotals.nation_cash",
            Written::QuarterClose,
            totals.nation_cash.clone(),
        ),
        LiveValue::new(
            "MoneyTotals.nation_reserve",
            Written::QuarterClose,
            totals.nation_reserve.clone(),
        ),
        LiveValue::new(
            "MoneyTotals.nation_deposits",
            Written::QuarterClose,
            totals.nation_deposits.clone(),
        ),
        LiveValue::new(
            "MoneyTotals.continent_total",
            Written::QuarterClose,
            totals.continent_total.clone(),
        ),
        LiveValue::new(
            "MoneyTotals.continent_loose",
            Written::QuarterClose,
            totals.continent_loose.clone(),
        ),
        LiveValue::new(
            "BondOffers.turn",
            Written::OnDemand,
            vec![i64::from(offers.turn)],
        ),
        LiveValue::new(
            "BondOffers.houses",
            Written::OnDemand,
            offers.houses.clone(),
        ),
        LiveValue::new("BondOffers.groups", Written::OnDemand, groups),
        LiveValue::new(
            "BondOffers.nations",
            Written::OnDemand,
            offers.nations.clone(),
        ),
    ]
}
