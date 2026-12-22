//! Owner habits and state aid policy (aid redesign, stage 3; DEC-150).

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;
use fes_core::Fx;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.aid_habit_calculating =
        r.permille("aid.habit_calculating_permille", c.aid_habit_calculating)?;
    c.aid_habit_customary = r.permille("aid.habit_customary_permille", c.aid_habit_customary)?;
    c.aid_habit_frugal = r.permille("aid.habit_frugal_permille", c.aid_habit_frugal)?;
    let shares = [
        c.aid_habit_calculating,
        c.aid_habit_customary,
        c.aid_habit_frugal,
    ];
    let sum: i64 = shares.iter().map(|s| s.raw()).sum();
    // Each permille rounds to the nearest raw unit, so three may miss one by up to three.
    if shares.iter().any(|s| s.raw() < 0) || (sum - Fx::ONE_RAW).abs() > 3 {
        return Err(bad("config.csv: aid.habit_*_permille must sum to 1000."));
    }
    c.aid_subsidy_share = r.permille("aid.subsidy_share_permille", c.aid_subsidy_share)?;
    if !(Fx::ZERO..=Fx::ONE).contains(&c.aid_subsidy_share) {
        return Err(bad(
            "config.csv: aid.subsidy_share_permille must be within 0..1000.",
        ));
    }
    c.aid_policy_years = r.int("aid.policy_years", c.aid_policy_years)?;
    if c.aid_policy_years < 1 {
        return Err(bad("config.csv: aid.policy_years must be >= 1."));
    }
    c.aid_mandate_price = r.permille("aid.mandate_price_permille", c.aid_mandate_price)?;
    Ok(())
}
