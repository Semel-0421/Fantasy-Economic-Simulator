//! C# `ApplyGroupsAndBanks`.

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    const GROUP_KEYS: [&str; 4] = ["company", "guild", "state", "private"];
    for (k, key) in GROUP_KEYS.iter().enumerate() {
        c.group_start_cash[k] =
            r.long(&format!("groups.{key}.start_cash"), c.group_start_cash[k])?;
    }
    c.companies_per_nation = r.int("groups.companies_per_nation", c.companies_per_nation)?;
    apply_relocation(c, r)?;
    c.guild_fee = r.long("guild.fee", c.guild_fee)?;
    c.guild_insurance_discount = r.permille(
        "guild.insurance_discount_permille",
        c.guild_insurance_discount,
    )?;
    c.guild_license_discount =
        r.permille("guild.license_discount_permille", c.guild_license_discount)?;
    c.guild_hall_max_weight = r.long("guild.hall_max_weight", c.guild_hall_max_weight)?;
    c.guild_hall_max_size = r.long("guild.hall_max_size", c.guild_hall_max_size)?;
    c.bank_initial_reserve_share = r.permille(
        "bank.initial_reserve_permille",
        c.bank_initial_reserve_share,
    )?;
    if c.bank_initial_reserve_share.raw() < 0 {
        return Err(bad(
            "config.csv: bank.initial_reserve_permille must be >= 0.",
        ));
    }
    c.exchange_fee = r.permille("bank.exchange_fee_permille", c.exchange_fee)?;
    c.loan_interest_per_year =
        r.permille("bank.loan_interest_permille", c.loan_interest_per_year)?;
    c.loan_term_weeks = r.int("bank.loan_term_weeks", c.loan_term_weeks)?;
    if c.loan_term_weeks < 1 {
        return Err(bad("config.csv: bank.loan_term_weeks must be >= 1."));
    }
    c.loan_to_value = r.permille("bank.loan_to_value_permille", c.loan_to_value)?;
    c.loan_grace_weeks = r.int("bank.grace_weeks", c.loan_grace_weeks)?;
    c.margin_call_share = r.permille("bank.margin_call_permille", c.margin_call_share)?;
    c.margin_call_weeks = r.int("bank.margin_call_weeks", c.margin_call_weeks)?;
    if c.margin_call_share.raw() < c.loan_to_value.raw() || c.margin_call_weeks < 0 {
        return Err(bad("config.csv: bank.margin_call_permille must be >= bank.loan_to_value_permille, and bank.margin_call_weeks >= 0."));
    }
    c.auction_weeks = r.int("bank.auction_weeks", c.auction_weeks)?;
    if c.auction_weeks < 1 {
        return Err(bad("config.csv: bank.auction_weeks must be >= 1."));
    }
    c.auction_reserve_share =
        r.permille("bank.auction_reserve_permille", c.auction_reserve_share)?;
    c.auction_cut_weeks = r.int("bank.auction_cut_weeks", c.auction_cut_weeks)?;
    if c.auction_cut_weeks < 1 {
        return Err(bad("config.csv: bank.auction_cut_weeks must be >= 1."));
    }
    for (key, share) in [
        ("bank.auction_cut_permille", &mut c.auction_cut_permille),
        ("bank.auction_floor_permille", &mut c.auction_floor_permille),
    ] {
        *share = super::statistics::permille(r, key, *share)?;
    }
    Ok(())
}

fn apply_relocation(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.relocation_fixed_cost = r.long("groups.relocation.fixed_cost", c.relocation_fixed_cost)?;
    c.relocation_minimum_weeks = r.int(
        "groups.relocation.minimum_weeks",
        c.relocation_minimum_weeks,
    )?;
    for (index, limit) in c.relocation_band_max_rows.iter_mut().enumerate() {
        *limit = r.int(
            &format!("groups.relocation.band_{}_max_rows", index + 1),
            *limit,
        )?;
    }
    for (index, cap) in c.relocation_weekly_caps.iter_mut().enumerate() {
        *cap = r.long(
            &format!("groups.relocation.band_{}_weekly_cap", index + 1),
            *cap,
        )?;
    }
    let [first, second] = c.relocation_band_max_rows;
    if first < 1 || second <= first {
        return Err(bad(
            "config.csv: relocation row bands must have positive, increasing limits.",
        ));
    }
    if c.relocation_fixed_cost < 0
        || c.relocation_minimum_weeks < 0
        || c.relocation_weekly_caps.iter().any(|&cap| cap < 0)
    {
        return Err(bad(
            "config.csv: relocation cost, duration and caps must be nonnegative.",
        ));
    }
    Ok(())
}

impl SimulationConfig {
    /// Weekly source-currency value cap for both departure and cancellation return loads.
    /// A zero cap disables relocation for this fleet size.
    pub fn relocation_weekly_cap(&self, owned_rows: usize) -> i64 {
        if owned_rows == 0 {
            return 0;
        }
        let band = self
            .relocation_band_max_rows
            .partition_point(|&limit| owned_rows > limit as usize);
        self.relocation_weekly_caps[band]
    }
}
