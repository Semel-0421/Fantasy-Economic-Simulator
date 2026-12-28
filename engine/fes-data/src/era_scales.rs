//! `eras.csv`: how big the world starts in each era (living-start spec 5.5) and the machines its
//! methods need (era change M3).

use crate::database::GameDatabase;
use crate::defs::EraScaleDef;
use crate::{CsvTable, DataError};
use fes_core::{GoodId, QualityGrade};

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
/// config's own sizes and needs no machines.
pub(crate) fn load(t: Option<&CsvTable>, db: &GameDatabase) -> Result<Vec<EraScaleDef>, DataError> {
    let config = &db.config;
    let Some(t) = t else {
        return Ok((1..=4u8)
            .map(|era| EraScaleDef {
                era,
                population_permille: 1000,
                income_permille: 1000,
                facility_level_cap: config.facility_max_level,
                merchants_per_level: config.merchants_per_node,
                machine: None,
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
            machine: machine(t, r, era as u8, db)?,
        });
    }
    Ok(scales)
}

/// The row's machine good and units. A row after the last era held is read, not resolved.
fn machine(
    t: &CsvTable,
    r: usize,
    era: u8,
    db: &GameDatabase,
) -> Result<Option<(GoodId, i64)>, DataError> {
    let key = t.get_string_or(r, "machine_good", "")?;
    let units = i64::from(t.get_int_or(r, "machine_units", 0)?);
    let row = r + 1;
    if units < 0 || key.is_empty() != (units == 0) {
        return Err(bad(format!(
            "{ERAS_FILE} row {row}: machine_units needs 1 or more with a machine_good, 0 without."
        )));
    }
    if key.is_empty() || era > db.last_era() {
        return Ok(None);
    }
    let good = db.try_get_good(&key, QualityGrade::Mid);
    match good.filter(|&g| era > 1 && db.good(g).era <= era) {
        Some(good) => Ok(Some((good, units))),
        None => Err(bad(format!(
            "{ERAS_FILE} row {row}: machine_good '{key}' is no good of era {era} or before; the first era needs none."
        ))),
    }
}
