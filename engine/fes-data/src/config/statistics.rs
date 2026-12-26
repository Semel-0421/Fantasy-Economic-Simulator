use super::{DataError, Reader, SimulationConfig};
use fes_core::Fx;

const ENABLED: &str = "statistics.fraud_enabled";
const BASE: &str = "statistics.audit_base_permille";
const GAP: &str = "statistics.audit_per_gap_permille";
const MISMATCH: &str = "statistics.mismatch_permille";
/// [Draft] The weight of the old value in the office's exponential means, per week, quarter and
/// year (half-lives of 13 weeks, 4 quarters and 3 years).
const MEMORY: [(&str, i32); 3] = [
    ("statistics.memory_week_permille", 948),
    ("statistics.memory_quarter_permille", 841),
    ("statistics.memory_year_permille", 794),
];

fn memory(reader: &mut Reader, (key, default): (&str, i32)) -> Result<Fx, DataError> {
    let value = reader.int(key, default)?;
    if (1..=999).contains(&value) {
        Ok(Fx::from_permille(i64::from(value)))
    } else {
        Err(DataError::Format(format!(
            "config.csv: {key} must be between 1 and 999."
        )))
    }
}

pub(super) fn permille(reader: &mut Reader, key: &str, default: i32) -> Result<i32, DataError> {
    let value = reader.int(key, default)?;
    if (0..=1000).contains(&value) {
        Ok(value)
    } else {
        Err(DataError::Format(format!(
            "config.csv: {key} must be between 0 and 1000."
        )))
    }
}

pub(super) fn read(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.statistics_fraud_enabled = r.flag(ENABLED, false)?;
    c.statistics_audit_base_permille = permille(r, BASE, 10)?;
    c.statistics_audit_per_gap_permille = permille(r, GAP, 100)?;
    c.statistics_mismatch_permille = permille(r, MISMATCH, 0)?;
    if c.statistics_mismatch_permille != 0 {
        return Err(DataError::Format(format!(
            "config.csv: {MISMATCH} requires regional GDP valuation; only 0 is currently supported."
        )));
    }
    c.statistics_memory_week = memory(r, MEMORY[0])?;
    c.statistics_memory_quarter = memory(r, MEMORY[1])?;
    c.statistics_memory_year = memory(r, MEMORY[2])?;
    Ok(())
}

pub(super) fn omit_defaults(c: &mut SimulationConfig) {
    for (key, is_default) in [
        (ENABLED, !c.statistics_fraud_enabled),
        (BASE, c.statistics_audit_base_permille == 10),
        (GAP, c.statistics_audit_per_gap_permille == 100),
        (MISMATCH, c.statistics_mismatch_permille == 0),
    ] {
        if is_default {
            c.effective.remove(key);
        }
    }
    let memory = [
        c.statistics_memory_week,
        c.statistics_memory_quarter,
        c.statistics_memory_year,
    ];
    for ((key, default), value) in MEMORY.into_iter().zip(memory) {
        if value == Fx::from_permille(i64::from(default)) {
            c.effective.remove(key);
        }
    }
}
