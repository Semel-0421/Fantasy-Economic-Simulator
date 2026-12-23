//! C# `ApplyPricesAndCurrency`.

use super::reader::{bad, Reader};
use super::{SimulationConfig, COIN_LIMIT, PAR_LIMIT};
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.price_adjust_rate = r.permille("price.adjust_permille", c.price_adjust_rate)?;
    c.price_max_step = r.permille("price.max_step_permille", c.price_max_step)?;
    c.price_anchor_rate = r.permille("price.anchor_permille", c.price_anchor_rate)?;
    c.stock_pressure = r.permille("price.stock_pressure_permille", c.stock_pressure)?;
    c.min_price = r.int("price.min", c.min_price)?;
    c.initial_coin_supply = r.long("currency.coin_supply", c.initial_coin_supply)?;
    c.currency_k_permille = r.long("currency.k_permille", c.currency_k_permille)?;
    c.coins_per_solith = r.long("coinage.coins_per_solith", c.coins_per_solith)?;
    c.coins_per_argen = r.long("coinage.coins_per_argen", c.coins_per_argen)?;
    let pars = [c.coins_per_solith, c.coins_per_argen];
    if pars.iter().any(|par| !(1..PAR_LIMIT).contains(par)) {
        return Err(bad(
            "config.csv: coinage.coins_per_* must be >= 1 and below 2^22.",
        ));
    }
    if !(0..=COIN_LIMIT).contains(&c.initial_coin_supply) {
        return Err(bad("config.csv: currency.coin_supply must be 0..=2^50."));
    }
    c.mint_bullion_years_permille =
        r.long("mint.bullion_years_permille", c.mint_bullion_years_permille)?;
    c.currency_standard_fineness_permille = r.int(
        "currency.standard_fineness_permille",
        c.currency_standard_fineness_permille,
    )?;
    if c.currency_standard_fineness_permille < 1 {
        return Err(bad(
            "config.csv: currency.standard_fineness_permille must be >= 1.",
        ));
    }
    apply_mining(c, r)
}

/// Plan 4m: the mint's purchases, mining rights and quotas.
fn apply_mining(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.mint_preempt_permille = r.long("mint.preempt_permille", c.mint_preempt_permille)?;
    c.mint_wallet_floor_permille =
        r.long("mint.wallet_floor_permille", c.mint_wallet_floor_permille)?;
    c.mint_market_bid_permille = r.long("mint.market_bid_permille", c.mint_market_bid_permille)?;
    c.mining_right_fee_permille =
        r.long("mining.right_fee_permille", c.mining_right_fee_permille)?;
    c.mining_right_years = r.int("mining.right_years", c.mining_right_years)?;
    c.mining_quota_step_permille =
        r.long("mining.quota_step_permille", c.mining_quota_step_permille)?;
    c.mining_quota_low_permille =
        r.long("mining.quota_low_permille", c.mining_quota_low_permille)?;
    c.mining_quota_min_permille =
        r.long("mining.quota_min_permille", c.mining_quota_min_permille)?;
    let t = &mut c.treasure;
    t.melt_permille = r.long("treasure.melt_permille", t.melt_permille)?;
    t.noble_permille = r.long("treasure.noble_permille", t.noble_permille)?;
    t.crown_permille = r.long("treasure.crown_permille", t.crown_permille)?;
    t.noble_keep_weeks = r.long("treasure.noble_keep_weeks", t.noble_keep_weeks)?;
    if t.noble_keep_weeks < 0 {
        return Err(bad("config.csv: treasure.noble_keep_weeks must be >= 0."));
    }
    let shares = [
        t.melt_permille,
        t.noble_permille,
        t.crown_permille,
        c.mint_preempt_permille,
        c.mint_market_bid_permille,
        c.mining_right_fee_permille,
        c.mining_quota_step_permille,
        c.mining_quota_low_permille,
        c.mining_quota_min_permille,
    ];
    if shares.iter().any(|share| !(0..=1000).contains(share)) {
        return Err(bad(
            "config.csv: mint, mining and treasure shares must be 0..=1000 permille.",
        ));
    }
    // No upper limit: a floor above the wallet's target stops the mint's purchases.
    if c.mint_wallet_floor_permille < 0 || !(1..=1000).contains(&c.mining_right_years) {
        return Err(bad(
            "config.csv: mint.wallet_floor_permille must be >= 0, and mining.right_years 1..=1000.",
        ));
    }
    Ok(())
}
