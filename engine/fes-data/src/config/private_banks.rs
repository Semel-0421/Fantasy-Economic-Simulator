//! The private banks, the post and the share counts (Plan 4a).

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;
use std::ops::RangeInclusive;

const PERMILLE: RangeInclusive<i32> = 0..=1000;
const COUNT: RangeInclusive<i32> = 0..=i32::MAX;
const POSITIVE: RangeInclusive<i32> = 1..=i32::MAX;

fn within(
    r: &mut Reader,
    key: &str,
    field: &mut i32,
    range: RangeInclusive<i32>,
) -> Result<(), DataError> {
    *field = r.int(key, *field)?;
    if range.contains(field) {
        return Ok(());
    }
    Err(bad(&format!(
        "config.csv: {key} must be in {}..={}.",
        range.start(),
        range.end()
    )))
}

fn permilles(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let range = PERMILLE;
    for (key, field) in [
        (
            "bank.private_start_capital_permille",
            &mut c.bank_private_start_capital_permille,
        ),
        (
            "bank.min_capital_permille",
            &mut c.bank_min_capital_permille,
        ),
        (
            "bank.term_margin_permille",
            &mut c.bank_term_margin_permille,
        ),
        (
            "bank.policy_loan_share_permille",
            &mut c.bank_policy_loan_share_permille,
        ),
        (
            "bank.invest_share_permille",
            &mut c.bank_invest_share_permille,
        ),
        (
            "bank.liquidity_floor_permille",
            &mut c.bank_liquidity_floor_permille,
        ),
        ("bank.fund_fee_permille", &mut c.bank_fund_fee_permille),
        ("bank.dividend_permille", &mut c.bank_dividend_permille),
        ("bank.buyback_permille", &mut c.bank_buyback_permille),
        (
            "bills.guarantee_fee_min_permille",
            &mut c.bills_guarantee_fee_min_permille,
        ),
        (
            "bills.guarantee_fee_max_permille",
            &mut c.bills_guarantee_fee_max_permille,
        ),
        ("share.buyback_permille", &mut c.share_buyback_permille),
        ("post.order_fee_permille", &mut c.post_order_fee_permille),
    ] {
        within(r, key, field, range.clone())?;
    }
    Ok(())
}

fn counts(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let range = COUNT;
    for (key, field) in [
        (
            "bank.buyback_above_permille",
            &mut c.bank_buyback_above_permille,
        ),
        (
            "bills.guarantee_required_face",
            &mut c.bills_guarantee_required_face,
        ),
        (
            "share.buyback_cash_permille",
            &mut c.share_buyback_cash_permille,
        ),
        (
            "post.postage_per_1000_people",
            &mut c.post_postage_per_1000_people,
        ),
        ("post.postage_per_unit", &mut c.post_postage_per_unit),
    ] {
        within(r, key, field, range.clone())?;
    }
    let range = POSITIVE;
    for (key, field) in [
        ("bank.shares", &mut c.bank_shares),
        ("bank.resolution_weeks", &mut c.bank_resolution_weeks),
    ] {
        within(r, key, field, range.clone())?;
    }
    Ok(())
}

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    permilles(c, r)?;
    counts(c, r)?;
    within(
        r,
        "bank.term_safety_weeks",
        &mut c.bank_term_safety_weeks,
        -1..=i32::MAX,
    )?;
    within(
        r,
        "share.regroup_ratio",
        &mut c.share_regroup_ratio,
        2..=i32::MAX,
    )?;
    if c.bills_guarantee_fee_min_permille > c.bills_guarantee_fee_max_permille {
        return Err(bad("config.csv: bills.guarantee_fee_min_permille must not be above bills.guarantee_fee_max_permille."));
    }
    c.bank_term_weeks = r.ints("bank.term_weeks", &c.bank_term_weeks)?;
    let rising = c.bank_term_weeks.windows(2).all(|w| w[0] < w[1]);
    if !rising || c.bank_term_weeks.first().is_none_or(|&weeks| weeks < 1) {
        return Err(bad(
            "config.csv: bank.term_weeks must be positive and rising.",
        ));
    }
    Ok(())
}
