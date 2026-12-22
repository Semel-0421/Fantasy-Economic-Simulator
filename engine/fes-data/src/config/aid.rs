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
    // Whole permille, so that a price of exactly this share is compared exactly (not above).
    c.aid_mandate_price_permille =
        r.int("aid.mandate_price_permille", c.aid_mandate_price_permille)?;
    if c.aid_mandate_price_permille < 1 {
        return Err(bad("config.csv: aid.mandate_price_permille must be >= 1."));
    }
    Ok(())
}

/// Default aid values stay out of the data hash, so worlds saved before owner habits still load.
pub(super) fn omit_defaults(c: &mut SimulationConfig) {
    let p = Fx::from_permille;
    for (key, is_default) in [
        (
            "aid.habit_calculating_permille",
            c.aid_habit_calculating == p(500),
        ),
        (
            "aid.habit_customary_permille",
            c.aid_habit_customary == p(300),
        ),
        ("aid.habit_frugal_permille", c.aid_habit_frugal == p(200)),
        ("aid.subsidy_share_permille", c.aid_subsidy_share == p(500)),
        ("aid.policy_years", c.aid_policy_years == 3),
        (
            "aid.mandate_price_permille",
            c.aid_mandate_price_permille == 1200,
        ),
    ] {
        if is_default {
            c.effective.remove(key);
        }
    }
}
