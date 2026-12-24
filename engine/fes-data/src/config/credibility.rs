//! Plan 4c: coin credibility, fiscal credit, the standard coin and national custody.

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.credibility;
    k.rise_permille = r.long("credibility.rise_permille", k.rise_permille)?;
    k.fall_permille = r.long("credibility.fall_permille", k.fall_permille)?;
    k.bonus_step_permille = r.long("credibility.bonus_step_permille", k.bonus_step_permille)?;
    k.bond_spread_permille = r.long("credibility.bond_spread_permille", k.bond_spread_permille)?;
    k.debase_fall_permille = r.long("credibility.debase_fall_permille", k.debase_fall_permille)?;
    k.coin_floor_permille = r.long("credibility.coin_floor_permille", k.coin_floor_permille)?;
    k.standard_min_share_permille = r.long(
        "coinage.standard_min_share_permille",
        k.standard_min_share_permille,
    )?;
    k.standard_margin_permille = r.long(
        "coinage.standard_margin_permille",
        k.standard_margin_permille,
    )?;
    k.custody_full_yield_permille =
        r.long("custody.full_yield_permille", k.custody_full_yield_permille)?;
    k.custody_flight_permille = r.long("custody.flight_permille", k.custody_flight_permille)?;
    k.custody_spread_relief_permille = r.long(
        "custody.spread_relief_permille",
        k.custody_spread_relief_permille,
    )?;
    let shares = [
        k.rise_permille,
        k.fall_permille,
        k.bonus_step_permille,
        k.bond_spread_permille,
        k.debase_fall_permille,
        k.standard_min_share_permille,
        k.standard_margin_permille,
    ];
    if shares.iter().any(|share| !(0..=1000).contains(share)) {
        return Err(bad(
            "config.csv: credibility and standard coin shares must be 0..=1000 permille.",
        ));
    }
    // Trust is never under the floor, so the floor keeps the rates' division off 0 (S3b).
    if !(1..=1000).contains(&k.coin_floor_permille) {
        return Err(bad(
            "config.csv: credibility.coin_floor_permille must be 1..=1000.",
        ));
    }
    if k.custody_full_yield_permille < 1
        || !(1..=1000).contains(&k.custody_flight_permille)
        || !(0..=1000).contains(&k.custody_spread_relief_permille)
    {
        return Err(bad("config.csv: custody.full_yield_permille must be >= 1, custody.flight_permille 1..=1000 and custody.spread_relief_permille 0..=1000."));
    }
    emergency(c, r)?;
    debasement(c, r)?;
    hoard(c, r)?;
    recoin(c, r)
}

fn emergency(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.emergency;
    k.chance_permille = r.int("emergency.chance_permille", k.chance_permille)?;
    k.years = r.int("emergency.years", k.years)?;
    k.cost_permille = r.long("emergency.cost_permille", k.cost_permille)?;
    k.bullion_sale_permille = r.long("emergency.bullion_sale_permille", k.bullion_sale_permille)?;
    if !(0..=1000).contains(&k.chance_permille)
        || !(1..=100).contains(&k.years)
        || !(0..=1000).contains(&k.cost_permille)
        || !(0..=1000).contains(&k.bullion_sale_permille)
    {
        return Err(bad("config.csv: emergency.years must be 1..=100; emergency.chance_permille, emergency.cost_permille and emergency.bullion_sale_permille 0..=1000."));
    }
    Ok(())
}

fn debasement(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.debasement;
    k.step_permille = r.int("coinage.debase_step_permille", k.step_permille)?;
    k.min_fineness_permille = r.int("coinage.min_fineness_permille", k.min_fineness_permille)?;
    k.deficit_years = r.int("coinage.debase_deficit_years", k.deficit_years)?;
    k.emergency_debt_permille = r.long(
        "coinage.debase_emergency_debt_permille",
        k.emergency_debt_permille,
    )?;
    k.deep_deficit_permille = r.long("coinage.deep_deficit_permille", k.deep_deficit_permille)?;
    k.remint_first_permille = r.long("coinage.remint_first_permille", k.remint_first_permille)?;
    k.remint_share_permille = r.long("coinage.remint_share_permille", k.remint_share_permille)?;
    let shares = [
        k.emergency_debt_permille,
        k.deep_deficit_permille,
        k.remint_first_permille,
        k.remint_share_permille,
    ];
    if shares.iter().any(|share| !(0..=1000).contains(share)) {
        return Err(bad("config.csv: coinage.debase_emergency_debt_permille, coinage.deep_deficit_permille, coinage.remint_first_permille and coinage.remint_share_permille must be 0..=1000."));
    }
    if !(1..=1000).contains(&k.step_permille)
        || !(1..=1000).contains(&k.min_fineness_permille)
        || k.deficit_years < 1
    {
        return Err(bad("config.csv: coinage.debase_step_permille and coinage.min_fineness_permille must be 1..=1000 and coinage.debase_deficit_years >= 1."));
    }
    Ok(())
}

fn recoin(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.recoin;
    k.sound_years = r.int("recoin.sound_years", k.sound_years)?;
    k.min_cover_permille = r.long("recoin.min_cover_permille", k.min_cover_permille)?;
    k.restored_permille = r.long("recoin.restored_permille", k.restored_permille)?;
    let shares = [k.min_cover_permille, k.restored_permille];
    if k.sound_years < 0 || shares.iter().any(|share| !(0..=1000).contains(share)) {
        return Err(bad("config.csv: recoin.sound_years must be >= 0; recoin.min_cover_permille and recoin.restored_permille 0..=1000."));
    }
    Ok(())
}

fn hoard(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.hoard;
    k.household_permille = r.long("hoard.household_permille", k.household_permille)?;
    k.release_years = r.int("hoard.release_years", k.release_years)?;
    k.fee_permille = r.long("hoard.fee_permille", k.fee_permille)?;
    k.bank_share_permille = r.long("hoard.bank_share_permille", k.bank_share_permille)?;
    k.risk_permille = r.long("hoard.risk_permille", k.risk_permille)?;
    k.risk_debt_permille = r.long("hoard.risk_debt_permille", k.risk_debt_permille)?;
    let shares = [
        k.household_permille,
        k.fee_permille,
        k.bank_share_permille,
        k.risk_permille,
        k.risk_debt_permille,
    ];
    if shares.iter().any(|share| !(0..=1000).contains(share))
        || !(1..=100).contains(&k.release_years)
    {
        return Err(bad("config.csv: hoard.release_years must be 1..=100; hoard.household_permille, hoard.fee_permille, hoard.bank_share_permille, hoard.risk_permille and hoard.risk_debt_permille 0..=1000."));
    }
    Ok(())
}
