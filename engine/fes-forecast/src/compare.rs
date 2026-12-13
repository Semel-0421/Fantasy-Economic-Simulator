use std::collections::{BTreeMap, BTreeSet};

use crate::{
    actuals::{Actuals, Slot},
    money::{mint_index, MintRules},
    price_rules::{
        adjustment_rate, aid_effect, floor_ratio, remaining_gap, resting_price, AidEffect,
        PriceRules, Resting,
    },
};

pub struct Row {
    pub slot: Slot,
    pub metric: String,
    pub key: String,
    pub predicted: f64,
    pub actual: f64,
    pub error_pct: Option<f64>,
}

pub struct Inputs<'a> {
    pub price: &'a PriceRules,
    pub mint: &'a MintRules,
    pub turnover_multiplier: f64,
    pub elasticity: &'a dyn Fn(&str) -> Option<f64>,
    pub break_even: &'a dyn Fn(&str) -> Option<f64>,
    pub unaided: f64,
    pub choke: f64,
}

pub struct AidRow {
    pub slot: Slot,
    pub key: String,
    pub aided_share: f64,
    pub effect: AidEffect,
    pub profit_aided: Option<f64>,
    pub profit_unaided: Option<f64>,
    pub dilemma: bool,
}

#[derive(Default)]
pub struct Comparison {
    pub rows: Vec<Row>,
    pub skipped: usize,
    pub unknown_goods: Vec<String>,
    pub v_max: Option<f64>,
    pub tightness_bankruptcy_corr: Option<f64>,
    pub slowest: Option<(String, f64)>,
    pub below_break_even: usize,
    pub bankruptcy_rate_below: Option<f64>,
    pub bankruptcy_rate_above: Option<f64>,
    pub aid: Vec<AidRow>,
}

pub fn compare(inputs: &Inputs<'_>, actuals: &Actuals) -> Comparison {
    let mut comparison = Comparison::default();
    let mut unknown = BTreeSet::new();
    let mut bankruptcy_totals = [(0.0, 0.0); 2];
    for slot in actuals.slots() {
        compare_continent(&mut comparison, inputs, actuals, &slot);
        compare_goods(&mut comparison, inputs, actuals, &slot, &mut unknown);
        compare_break_even(
            &mut comparison,
            inputs,
            actuals,
            &slot,
            &mut bankruptcy_totals,
        );
        compare_aid(&mut comparison, inputs, actuals, &slot, &mut unknown);
    }
    comparison.unknown_goods = unknown.into_iter().collect();
    summarize_velocity(&mut comparison, actuals);
    let [(above_events, above_facilities), (below_events, below_facilities)] = bankruptcy_totals;
    comparison.bankruptcy_rate_below = quotient(Some(below_events), Some(below_facilities));
    comparison.bankruptcy_rate_above = quotient(Some(above_events), Some(above_facilities));
    comparison
}

fn compare_break_even(
    comparison: &mut Comparison,
    inputs: &Inputs<'_>,
    actuals: &Actuals,
    slot: &Slot,
    bankruptcy_totals: &mut [(f64, f64); 2],
) {
    let facilities: BTreeMap<_, _> = actuals
        .by_good(slot, "good_facilities")
        .into_iter()
        .collect();
    let bankruptcies: BTreeMap<_, _> = actuals
        .by_good(slot, "good_bankruptcies")
        .into_iter()
        .collect();
    for (good, actual) in actuals.by_good(slot, "price_ratio") {
        let Some(predicted) = (inputs.break_even)(&good) else {
            continue;
        };
        if !comparison.record(slot, "break_even", &good, Some(predicted), Some(actual)) {
            continue;
        }
        let below = usize::from(actual < predicted);
        comparison.below_break_even += below;
        if let (Some(&count), Some(&events)) = (
            facilities.get(&good).filter(|&&count| count > 0.0),
            bankruptcies.get(&good),
        ) {
            let (total_events, total_facilities) = &mut bankruptcy_totals[below];
            *total_events += events;
            *total_facilities += count;
        }
    }
}

