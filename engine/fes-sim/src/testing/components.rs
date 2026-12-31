use super::{LiveValue, Written};
use crate::agents::{AssetMarkets, ContractTable, DevelopmentState};
use crate::economy::{HouseholdCash, MarketStore};
use crate::Simulation;

pub(super) fn values(sim: &Simulation) -> Vec<LiveValue> {
    let world = sim.world();
    let mut result = Vec::new();
    if let Some(development) = world.try_get::<DevelopmentState>() {
        result.push(LiveValue::new(
            "DevelopmentState.subsidy_rate",
            Written::EveryTurn,
            development.subsidy_rate.clone(),
        ));
        result.push(LiveValue::new(
            "DevelopmentState.subsidy_left",
            Written::EveryTurn,
            development.subsidy_left.clone(),
        ));
    }
    if let Some(assets) = world.try_get::<AssetMarkets>() {
        result.push(LiveValue::new(
            "AssetMarkets.burst_nation",
            Written::QuarterClose,
            assets.burst_nation.iter().copied().map(i64::from).collect(),
        ));
    }
    if let Some(cash) = world.try_get::<HouseholdCash>() {
        result.push(LiveValue::new(
            "HouseholdCash.before_harvest",
            Written::EveryTurn,
            cash.before_harvest.iter().copied().map(i64::from).collect(),
        ));
        result.push(LiveValue::new(
            "HouseholdCash.reach_out",
            Written::EveryTurn,
            cash.reach_out.clone(),
        ));
    }
    if let Some(markets) = world.try_get::<MarketStore>() {
        result.push(LiveValue::new(
            "MarketStore.cleared_demand",
            Written::EveryTurn,
            markets
                .cleared_demand
                .iter()
                .copied()
                .map(i64::from)
                .collect(),
        ));
    }
    if let Some(contracts) = world.try_get::<ContractTable>() {
        // The clock has advanced. Earlier marks cannot affect the completed week.
        result.push(LiveValue::new(
            "ContractTable.company_tax.capitalized",
            Written::EveryTurn,
            contracts
                .company_tax
                .capitalized
                .indices_at(sim.turn() - 1)
                .map(|index| index as i64)
                .collect(),
        ));
    }
    result
}

pub(super) fn empty(sim: &Simulation) -> bool {
    let world = sim.world();
    world
        .try_get::<HouseholdCash>()
        .is_none_or(|cash| cash.consumption_sales.is_empty() && cash.spoilage.is_empty())
        && world
            .try_get::<MarketStore>()
            .is_none_or(|markets| markets.lots.intake_is_empty())
        && world
            .try_get::<ContractTable>()
            .is_none_or(|contracts| contracts.loaded_titles.is_empty())
}
