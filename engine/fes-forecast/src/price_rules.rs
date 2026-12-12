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

pub fn simulate_ratio(
    rules: &PriceRules,
    d0: f64,
    supply: f64,
    elasticity: f64,
    choke: f64,
    turns: usize,
) -> f64 {
    let mut ratio: f64 = 1.0;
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
