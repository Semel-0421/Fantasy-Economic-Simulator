//! Whether households that eat fresh food first leave preserved food a market (spec 5.13 F12).
//!
//! Fresh output is sized by today's demand weights. Quantities force the split: what
//! households do not eat fresh must be preserved, and the preserved food made must be the
//! preserved food wanted. Households hold that split only at a price gap (F2), which sets the
//! preserved price against the fresh one; the processor's margin at that price says whether
//! preserving pays. Spoilage on the way to the table (R1) moves all of it with distance.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fes_core::enums::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeDef;

/// Numbers of the seasons spec that the data files do not hold yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreshDesign {
    /// Price ratio at which households stop buying the fresh good (F2).
    pub premium: f64,
}

impl FreshDesign {
    pub fn placeholders() -> Self {
        Self { premium: 1.5 }
    }
}

/// A food group of the seasons spec (F1) with its placeholders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupSpec {
    pub name: &'static str,
    pub fresh: &'static str,
    pub preserved: &'static [&'static str],
    /// Share of the fresh good lost each week (R1).
    pub spoil: f64,
    /// Weeks of the year the fresh good is harvested; 52 when it has no season (C2, temperate).
    pub season_weeks: f64,
}

pub const GROUPS: [GroupSpec; 3] = [
    GroupSpec {
        name: "greens",
        fresh: "produce",
        preserved: &["pickles", "canned_food"],
        spoil: 0.08,
        season_weeks: 16.0,
    },
    GroupSpec {
        name: "meat",
        fresh: "meat",
        preserved: &["sausage"],
        spoil: 0.15,
        season_weeks: 52.0,
    },
    GroupSpec {
        name: "fish",
        fresh: "fish",
        preserved: &["salt_fish"],
        spoil: 0.25,
        season_weeks: 52.0,
    },
];

/// One preserving recipe, per unit of the fresh good it takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Preserver {
    pub recipe: String,
    /// Household demand weight of the preserved good.
    pub weight: f64,
    /// Units of the preserved good per unit of fresh input.
    pub yield_per_fresh: f64,
    /// What the recipe can pay for a unit of fresh input, as a ratio to its anchor price,
    /// with outputs at base prices, other inputs, aids and upkeep paid, before wages.
    pub bid: f64,
    /// Value of the preserved output at base prices over the fresh input at its anchor.
    pub kept_value: f64,
}

/// A food group as the data has it in one era.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: &'static str,
    pub spoil: f64,
    pub season_weeks: f64,
    /// Household demand weight of the fresh good today.
    pub fresh_weight: f64,
    pub preservers: Vec<Preserver>,
}

/// The resting split for households `weeks` away from the source of the fresh good.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// Share of the group's need filled with fresh food while it is in season.
    pub fresh_share: f64,
    /// Fresh output the year needs over the output today's weights imply.
    pub supply_needed: f64,
    /// Price of preserved food as a ratio to its anchor, with fresh food at its anchor at the source.
    pub preserved_ratio: f64,
    /// What processors can pay for fresh input at that price, as a ratio to its anchor;
    /// above 1 preserving pays before wages.
    pub margin: f64,
}

impl Group {
    /// The group's weekly need: the weights of its members today.
    pub fn need(&self) -> f64 {
        self.fresh_weight + self.preserved_weight()
    }

    pub fn preserved_weight(&self) -> f64 {
        self.preservers.iter().map(|p| p.weight).sum()
    }

    /// Fresh output a week that today's demand weights imply.
    pub fn fresh_supply(&self) -> f64 {
        self.fresh_weight + self.fresh_for_preserving()
    }

    fn fresh_for_preserving(&self) -> f64 {
        self.preservers
            .iter()
            .map(|p| p.weight / p.yield_per_fresh)
            .sum()
    }

    /// Preserved units per unit of fresh input, in today's mix.
    pub fn mean_yield(&self) -> f64 {
        self.preserved_weight() / self.fresh_for_preserving()
    }

    /// The processors' bid in today's mix with preserved food at `ratio` of its anchor.
    pub fn mean_bid(&self, ratio: f64) -> f64 {
        let taken = self.fresh_for_preserving();
        self.preservers
            .iter()
            .map(|p| (p.bid + (ratio - 1.0) * p.kept_value) * p.weight / p.yield_per_fresh)
            .sum::<f64>()
            / taken
    }

    /// Share of the fresh good that survives `weeks` of travel and shelf.
    pub fn survival(&self, weeks: u32) -> f64 {
        (1.0 - self.spoil).powi(weeks as i32)
    }

    pub fn split(&self, design: &FreshDesign, weeks: u32) -> Split {
        let survive = self.survival(weeks);
        let (need, season, per_fresh) = (self.need(), self.season_weeks, self.mean_yield());
        let (year_need, supply) = (52.0 * need, 52.0 * self.fresh_supply());
        // Preserved made = preserved wanted:
        // (supply − season·share·need ÷ survive) × yield = year_need − season·share·need.
        let forced =
            (year_need - supply * per_fresh) / (season * need * (1.0 - per_fresh / survive));
        let fresh_share = if forced.is_finite() {
            forced.clamp(0.0, 1.0) + 0.0
        } else {
            self.fresh_weight / need
        };
        let eaten = season * fresh_share * need;
        let needed = eaten / survive + (year_need - eaten) / per_fresh;
        // F2 read backwards: the retail gap at which households take just that share.
        let gap = design.premium - (design.premium - 1.0) * fresh_share;
        let preserved_ratio = 1.0 / (survive * gap);
        Split {
            fresh_share,
            supply_needed: needed / supply,
            preserved_ratio,
            margin: self.mean_bid(preserved_ratio),
        }
    }
}

