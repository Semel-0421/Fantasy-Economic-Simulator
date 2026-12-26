//! Per-continent coin supply and rates (C# `CurrencyState`, section `economy.currency`, version 4:
//! the metal reserves and the mint-rate multiplier are gone, Plan 4b) and the model's turn-0
//! initialisation and rate update. Minting is `coinage_system`.
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::SimulationConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrencyState {
    pub coin_supply: Vec<i64>,
    /// Coin supply at world start; the inflation baseline.
    pub baseline_coin_supply: Vec<i64>,
    /// The continent's money total as last published (DEC-062).
    pub money_total: Vec<i64>,
    pub baseline_money_total: Vec<i64>,
    /// Price level relative to the baseline (1.0 = no inflation).
    pub price_index: Vec<Fx>,
    /// Value of one local coin in reference units.
    pub exchange_rate: Vec<Fx>,
}

impl CurrencyState {
    pub fn new(continent_count: usize) -> Self {
        Self {
            coin_supply: vec![0; continent_count],
            baseline_coin_supply: vec![0; continent_count],
            money_total: vec![0; continent_count],
            baseline_money_total: vec![0; continent_count],
            price_index: vec![Fx::ONE; continent_count],
            exchange_rate: vec![Fx::ONE; continent_count],
        }
    }

    pub fn continent_count(&self) -> usize {
        self.coin_supply.len()
    }

    /// Converts an amount of `from` continent coins into `to` continent coins.
    pub fn convert(&self, amount: i64, from: usize, to: usize) -> i64 {
        if from == to {
            amount
        } else {
            self.rate(from, to).mul_int(amount)
        }
    }

    /// Rate in destination coins per source coin.
    pub(crate) fn rate(&self, from: usize, to: usize) -> Fx {
        if from == to {
            Fx::ONE
        } else {
            self.exchange_rate[from] / self.exchange_rate[to]
        }
    }
}

impl Component for CurrencyState {
    fn key(&self) -> &'static str {
        "economy.currency"
    }

    fn version(&self) -> i32 {
        4
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let n = self.continent_count();
        let _ = w.write_i32(n as i32);
        for c in 0..n {
            let _ = w.write_i64(self.coin_supply[c]);
            let _ = w.write_i64(self.baseline_coin_supply[c]);
            let _ = w.write_i64(self.price_index[c].raw());
            let _ = w.write_i64(self.exchange_rate[c].raw());
        }
        for c in 0..n {
            let _ = w.write_i64(self.money_total[c]);
            let _ = w.write_i64(self.baseline_money_total[c]);
        }
    }

    /// A saved continent count other than this state's is `IoError::InvalidLength`.
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let n = r.read_i32()?;
        if version != 4 || n < 0 || n as usize != self.continent_count() {
            return Err(IoError::InvalidLength);
        }
        for c in 0..n as usize {
            self.coin_supply[c] = r.read_i64()?;
            self.baseline_coin_supply[c] = r.read_i64()?;
            self.price_index[c] = Fx::from_raw(r.read_i64()?);
            self.exchange_rate[c] = Fx::from_raw(r.read_i64()?);
        }
        for c in 0..n as usize {
            self.money_total[c] = r.read_i64()?;
            self.baseline_money_total[c] = r.read_i64()?;
        }
        Ok(())
    }
}

/// Continents start with equal coin supply; rates follow the published money totals.
pub struct GoldStandardCurrencyModel;

impl GoldStandardCurrencyModel {
    pub fn initialize(state: &mut CurrencyState, config: &SimulationConfig, _seed: u64) {
        for c in 0..state.continent_count() {
            state.coin_supply[c] = config.initial_coin_supply;
            state.baseline_coin_supply[c] = config.initial_coin_supply;
            state.money_total[c] = config.initial_coin_supply;
            state.baseline_money_total[c] = config.initial_coin_supply;
        }
        // Every money is fully trusted at world start (S3b).
        Self::update_rates(state, &vec![1000; state.continent_count()]);
    }

    /// S4: each continent's price index over its trust (`trust` in permille, one per continent, never
    /// under the coin floor), normalised to the average; with equal trust these are the plain rates.
    pub fn update_rates(state: &mut CurrencyState, trust: &[i64]) {
        let n = state.continent_count();
        let mut effective = Vec::with_capacity(n);
        for c in 0..n {
            state.price_index[c] =
                Fx::from_ratio(state.money_total[c], state.baseline_money_total[c]);
            let t = trust.get(c).copied().unwrap_or(1000).max(1);
            effective.push(
                (i128::from(state.price_index[c].raw()) * 1000 / i128::from(t))
                    .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64,
            );
        }
        if n == 0 {
            return;
        }
        let sum: i128 = effective.iter().map(|&e| i128::from(e)).sum();
        let average = Fx::from_raw((sum / n as i128) as i64);
        for (rate, &e) in state.exchange_rate.iter_mut().zip(&effective) {
            *rate = average / Fx::from_raw(e);
        }
    }
}
