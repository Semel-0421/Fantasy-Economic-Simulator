//! Data for the four prehistory effects (living-start spec 5.3).
use crate::{CsvTable, DataError};

pub const HISTORY_EVENTS_FILE: &str = "history_events.csv";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HistoryKind {
    CropFailure,
    WorkedOutMine,
    NewRoad,
    Boom,
}
impl HistoryKind {
    pub const ALL: [Self; 4] = [
        Self::CropFailure,
        Self::WorkedOutMine,
        Self::NewRoad,
        Self::Boom,
    ];
    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.get(byte as usize).copied()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryEffectDef {
    pub kind: HistoryKind,
    /// Crop yield, or both road cost and travel time, in thousandths.
    pub multiplier_permille: i32,
    pub duration_weeks: i32,
    pub facilities_min: i32,
    pub facilities_max: i32,
}
pub(crate) fn load(table: Option<&CsvTable>) -> Result<Vec<HistoryEffectDef>, DataError> {
    let Some(t) = table else {
        // Older/small data sources need no new file.
        return load(Some(&CsvTable::parse(HISTORY_EVENTS_FILE, "kind,multiplier_permille,duration_weeks,facilities_min,facilities_max\nCropFailure,400,26,0,0\nWorkedOutMine,0,0,0,0\nNewRoad,500,0,0,0\nBoom,0,0,2,3\n")?));
    };
    let bad = || {
        DataError::Format(format!(
            "{HISTORY_EVENTS_FILE}: needs each kind once and valid effect numbers."
        ))
    };
    let mut out = Vec::new();
    for row in 0..t.row_count() {
        let kind = match t.get_string(row, "kind")?.as_str() {
            "CropFailure" => HistoryKind::CropFailure,
            "WorkedOutMine" => HistoryKind::WorkedOutMine,
            "NewRoad" => HistoryKind::NewRoad,
            "Boom" => HistoryKind::Boom,
            _ => return Err(bad()),
        };
        if out.iter().any(|d: &HistoryEffectDef| d.kind == kind) {
            return Err(bad());
        }
        let d = HistoryEffectDef {
            kind,
            multiplier_permille: t.get_int(row, "multiplier_permille")?,
            duration_weeks: t.get_int(row, "duration_weeks")?,
            facilities_min: t.get_int(row, "facilities_min")?,
            facilities_max: t.get_int(row, "facilities_max")?,
        };
        let valid = match kind {
            HistoryKind::CropFailure => {
                (1..1000).contains(&d.multiplier_permille) && d.duration_weeks > 0
            }
            HistoryKind::NewRoad => (1..1000).contains(&d.multiplier_permille),
            HistoryKind::Boom => {
                d.facilities_min >= 2
                    && d.facilities_max >= d.facilities_min
                    && d.facilities_max <= 3
            }
            HistoryKind::WorkedOutMine => true,
        };
        if !valid {
            return Err(bad());
        }
        out.push(d);
    }
    if out.len() != 4 {
        return Err(bad());
    }
    out.sort_by_key(|d| d.kind as u8);
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_and_duplicate_effects() {
        let valid = "kind,multiplier_permille,duration_weeks,facilities_min,facilities_max\nCropFailure,400,26,0,0\nWorkedOutMine,0,0,0,0\nNewRoad,500,0,0,0\nBoom,0,0,2,3\n";
        assert_eq!(
            load(Some(&CsvTable::parse(HISTORY_EVENTS_FILE, valid).unwrap()))
                .unwrap()
                .len(),
            4
        );
        for (before, after) in [
            ("CropFailure,400,26", "CropFailure,400,0"),
            ("NewRoad,500", "NewRoad,1000"),
            ("Boom,0,0,2,3", "Boom,0,0,2,4"),
            ("WorkedOutMine", "Typo"),
            ("NewRoad,500,0,0,0", "WorkedOutMine,0,0,0,0"),
        ] {
            let invalid = valid.replace(before, after);
            assert!(
                load(Some(
                    &CsvTable::parse(HISTORY_EVENTS_FILE, &invalid).unwrap()
                ))
                .is_err(),
                "accepted {after}"
            );
        }
        assert_eq!(load(None).unwrap().len(), 4);
    }
}
