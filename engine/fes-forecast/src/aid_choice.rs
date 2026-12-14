//! Whether an aid pays and how many owners buy it (spec 5.11 F8 and 5.12 F9).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fes_core::enums::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::{GoodDef, RecipeDef};
use fes_data::SimulationConfig;

use crate::as_float;
use crate::price_rules::{resting_price, PriceRules};

const GRADES: usize = 4;

/// Numbers of the aid redesign that the data files do not hold yet.
pub struct AidDesign {
    /// Output without a quantity aid, as a share of the recipe.
    pub unaided: f64,
    /// Share of each output line a quality aid moves one grade up.
    pub grade_up: f64,
    /// Owners who buy only when the aid pays.
    pub calculating: f64,
    /// Owners who always buy.
    pub customary: f64,
    /// Share of the aid's price an aid subsidy pays.
    pub subsidy_share: f64,
}

impl AidDesign {
    /// The placeholders of the aid redesign spec (2026-12-14), sections 5 and 6.
    pub fn placeholders(unaided: f64) -> Self {
        Self {
            unaided,
            grade_up: 0.2,
            calculating: 0.5,
            customary: 0.3,
            subsidy_share: 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AidKind {
    Quantity,
    Quality,
}

impl AidKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Quantity => "quantity",
            Self::Quality => "quality",
        }
    }
}

/// One output good of a recipe, by grade. A price of 0 means the grade does not exist.
pub struct GoodLines {
    pub quantity: [f64; GRADES],
    pub price: [f64; GRADES],
    pub elasticity: f64,
}

pub struct AidRecipe {
    pub key: String,
    pub kind: AidKind,
    /// Weekly price of every aid line at base prices.
    pub cost: f64,
    pub aid_lines: usize,
    pub goods: Vec<GoodLines>,
}

pub struct Market<'a> {
    pub rules: &'a PriceRules,
    pub choke: f64,
}

pub struct Outcome {
    /// What one facility earns more in a week by buying the aid.
    pub gain: f64,
    /// Revenue of all producers against nobody buying.
    pub revenue_factor: f64,
}

impl AidRecipe {
    /// Gain and sector revenue when `share` of the producers buy the aid.
    /// Without a market every price stays at its anchor.
    pub fn outcome(&self, design: &AidDesign, market: Option<&Market<'_>>, share: f64) -> Outcome {
        let mut gain = 0.0;
        let mut revenue = 0.0;
        let mut revenue_alone = 0.0;
        for good in &self.goods {
            let value = self.value(design, market, good, share);
            let alone = self.value(design, market, good, 0.0);
            revenue += total(&self.supply(design, good, share), &value);
            revenue_alone += total(&self.supply(design, good, 0.0), &alone);
            gain += match self.kind {
                AidKind::Quantity => (1.0 - design.unaided) * total(&good.quantity, &value),
                AidKind::Quality => (0..GRADES - 1)
                    .filter(|&g| good.price[g + 1] > 0.0)
                    .map(|g| design.grade_up * good.quantity[g] * (value[g + 1] - value[g]))
                    .sum(),
            };
        }
        Outcome {
            gain,
            revenue_factor: if revenue_alone > 0.0 {
                revenue / revenue_alone
            } else {
                1.0
            },
        }
    }

