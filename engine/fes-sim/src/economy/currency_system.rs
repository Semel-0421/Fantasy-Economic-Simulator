//! `economy.currency` (C# `CurrencySystem`, `ICurrencyModel` in `Economy/Currency.cs`): the rate
//! update every turn. The model is a service, so the rules can be replaced. Minting is
//! `coinage_system` (Plan 4b).
use super::currency::{CurrencyState, GoldStandardCurrencyModel};
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use fes_data::SimulationConfig;

/// Monetary rules. Replace the service to change how inflation and exchange rates work.
pub trait CurrencyModel: Send + Sync {
    fn initialize(&self, state: &mut CurrencyState, config: &SimulationConfig, seed: u64);
    /// `trust`: each continent's trust in permille (Plan 4c S3b, S4).
    fn update_rates(&self, state: &mut CurrencyState, trust: &[i64]);
}

/// The registered `ICurrencyModel` service.
pub struct CurrencyModelService(pub Box<dyn CurrencyModel>);

impl CurrencyModel for GoldStandardCurrencyModel {
    fn initialize(&self, state: &mut CurrencyState, config: &SimulationConfig, seed: u64) {
        GoldStandardCurrencyModel::initialize(state, config, seed);
    }

    fn update_rates(&self, state: &mut CurrencyState, trust: &[i64]) {
        GoldStandardCurrencyModel::update_rates(state, trust);
    }
}

/// Published once per continent at each yearly mint (by `CoinageSystem`); `coins` is the
/// continent's total for the year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CurrencyMinted {
    pub continent: i32,
    pub year: i32,
    pub coins: i64,
}

pub struct CurrencySystem;

impl System for CurrencySystem {
    fn id(&self) -> &'static str {
        "economy.currency"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        sim_order::DEFAULT
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let mut state =
            std::mem::replace(ctx.world.get_mut::<CurrencyState>(), CurrencyState::new(0));
        ctx.world.journal.close_rate_span(&state.exchange_rate);
        // S3a: the trust fixed at the last new year; full trust without credibility.
        let trust = ctx
            .world
            .try_get::<super::credibility::Credibility>()
            .map_or_else(|| vec![1000; state.continent_count()], |c| c.trust.clone());
        let model = &ctx.services.get::<CurrencyModelService>().0;
        model.update_rates(&mut state, &trust);
        *ctx.world.get_mut::<CurrencyState>() = state;
        Ok(())
    }
}
