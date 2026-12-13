use fes_data::SimulationConfig;

use crate::as_float;

pub struct PriceRules {
    pub adjust: f64,
    pub max_step: f64,
    pub anchor: f64,
    pub stock_pressure: f64,
}

impl PriceRules {
    pub fn from_config(c: &SimulationConfig) -> Self {
        Self {
            adjust: as_float(c.price_adjust_rate),
            max_step: as_float(c.price_max_step),
            anchor: as_float(c.price_anchor_rate),
            stock_pressure: as_float(c.stock_pressure),
        }
    }
}

pub struct Resting {
    pub ratio: f64,
    pub unmet_share: f64,
    pub runaway: bool,
}

pub fn floor_ratio(rules: &PriceRules) -> f64 {
    rules.anchor / (rules.anchor + rules.max_step)
}

pub fn runaway_pressure(rules: &PriceRules) -> f64 {
    rules.anchor / rules.adjust
}

pub fn resting_price(
    rules: &PriceRules,
    d0: f64,
    supply: f64,
    elasticity: f64,
    choke: f64,
) -> Resting {
    if d0 <= supply {
        let clearing = if d0 == supply {
            1.0
        } else {
            (d0 / supply).powf(1.0 / elasticity)
        };
        return Resting {
            ratio: clearing.max(floor_ratio(rules)),
            unmet_share: 0.0,
            runaway: false,
        };
    }

    let demand = |ratio: f64| d0 * ratio.powf(-elasticity);
    let residual =
        |ratio| ratio * (rules.anchor - price_step(rules, demand(ratio), supply)) - rules.anchor;
    // At the cutoff use the left-hand demand to detect a missing root before demand drops.
    let runaway = residual(choke) < 0.0;
    let mut lo = 1.0_f64;
    let mut hi = choke;
    if !runaway {
        for _ in 0..64 {
            let mid = lo.midpoint(hi);
            if residual(mid) < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    let ratio = hi;
    let wanted = demand(ratio);
    Resting {
        ratio,
        unmet_share: ((wanted - supply) / wanted).max(0.0),
        runaway,
    }
}

pub struct AidEffect {
    pub supply_factor: f64,
    pub price_factor: f64,
    pub sector_revenue_factor: f64,
}

/// Effect of aid inputs against nobody aiding (spec 5.9). `demand_supply` is the
/// ratio measured with the aided share as it was.
pub fn aid_effect(
    rules: &PriceRules,
    demand_supply: f64,
    aided_share: f64,
    unaided: f64,
    elasticity: f64,
    choke: f64,
) -> Option<AidEffect> {
    let inputs_valid = demand_supply > 0.0
        && (0.0..=1.0).contains(&aided_share)
        && unaided > 0.0
        && unaided <= 1.0
        && elasticity > 0.0
        && rules.max_step >= 0.0
        && choke >= 1.0
        && [demand_supply, elasticity, rules.max_step, choke]
            .iter()
            .all(|v| v.is_finite());
    if !inputs_valid {
        return None;
    }
    let supply_factor = 1.0 + aided_share * (1.0 / unaided - 1.0);
    let resting = |d0| resting_price(rules, d0, 1.0, elasticity, choke).ratio;
    let price_factor = resting(demand_supply) / resting(demand_supply * supply_factor);
    let sector_revenue_factor = supply_factor * price_factor;
    (price_factor > 0.0 && sector_revenue_factor.is_finite()).then_some(AidEffect {
        supply_factor,
        price_factor,
        sector_revenue_factor,
    })
}

pub fn adjustment_rate(rules: &PriceRules, resting_ratio: f64, elasticity: f64) -> Option<f64> {
    if !resting_ratio.is_finite() || resting_ratio < 1.0 || rules.adjust <= 0.0 {
        return None;
    }
    let step = rules.anchor * (1.0 - 1.0 / resting_ratio);
    if step.abs() >= rules.max_step {
        return None;
    }
    let rate = 1.0 + step
        - rules.anchor
        - rules.adjust * elasticity * (1.0 - (step / rules.adjust).powi(2)) / 2.0;
    (rate > 0.0 && rate < 1.0).then_some(rate)
}

pub fn half_life_weeks(rate: f64) -> Option<f64> {
    (rate > 0.0 && rate < 1.0).then(|| 0.5_f64.ln() / rate.ln())
}

pub fn remaining_gap(rate: f64, weeks: u32) -> f64 {
    rate.powf(f64::from(weeks))
}

pub fn mean_gap(rate: f64, weeks: u32) -> f64 {
    (1.0 - remaining_gap(rate, weeks)) / (f64::from(weeks) * (1.0 - rate))
}

pub fn simulate_ratio(
    rules: &PriceRules,
    d0: f64,
    supply: f64,
    elasticity: f64,
    choke: f64,
    turns: usize,
) -> f64 {
    simulate_from(rules, 1.0, d0, supply, elasticity, choke, turns)
}

pub fn simulate_from(
    rules: &PriceRules,
    start: f64,
    d0: f64,
    supply: f64,
    elasticity: f64,
    choke: f64,
    turns: usize,
) -> f64 {
    let mut ratio = start;
    let mut stock = 0.0;
    for _ in 0..turns {
        let demand = if ratio < choke {
            d0 * ratio.powf(-elasticity)
        } else {
            0.0
        };
        let step = price_step(rules, demand, supply + rules.stock_pressure * stock);
        ratio += ratio * step + rules.anchor * (1.0 - ratio);
        stock = (stock + supply - demand).max(0.0);
    }
    ratio
}

fn price_step(rules: &PriceRules, demand: f64, effective_supply: f64) -> f64 {
    let total = demand + effective_supply;
    let pressure = if total == 0.0 {
        0.0
    } else {
        (demand - effective_supply) / total
    };
    (rules.adjust * pressure).clamp(-rules.max_step, rules.max_step)
}
