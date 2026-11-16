//! `eras.csv`: how big the world starts in each era (living-start spec 5.5).

use crate::defs::EraScaleDef;
use crate::{CsvTable, DataError, SimulationConfig};

pub const ERAS_FILE: &str = "eras.csv";

const LEVEL_COLUMNS: [&str; 5] = [
    "merchants_continent",
    "merchants_nation",
    "merchants_region",
    "merchants_city",
    "merchants_village",
];

fn bad(message: String) -> DataError {
    DataError::Format(message)
}

/// The rows of `eras.csv`: one per era, 1 to 4 in order. Without the file every era starts at the
/// config's own sizes.
pub(crate) fn load(
    t: Option<&CsvTable>,
    config: &SimulationConfig,
) -> Result<Vec<EraScaleDef>, DataError> {
    let Some(t) = t else {
        return Ok((1..=4u8)
            .map(|era| EraScaleDef {
                era,
                population_permille: 1000,
                income_permille: 1000,
                facility_level_cap: config.facility_max_level,
                merchants_per_level: config.merchants_per_node,
            })
            .collect());
    };
    if t.row_count() != 4 {
        return Err(bad(format!(
            "{ERAS_FILE}: needs one row for each of the 4 eras."
        )));
    }
    let mut scales = Vec::with_capacity(4);
    for r in 0..t.row_count() {
        let era = t.get_int(r, "era")?;
        if era != r as i32 + 1 {
            return Err(bad(format!(
                "{ERAS_FILE}: row {} must be era {}.",
                r + 1,
                r + 1
            )));
        }
        let population_permille = t.get_int(r, "population_permille")?;
        let income_permille = t.get_int(r, "income_permille")?;
        let facility_level_cap = t.get_int(r, "facility_level_cap")?;
        if population_permille <= 0 || income_permille <= 0 || facility_level_cap < 1 {
            return Err(bad(format!(
                "{ERAS_FILE}: era {era} needs positive population and income and a level cap of 1 or more."
            )));
        }
        let mut merchants_per_level = [0; 5];
        for (l, column) in LEVEL_COLUMNS.iter().enumerate() {
            merchants_per_level[l] = t.get_int(r, column)?;
            if merchants_per_level[l] < 0 {
                return Err(bad(format!("{ERAS_FILE}: era {era} {column} needs >= 0.")));
            }
        }
        scales.push(EraScaleDef {
            era: era as u8,
            population_permille,
            income_permille,
            facility_level_cap: facility_level_cap.min(config.facility_max_level),
            merchants_per_level,
        });
    }
    Ok(scales)
}
