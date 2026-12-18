use super::{DataError, Reader, SimulationConfig};

const ENABLED: &str = "statistics.fraud_enabled";
const BASE: &str = "statistics.audit_base_permille";
const GAP: &str = "statistics.audit_per_gap_permille";
const MISMATCH: &str = "statistics.mismatch_permille";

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
}