fn compare_aid(
    comparison: &mut Comparison,
    inputs: &Inputs<'_>,
    actuals: &Actuals,
    slot: &Slot,
    unknown: &mut BTreeSet<String>,
) {
    let measurements = |metric| {
        actuals
            .by_good(slot, metric)
            .into_iter()
            .collect::<BTreeMap<_, _>>()
    };
    let supply = measurements("demand_supply");
    let aided = measurements("profit_aided");
    let unaided = measurements("profit_unaided");
    for (good, aided_share) in actuals.by_good(slot, "aided_share") {
        let Some(elasticity) = (inputs.elasticity)(&good) else {
            unknown.insert(good);
            comparison.skipped += 1;
            continue;
        };
        let Some(effect) = supply.get(&good).and_then(|&demand_supply| {
            aid_effect(
                inputs.price,
                demand_supply,
                aided_share,
                inputs.unaided,
                elasticity,
                inputs.choke,
            )
        }) else {
            comparison.skipped += 1;
            continue;
        };
        let profit_aided = aided.get(&good).copied();
        let profit_unaided = unaided.get(&good).copied();
        let dilemma = effect.sector_revenue_factor < 1.0
            && profit_aided
                .zip(profit_unaided)
                .is_some_and(|(with, without)| with > without);
        comparison.aid.push(AidRow {
            slot: slot.clone(),
            key: good,
            aided_share,
            effect,
            profit_aided,
            profit_unaided,
            dilemma,
        });
    }
}

fn compare_continent(
    comparison: &mut Comparison,
    inputs: &Inputs<'_>,
    actuals: &Actuals,
    slot: &Slot,
) {
    let value = |metric| actuals.value(slot, metric);
    comparison.record(
        slot,
        "price_index",
        "",
        mint_index(inputs.mint, slot.year).ok(),
        value("price_index"),
    );
    comparison.record(
        slot,
        "money_total",
        "",
        value("coin_supply"),
        value("money_total"),
    );
    let required = quotient(
        value("final_consumption_base").map(|v| v * inputs.turnover_multiplier),
        Some(inputs.mint.baseline_money),
    );
    let velocity = quotient(value("cash_turnover"), value("money_total"));
    comparison.record(slot, "velocity", "", required, velocity);
}

fn compare_goods(
    comparison: &mut Comparison,
    inputs: &Inputs<'_>,
    actuals: &Actuals,
    slot: &Slot,
    unknown: &mut BTreeSet<String>,
) {
    let measurements = |metric| {
        actuals
            .by_good(slot, metric)
            .into_iter()
            .collect::<BTreeMap<_, _>>()
    };
    let ratio = measurements("price_ratio");
    let supply = measurements("demand_supply");
    let unmet = measurements("unmet_share");
    let minimum = measurements("min_ratio");
    let goods: BTreeSet<_> = ratio
        .keys()
        .chain(supply.keys())
        .chain(unmet.keys())
        .chain(minimum.keys())
        .collect();
    for good in goods {
        let Some(elasticity) = (inputs.elasticity)(good) else {
            unknown.insert(good.clone());
            comparison.skipped += 3;
            continue;
        };
        let ratio = ratio.get(good).copied();
        let resting = resting_at_anchor(inputs, ratio, supply.get(good).copied(), elasticity);
        let recorded = comparison.record(
            slot,
            "price_ratio",
            good,
            resting.as_ref().map(|r| r.ratio),
            ratio,
        );
        let gap = resting
            .as_ref()
            .filter(|r| !r.runaway && recorded)
            .and_then(|r| adjustment_rate(inputs.price, r.ratio, elasticity))
            .map(|rate| remaining_gap(rate, 52));
        if let Some(gap) =
            gap.filter(|gap| comparison.slowest.as_ref().is_none_or(|(_, max)| gap > max))
        {
            comparison.slowest = Some((good.clone(), gap));
        }
        comparison.record(
            slot,
            "unmet_share",
            good,
            resting.map(|r| r.unmet_share),
            unmet.get(good).copied(),
        );
        comparison.record(
            slot,
            "floor",
            good,
            Some(floor_ratio(inputs.price)),
            minimum.get(good).copied(),
        );
    }
}

