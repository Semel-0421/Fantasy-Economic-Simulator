use std::collections::BTreeMap;

use fes_core::enums::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::{RecipeDef, RecipeLine};

use crate::ForecastError;

pub struct Activity {
    pub key: String,
    pub inputs: Vec<(usize, f64)>,
    pub outputs: Vec<(usize, f64)>,
    pub upkeep: f64,
}

pub struct Technology {
    pub goods: Vec<String>,
    pub base_price: Vec<f64>,
    pub activities: Vec<Activity>,
}

pub struct Coefficients {
    /// Input good by row and output good by column.
    pub a: Vec<Vec<f64>>,
    pub upkeep: Vec<f64>,
    pub chosen: Vec<Option<usize>>,
    pub left_out: Vec<usize>,
}

impl Technology {
    pub fn from_database(db: &GameDatabase, with_aid: bool) -> Result<Self, ForecastError> {
        let (goods, base_price) = db
            .goods
            .iter()
            .filter(|good| good.grade() == QualityGrade::Mid)
            .map(|good| (good.base_key.clone(), f64::from(good.base_price)))
            .unzip();

        let mut upkeep_by_recipe = BTreeMap::new();
        for facility in &db.facilities {
            let upkeep = db.config.facility_upkeep[facility.tier as usize];
            upkeep_by_recipe
                .entry(facility.recipe)
                .and_modify(|current: &mut i64| *current = (*current).min(upkeep))
                .or_insert(upkeep);
        }
        let activities = upkeep_by_recipe
            .into_iter()
            .map(|(recipe, upkeep)| activity(&db.recipes[recipe], upkeep as f64, with_aid))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            goods,
            base_price,
            activities,
        })
    }

    pub fn coefficients(&self) -> Coefficients {
        let n = self.goods.len();
        let mut selected = vec![None; n];
        for (index, activity) in self.activities.iter().enumerate() {
            self.consider_activity(&mut selected, index, activity);
        }

        let mut a = vec![vec![0.0; n]; n];
        let mut upkeep = vec![0.0; n];
        let mut chosen = vec![None; n];
        let mut used = vec![false; self.activities.len()];
        for (good, selection) in selected.into_iter().enumerate() {
            let Some((index, per_unit, _)) = selection else {
                continue;
            };
            let activity = &self.activities[index];
            for &(input, quantity) in &activity.inputs {
                a[input][good] += quantity * per_unit;
            }
            upkeep[good] = activity.upkeep * per_unit;
            chosen[good] = Some(index);
            used[index] = true;
        }
        let left_out = used
            .iter()
            .enumerate()
            .filter_map(|(index, &used)| (!used).then_some(index))
            .collect();
        Coefficients {
            a,
            upkeep,
            chosen,
            left_out,
        }
    }

    fn consider_activity(
        &self,
        selected: &mut [Option<(usize, f64, f64)>],
        index: usize,
        activity: &Activity,
    ) {
        let total_value = self.value(&activity.outputs);
        if total_value == 0.0 {
            return;
        }
        let input_cost = self.value(&activity.inputs);
        for &(good, _) in &activity.outputs {
            let per_unit = self.base_price[good] / total_value;
            let cost = input_cost * per_unit;
            let best_cost = selected[good].map_or(f64::INFINITY, |(_, _, cost)| cost);
            if cost < best_cost {
                selected[good] = Some((index, per_unit, cost));
            }
        }
    }

    fn value(&self, lines: &[(usize, f64)]) -> f64 {
        lines
            .iter()
            .map(|&(good, quantity)| quantity * self.base_price[good])
            .sum()
    }
}

fn activity(recipe: &RecipeDef, upkeep: f64, with_aid: bool) -> Result<Activity, ForecastError> {
    let outputs = collapse(&recipe.outputs);
    if outputs.is_empty() {
        return Err(ForecastError::ZeroOutput(recipe.key.clone()));
    }
    let aids = if with_aid {
        recipe.aids.as_slice()
    } else {
        &[]
    };
    Ok(Activity {
        key: recipe.key.clone(),
        inputs: collapse(recipe.inputs.iter().chain(aids)),
        outputs,
        upkeep,
    })
}

fn collapse<'a>(lines: impl IntoIterator<Item = &'a RecipeLine>) -> Vec<(usize, f64)> {
    let mut quantities = BTreeMap::new();
    for line in lines {
        if line.quantity != 0 {
            *quantities
                .entry(line.good.base_index() as usize)
                .or_default() += f64::from(line.quantity);
        }
    }
    quantities.into_iter().collect()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_output_is_an_error_naming_the_recipe() {
        let recipe = RecipeDef {
            index: 0,
            key: "empty_bakery".into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            aids: Vec::new(),
        };
        assert!(matches!(
            activity(&recipe, 0.0, false),
            Err(ForecastError::ZeroOutput(key)) if key == recipe.key
        ));
    }
}
