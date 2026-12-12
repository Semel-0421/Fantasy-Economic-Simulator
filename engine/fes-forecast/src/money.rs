use fes_data::SimulationConfig;

use crate::{as_float, ForecastError};

pub struct MintRules {
    pub baseline_money: f64,
    pub mintable_coins: f64,
    pub rate: f64,
}

impl MintRules {
    pub fn from_config(c: &SimulationConfig) -> Self {
        Self {
            baseline_money: c.initial_coin_supply as f64,
            mintable_coins: c.initial_gold_reserve as f64 * c.coins_per_gold_unit as f64
                + c.initial_silver_reserve as f64 * c.coins_per_silver_unit as f64,
            rate: as_float(c.mint_rate_per_year),
        }
    }
}

pub fn mint_path(rules: &MintRules, years: usize) -> Result<Vec<f64>, ForecastError> {
    if !rules.baseline_money.is_finite() || rules.baseline_money <= 0.0 {
        return Err(ForecastError::Domain(
            "baseline money must be positive".into(),
        ));
    }
    if !(0.0..=1.0).contains(&rules.rate) {
        return Err(ForecastError::Domain(
            "mint rate must be between 0 and 1".into(),
        ));
    }
    let reserve_ratio = rules.mintable_coins / rules.baseline_money;
    let mut remaining = 1.0;
    let mut path = vec![1.0];
    for _ in 0..years {
        remaining *= 1.0 - rules.rate;
        path.push(1.0 + reserve_ratio * (1.0 - remaining));
    }
    Ok(path)
}

pub fn price_level_ceiling(rules: &MintRules) -> f64 {
    1.0 + rules.mintable_coins / rules.baseline_money
}