/// F2: all of the need while the retail ratio is at most 1, none from the premium on.
pub fn household_share(design: &FreshDesign, retail_ratio: f64) -> f64 {
    ((design.premium - retail_ratio) / (design.premium - 1.0)).clamp(0.0, 1.0)
}

/// The food groups whose fresh good and at least one preserving recipe exist in the era.
pub fn groups(db: &GameDatabase) -> Vec<Group> {
    let used: BTreeSet<_> = db.facilities.iter().map(|f| f.recipe).collect();
    GROUPS
        .iter()
        .filter_map(|spec| {
            let preservers: Vec<_> = spec
                .preserved
                .iter()
                .filter_map(|kept| preserver(db, &used, spec.fresh, kept))
                .collect();
            (!preservers.is_empty()).then(|| Group {
                name: spec.name,
                spoil: spec.spoil,
                season_weeks: spec.season_weeks,
                fresh_weight: demand(db, spec.fresh),
                preservers,
            })
        })
        .collect()
}

fn demand(db: &GameDatabase, base_key: &str) -> f64 {
    QualityGrade::ALL
        .iter()
        .filter_map(|&grade| db.try_get_good(base_key, grade))
        .map(|id| f64::from(db.good(id).base_demand))
        .sum()
}

fn preserver(
    db: &GameDatabase,
    used: &BTreeSet<usize>,
    fresh: &str,
    kept: &str,
) -> Option<Preserver> {
    let is = |line: &fes_data::defs::RecipeLine, key: &str| db.good(line.good).base_key == key;
    let (index, recipe) = used.iter().map(|&i| (i, &db.recipes[i])).find(|(_, r)| {
        r.inputs.iter().any(|l| is(l, fresh)) && r.outputs.iter().any(|l| is(l, kept))
    })?;
    let value = |lines: &[fes_data::defs::RecipeLine], only: Option<bool>| -> f64 {
        lines
            .iter()
            .filter(|l| only.is_none_or(|want| is(l, fresh) == want))
            .map(|l| f64::from(l.quantity) * f64::from(db.good(l.good).base_price))
            .sum()
    };
    let fresh_in: f64 = recipe
        .inputs
        .iter()
        .filter(|l| is(l, fresh))
        .map(|l| f64::from(l.quantity))
        .sum();
    let kept_out: f64 = recipe
        .outputs
        .iter()
        .filter(|l| is(l, kept))
        .map(|l| f64::from(l.quantity))
        .sum();
    let other = value(&recipe.inputs, Some(false)) + value(&recipe.aids, None) + upkeep(db, index);
    let fresh_at_anchor = value(&recipe.inputs, Some(true));
    Some(Preserver {
        recipe: recipe_key(recipe),
        weight: demand(db, kept),
        yield_per_fresh: kept_out / fresh_in,
        bid: (value(&recipe.outputs, None) - other) / fresh_at_anchor,
        kept_value: recipe
            .outputs
            .iter()
            .filter(|l| is(l, kept))
            .map(|l| f64::from(l.quantity) * f64::from(db.good(l.good).base_price))
            .sum::<f64>()
            / fresh_at_anchor,
    })
}

fn recipe_key(recipe: &RecipeDef) -> String {
    recipe.key.clone()
}

fn upkeep(db: &GameDatabase, recipe: usize) -> f64 {
    db.facilities
        .iter()
        .filter(|f| f.recipe == recipe)
        .map(|f| db.config.facility_upkeep[f.tier as usize])
        .min()
        .unwrap_or(0) as f64
}

/// Appends the era's lines to the report and its rows to the CSV.
pub fn report(text: &mut String, csv: &mut String, db: &GameDatabase) {
    let era = db.era();
    let design = FreshDesign::placeholders();
    for group in groups(db) {
        writeln!(
            text,
            "era {era} {}: need {:.0} a week, fresh {:.0} today; season {:.0} weeks, {:.0}% lost a week",
            group.name,
            group.need(),
            group.fresh_weight,
            group.season_weeks,
            group.spoil * 100.0,
        )
        .unwrap();
        for p in &group.preservers {
            writeln!(
                text,
                "  {}: {:.2} preserved per fresh unit, pays up to {:.2} of the fresh anchor at base prices",
                p.recipe, p.yield_per_fresh, p.bid
            )
            .unwrap();
        }
        for weeks in 0..=3 {
            let s = group.split(&design, weeks);
            let name = group.name;
            let (fresh, supply) = (s.fresh_share, s.supply_needed);
            let (ratio, margin) = (s.preserved_ratio, s.margin);
            writeln!(
                text,
                "  {weeks} weeks from the source: fresh share {fresh:.2}, fresh output needed {supply:.2} of today's, preserved at {ratio:.2} of its anchor, processors can pay {margin:.2}"
            )
            .unwrap();
            writeln!(
                csv,
                "fresh_share,{era},{name},{weeks},{fresh},{supply},{margin},{ratio}"
            )
            .unwrap();
        }
    }
}
