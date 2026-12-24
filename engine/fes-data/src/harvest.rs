//! `harvest.csv`: when each seasonal raw good is harvested, by climate (seasons design C2).
use crate::database::GameDatabase;
use crate::defs::GoodStage;
use crate::{CsvTable, DataError};
use fes_core::{Climate, GoodId, QualityGrade};

pub const HARVEST_FILE: &str = "harvest.csv";
const WEEKS: i32 = 52;
/// With the harvest year's lead and its shift, a season this long still lies inside its year.
pub(crate) const LONGEST_SEASON: i32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvestDef {
    pub base_good: i32,
    pub climate: Climate,
    /// Week of the year (0 to 51) in the northern hemisphere.
    pub start_week: i32,
    pub length_weeks: i32,
}

/// The rows of every good of the loaded eras. No file: no good has a season.
pub(crate) fn load(
    table: Option<&CsvTable>,
    db: &GameDatabase,
) -> Result<Vec<HarvestDef>, DataError> {
    let mut rows: Vec<HarvestDef> = Vec::new();
    let Some(t) = table else { return Ok(rows) };
    let bad = |good: &str, what: &str| {
        DataError::Format(format!("{HARVEST_FILE}: good '{good}' {what}."))
    };
    for r in 0..t.row_count() {
        let key = t.get_string(r, "good")?;
        let Some(good) = db.good_or_later(HARVEST_FILE, &key)? else {
            continue;
        };
        if db.good(good).stage != GoodStage::Raw {
            return Err(bad(&key, "is no raw good"));
        }
        let row = HarvestDef {
            base_good: good.base_index(),
            climate: t.get_enum(r, "climate")?,
            start_week: t.get_int(r, "start_week")?,
            length_weeks: t.get_int(r, "length_weeks")?,
        };
        if !(0..WEEKS).contains(&row.start_week) {
            return Err(bad(&key, "needs a start_week of 0 to 51"));
        }
        if !(1..=LONGEST_SEASON).contains(&row.length_weeks) {
            return Err(bad(&key, "needs a length_weeks of 1 to 40"));
        }
        if rows
            .iter()
            .any(|h| h.base_good == row.base_good && h.climate == row.climate)
        {
            return Err(bad(&key, "has a climate twice"));
        }
        rows.push(row);
    }
    for row in &rows {
        let climates = rows.iter().filter(|h| h.base_good == row.base_good);
        if climates.count() != Climate::COUNT {
            let good = GoodId::from(row.base_good, QualityGrade::Low);
            return Err(bad(&db.good(good).base_key, "needs a row for each climate"));
        }
    }
    Ok(rows)
}