    /// Share of the producers who buy once prices have settled (F9).
    pub fn resting_share(&self, design: &AidDesign, market: &Market<'_>, cost: f64) -> f64 {
        let pays = |share| self.outcome(design, Some(market), share).gain > cost;
        let mut lo = design.customary;
        let mut hi = design.customary + design.calculating;
        if pays(hi) {
            return hi;
        }
        if !pays(lo) {
            return lo;
        }
        for _ in 0..50 {
            let mid = lo.midpoint(hi);
            if pays(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn supply(&self, design: &AidDesign, good: &GoodLines, share: f64) -> [f64; GRADES] {
        let mut supply = good.quantity;
        match self.kind {
            AidKind::Quantity => {
                let factor = design.unaided + (1.0 - design.unaided) * share;
                supply.iter_mut().for_each(|quantity| *quantity *= factor);
            }
            AidKind::Quality => {
                for g in (0..GRADES - 1).filter(|&g| good.price[g + 1] > 0.0) {
                    let moved = design.grade_up * share * good.quantity[g];
                    supply[g] -= moved;
                    supply[g + 1] += moved;
                }
            }
        }
        supply
    }

    /// Price of one unit by grade. Demand is the recipe as written; a grade the recipe
    /// does not make is assumed to sell at its anchor.
    fn value(
        &self,
        design: &AidDesign,
        market: Option<&Market<'_>>,
        good: &GoodLines,
        share: f64,
    ) -> [f64; GRADES] {
        let mut value = good.price;
        let Some(market) = market else {
            return value;
        };
        let supply = self.supply(design, good, share);
        for g in 0..GRADES {
            if good.quantity[g] > 0.0 && supply[g] > 0.0 {
                value[g] *= resting_price(
                    market.rules,
                    good.quantity[g],
                    supply[g],
                    good.elasticity,
                    market.choke,
                )
                .ratio;
            }
        }
        value
    }
}

fn total(quantity: &[f64; GRADES], value: &[f64; GRADES]) -> f64 {
    quantity.iter().zip(value).map(|(q, v)| q * v).sum()
}

/// Every recipe of the loaded era that has an aid.
pub fn recipes(db: &GameDatabase) -> Vec<AidRecipe> {
    let used: BTreeSet<_> = db
        .facilities
        .iter()
        .map(|facility| facility.recipe)
        .collect();
    used.into_iter()
        .map(|index| &db.recipes[index])
        .filter(|recipe| !recipe.aids.is_empty() && !recipe.outputs.is_empty())
        .map(|recipe| aid_recipe(db, recipe))
        .collect()
}

fn aid_recipe(db: &GameDatabase, recipe: &RecipeDef) -> AidRecipe {
    let mut goods = BTreeMap::new();
    for line in &recipe.outputs {
        let lines = goods
            .entry(line.good.base_index())
            .or_insert_with(|| good_lines(db, db.good(line.good)));
        lines.quantity[grade_index(line.good.grade())] += f64::from(line.quantity);
    }
    AidRecipe {
        key: recipe.key.clone(),
        kind: if is_necessity(db, db.good(recipe.outputs[0].good)) {
            AidKind::Quality
        } else {
            AidKind::Quantity
        },
        cost: recipe
            .aids
            .iter()
            .map(|aid| f64::from(aid.quantity) * f64::from(db.good(aid.good).base_price))
            .sum(),
        aid_lines: recipe.aids.len(),
        goods: goods.into_values().collect(),
    }
}

fn good_lines(db: &GameDatabase, def: &GoodDef) -> GoodLines {
    // The same split as the compare report: only luxuries and semi-luxuries are elastic.
    let elastic = def.traits.is_luxury || def.traits.is_semi;
    GoodLines {
        quantity: [0.0; GRADES],
        price: by_grade(db, &def.base_key, |good| good.base_price),
        elasticity: as_float(if elastic {
            db.config.luxury_elasticity
        } else {
            db.config.necessity_elasticity
        }),
    }
}

/// Class `necessity` of goods.csv: neither luxury nor semi, and households buy it.
/// A good without a class has no household demand in either data set.
fn is_necessity(db: &GameDatabase, def: &GoodDef) -> bool {
    let demand: f64 = by_grade(db, &def.base_key, |good| good.base_demand)
        .iter()
        .sum();
    !def.traits.is_luxury && !def.traits.is_semi && demand > 0.0
}

fn grade_index(grade: QualityGrade) -> usize {
    QualityGrade::ALL
        .iter()
        .position(|&g| g == grade)
        .unwrap_or(0)
}

fn by_grade(db: &GameDatabase, base_key: &str, pick: fn(&GoodDef) -> i32) -> [f64; GRADES] {
    let mut values = [0.0; GRADES];
    for (g, &grade) in QualityGrade::ALL.iter().enumerate().take(GRADES) {
        if let Some(id) = db.try_get_good(base_key, grade) {
            values[g] = f64::from(pick(db.good(id)));
        }
    }
    values
}

struct Line<'a> {
    key: &'a str,
    at_base: f64,
    share: f64,
    subsidised: f64,
    revenue: f64,
}

/// Appends the era's lines to the report and its rows to the CSV.
pub fn report(text: &mut String, csv: &mut String, db: &GameDatabase, config: &SimulationConfig) {
    let era = db.era();
    let design = AidDesign::placeholders(as_float(config.facility_unaided_output));
    let rules = PriceRules::from_config(config);
    let market = Market {
        rules: &rules,
        choke: as_float(config.necessity_choke),
    };
    let all = recipes(db);
    let several = all.iter().filter(|recipe| recipe.aid_lines > 1).count();
    if several > 0 {
        writeln!(
            text,
            "NOTE era {era}: {several} recipes have more than one aid; the cost is their sum"
        )
        .unwrap();
    }
    for kind in [AidKind::Quantity, AidKind::Quality] {
        let mut lines = Vec::new();
        for recipe in all.iter().filter(|recipe| recipe.kind == kind) {
            let line = Line {
                key: &recipe.key,
                at_base: recipe.outcome(&design, None, 0.0).gain / recipe.cost,
                share: recipe.resting_share(&design, &market, recipe.cost),
                subsidised: recipe.resting_share(
                    &design,
                    &market,
                    recipe.cost * (1.0 - design.subsidy_share),
                ),
                revenue: 0.0,
            };
            let revenue = recipe
                .outcome(&design, Some(&market), line.share)
                .revenue_factor;
            let (name, key) = (kind.name(), line.key);
            let (at_base, share, subsidised) = (line.at_base, line.share, line.subsidised);
            writeln!(
                csv,
                "aid_choice,{era},{key},,{at_base},{share},{revenue},{name}"
            )
            .unwrap();
            writeln!(csv, "aid_subsidy,{era},{key},,{subsidised},,,{name}").unwrap();
            lines.push(Line { revenue, ..line });
        }
        if lines.is_empty() {
            continue;
        }
        let n = lines.len() as f64;
        let mean = |pick: fn(&Line<'_>) -> f64| lines.iter().map(pick).sum::<f64>() / n;
        writeln!(
            text,
            "era {era} {}: {} recipes, {} pay at base prices; resting share {:.2}, with subsidy {:.2}; sector revenue {:.3}x",
            kind.name(),
            lines.len(),
            lines.iter().filter(|line| line.at_base > 1.0).count(),
            mean(|line| line.share),
            mean(|line| line.subsidised),
            mean(|line| line.revenue),
        )
        .unwrap();
        lines.sort_by(|left, right| left.at_base.total_cmp(&right.at_base));
        for line in lines.iter().filter(|line| line.at_base <= 1.0).take(5) {
            writeln!(
                text,
                "  {}: gain {:.2} of cost, share {:.2}, with subsidy {:.2}",
                line.key, line.at_base, line.share, line.subsidised
            )
            .unwrap();
        }
    }
}
