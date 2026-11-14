//! Reads the stage, era and tags of a goods.csv row. A file with a `tags` column is the new format;
//! one without is the old format and keeps today's traits.
use crate::defs::{GoodStage, GoodTags};
use crate::{CsvTable, DataError};

const TAG_NAMES: [(&str, GoodTags); 9] = [
    ("consumer", GoodTags::CONSUMER),
    ("capital", GoodTags::CAPITAL),
    ("power", GoodTags::POWER),
    ("crop", GoodTags::CROP),
    ("precious", GoodTags::PRECIOUS),
    ("upgrade_part", GoodTags::UPGRADE_PART),
    ("licensed", GoodTags::LICENSED),
    ("made_to_order", GoodTags::MADE_TO_ORDER),
    ("preserved", GoodTags::PRESERVED),
];

/// The tag a name stands for, or `None` when the name is not a good tag.
pub(crate) fn tag_by_name(name: &str) -> Option<GoodTags> {
    TAG_NAMES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, tag)| *tag)
}

fn bad(message: String) -> DataError {
    DataError::Format(message)
}

/// Stage, era and tags of row `r`. `base_demand` is the row's mid-grade weekly demand.
pub(crate) fn read(
    t: &CsvTable,
    r: usize,
    base_demand: i32,
) -> Result<(GoodStage, u8, GoodTags), DataError> {
    if t.has_column("tags") {
        read_new(t, r, base_demand)
    } else {
        read_old(t, r, base_demand)
    }
}

fn read_new(
    t: &CsvTable,
    r: usize,
    base_demand: i32,
) -> Result<(GoodStage, u8, GoodTags), DataError> {
    let row = r + 1;
    for column in ["requires_license", "made_to_order"] {
        if t.has_column(column) {
            return Err(bad(format!(
                "goods.csv: column '{column}' is not allowed beside 'tags'; use the tag instead."
            )));
        }
    }
    let stage = match t.get_string(r, "stage")?.as_str() {
        "raw" => GoodStage::Raw,
        "material" => GoodStage::Material,
        "product" => GoodStage::Product,
        other => {
            return Err(bad(format!(
                "goods.csv row {row}: unknown stage '{other}'."
            )))
        }
    };
    let era_text = t.get_string(r, "era")?;
    let era = match era_text.trim().parse::<u8>() {
        Ok(e) if (1..=4).contains(&e) => e,
        _ => {
            return Err(bad(format!(
                "goods.csv row {row}: era must be 1 to 4, not '{era_text}'."
            )))
        }
    };
    let mut tags = GoodTags::default();
    for name in t.get_string(r, "tags")?.split('|') {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let Some((_, tag)) = TAG_NAMES.iter().find(|(n, _)| *n == name) else {
            return Err(bad(format!("goods.csv row {row}: unknown tag '{name}'.")));
        };
        tags = tags.with(*tag);
    }
    let consumer = tags.has(GoodTags::CONSUMER);
    if consumer != (base_demand > 0) {
        return Err(bad(if consumer {
            format!("goods.csv row {row}: tag 'consumer' needs base_demand above 0.")
        } else {
            format!("goods.csv row {row}: base_demand above 0 needs tag 'consumer'.")
        }));
    }
    Ok((stage, era, tags))
}

fn read_old(
    t: &CsvTable,
    r: usize,
    base_demand: i32,
) -> Result<(GoodStage, u8, GoodTags), DataError> {
    let row = r + 1;
    let license = t.get_int_or(r, "requires_license", 0)?;
    if license != 0 && license != 1 {
        return Err(bad(format!(
            "goods.csv row {row}: requires_license must be 0 or 1."
        )));
    }
    let mut tags = GoodTags::default();
    if license == 1 {
        tags = tags.with(GoodTags::LICENSED);
    }
    if t.get_int_or(r, "made_to_order", 0)? != 0 {
        tags = tags.with(GoodTags::MADE_TO_ORDER);
    }
    if base_demand > 0 {
        tags = tags.with(GoodTags::CONSUMER);
    }
    Ok((GoodStage::Product, 1, tags))
}