fn resting_at_anchor(
    inputs: &Inputs<'_>,
    ratio: Option<f64>,
    supply_ratio: Option<f64>,
    elasticity: f64,
) -> Option<Resting> {
    let ratio = ratio.filter(|&r| r > 0.0)?;
    let supply_ratio = supply_ratio.filter(|&r| r > 0.0)?;
    let demand_at_anchor = supply_ratio * ratio.powf(elasticity);
    if !demand_at_anchor.is_finite()
        || !inputs.price.max_step.is_finite()
        || inputs.price.max_step < 0.0
        || !inputs.choke.is_finite()
        || inputs.choke < 1.0
    {
        return None;
    }
    Some(resting_price(
        inputs.price,
        demand_at_anchor,
        1.0,
        elasticity,
        inputs.choke,
    ))
}

impl Comparison {
    fn record(
        &mut self,
        slot: &Slot,
        metric: &str,
        key: &str,
        predicted: Option<f64>,
        actual: Option<f64>,
    ) -> bool {
        let (Some(predicted), Some(actual)) = (predicted, actual) else {
            self.skipped += 1;
            return false;
        };
        let error_pct = (predicted != 0.0).then(|| (actual - predicted) / predicted * 100.0);
        if !predicted.is_finite()
            || !actual.is_finite()
            || error_pct.is_some_and(|e| !e.is_finite())
        {
            self.skipped += 1;
            return false;
        }
        self.rows.push(Row {
            slot: slot.clone(),
            metric: metric.into(),
            key: key.into(),
            predicted,
            actual,
            error_pct,
        });
        true
    }
}

fn summarize_velocity(comparison: &mut Comparison, actuals: &Actuals) {
    let velocities = comparison
        .rows
        .iter()
        .filter(|row| row.metric == "velocity");
    comparison.v_max = velocities.clone().map(|row| row.actual).reduce(f64::max);
    let (tightness, bankruptcy): (Vec<_>, Vec<_>) = velocities
        .filter_map(|row| {
            let value = |metric| actuals.value(&row.slot, metric);
            let tightness = quotient(Some(row.predicted), Some(row.actual))?;
            let bankruptcy = quotient(value("bankruptcies"), value("facilities"))?;
            Some((tightness, bankruptcy))
        })
        .unzip();
    comparison.tightness_bankruptcy_corr = pearson(&tightness, &bankruptcy);
}

fn quotient(numerator: Option<f64>, denominator: Option<f64>) -> Option<f64> {
    let denominator = denominator.filter(|&denominator| denominator > 0.0)?;
    let ratio = numerator? / denominator;
    ratio.is_finite().then_some(ratio)
}

pub fn pearson(x: &[f64], y: &[f64]) -> Option<f64> {
    if x.len() != y.len() || x.len() < 3 {
        return None;
    }
    let x = centered(x)?;
    let y = centered(y)?;
    let dot = x.iter().zip(&y).map(|(x, y)| x * y).sum::<f64>();
    let norm = |values: &[f64]| values.iter().map(|v| v * v).sum::<f64>().sqrt();
    quotient(Some(dot), Some(norm(&x) * norm(&y))).map(|corr| corr.clamp(-1.0, 1.0))
}

fn centered(values: &[f64]) -> Option<Vec<f64>> {
    if values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let scale = values.iter().map(|v| v.abs()).fold(0.0, f64::max);
    if scale == 0.0 {
        return None;
    }
    let mean = values.iter().map(|v| v / scale).sum::<f64>() / values.len() as f64;
    Some(values.iter().map(|v| v / scale - mean).collect())
}
