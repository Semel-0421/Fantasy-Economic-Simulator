//! `food_groups.csv`: which preserved foods stand in for which fresh one (seasons design F1).
use crate::database::GameDatabase;
use crate::defs::GoodTags;
use crate::{CsvTable, DataError};
use fes_core::{GoodId, QualityGrade};

pub const FOOD_GROUPS_FILE: &str = "food_groups.csv";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoodGroupDef {
    pub key: String,
    /// Base-good index of the fresh good.
    pub fresh: i32,
    /// Base-good indices of the preserved goods of the loaded eras, in file order.
    pub preserved: Vec<i32>,
}

pub(crate) fn load(
    table: Option<&CsvTable>,
    db: &GameDatabase,
) -> Result<Vec<FoodGroupDef>, DataError> {
    let mut groups = Vec::new();
    let Some(t) = table else { return Ok(groups) };
    let mut members = Vec::new();
    let is_preserved = |base: i32| {
        let good = GoodId::from(base, QualityGrade::Low);
        db.good(good).traits.is_preserved
    };
    let mut keys = Vec::new();
    for r in 0..t.row_count() {
        let key = t.get_string(r, "group")?;
        if key.trim().is_empty() || keys.contains(&key) {
            let row = r + 1;
            return Err(DataError::Format(format!(
                "{FOOD_GROUPS_FILE} row {row}: the group key '{key}' is empty or used twice."
            )));
        }
        keys.push(key.clone());
        let mut member = |key: &str| member(db, &mut members, key);
        let fresh_key = t.get_string(r, "fresh")?;
        let fresh = member(&fresh_key)?;
        if fresh.is_some_and(is_preserved) {
            return Err(bad(&fresh_key, "is fresh, so it needs no tag 'preserved'"));
        }
        let mut preserved = Vec::new();
        for key in t.get_string(r, "preserved")?.split('|').map(str::trim) {
            let Some(base) = member(key)? else { continue };
            if !is_preserved(base) {
                return Err(bad(key, "needs the tag 'preserved'"));
            }
            preserved.push(base);
        }
        let Some(fresh) = fresh else { continue };
        groups.push(FoodGroupDef {
            key,
            fresh,
            preserved,
        });
    }
    Ok(groups)
}

/// The base index of a member of the loaded eras, which no other group may hold.
fn member(db: &GameDatabase, taken: &mut Vec<i32>, key: &str) -> Result<Option<i32>, DataError> {
    let Some(good) = db.good_or_later(FOOD_GROUPS_FILE, key)? else {
        return Ok(None);
    };
    let def = db.good(good);
    if !def.tags.has(GoodTags::CONSUMER) || def.traits.is_luxury || def.traits.is_semi {
        return Err(bad(key, "is no household necessity"));
    }
    let base = good.base_index();
    if taken.contains(&base) {
        return Err(bad(key, "is in a group already"));
    }
    taken.push(base);
    Ok(Some(base))
}

fn bad(good: &str, what: &str) -> DataError {
    DataError::Format(format!("{FOOD_GROUPS_FILE}: good '{good}' {what}."))
}
