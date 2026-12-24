//! Merchant exits: partnerships, working capital, bankruptcy that completes, loans that end.
//! Every value is [Draft] until the balancing pass.

use super::reader::Reader;
use super::SimulationConfig;
use crate::DataError;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MerchantExits {
    /// The company's part of a row's profit, in permille.
    pub profit_share_trading: i64,
    pub profit_share_carrier: i64,
    /// Weeks of upkeep in working cash above the reserve.
    pub trade_weeks_trading: i32,
    pub trade_weeks_carrier: i32,
    /// Highest company capital in a row, in working cash.
    pub capital_ceiling: i64,
    /// The loss that dismisses, in working cash.
    pub loss_limit: i64,
    /// Weeks of wages a company keeps before it pays out.
    pub partner_reserve_weeks: i32,
    pub stall_weeks: i32,
    pub idle_weeks: i32,
    /// Overdue weeks after which a loan or a recourse bill ends its debtor.
    pub loan_default_weeks: i32,
    pub bill_default_weeks: i32,
    /// Longest wait for custody and for a held arrival.
    pub exit_wait_weeks: i32,
    /// Least weeks from one bankruptcy to the restart after the next.
    pub restart_wait_weeks: i32,
    /// Weeks without new credit after a write-off.
    pub loan_wait_weeks: i32,
}

impl MerchantExits {
    pub(super) const DEFAULT: Self = Self {
        profit_share_trading: 500,
        profit_share_carrier: 500,
        trade_weeks_trading: 8,
        trade_weeks_carrier: 8,
        capital_ceiling: 5,
        loss_limit: 3,
        partner_reserve_weeks: 13,
        stall_weeks: 13,
        idle_weeks: 26,
        loan_default_weeks: 26,
        bill_default_weeks: 13,
        exit_wait_weeks: 13,
        restart_wait_weeks: 52,
        loan_wait_weeks: 52,
    };

    pub fn trade_weeks(&self, carrier: bool) -> i32 {
        if carrier {
            self.trade_weeks_carrier
        } else {
            self.trade_weeks_trading
        }
    }

    /// The company's part of a row's profit, in permille.
    pub fn profit_share(&self, carrier: bool) -> i64 {
        if carrier {
            self.profit_share_carrier
        } else {
            self.profit_share_trading
        }
    }
}

/// Runs after `bank.grace_weeks` is read: a loan's end must come after its seizure.
pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.merchant_exits;
    for (key, field) in [
        (
            "merchants.profit_share_trading_permille",
            &mut k.profit_share_trading,
        ),
        (
            "merchants.profit_share_carrier_permille",
            &mut k.profit_share_carrier,
        ),
    ] {
        *field = kept(r, key, *field)?;
        if !(0..=1000).contains(field) {
            return Err(DataError::Format(format!(
                "config.csv: {key} must be 0..=1000."
            )));
        }
    }
    for (key, field) in [
        ("merchants.capital_ceiling", &mut k.capital_ceiling),
        ("merchants.loss_limit", &mut k.loss_limit),
    ] {
        *field = kept(r, key, *field)?;
        at_least(key, *field, 1)?;
    }
    for (key, field, least) in [
        (
            "merchants.trade_weeks_trading",
            &mut k.trade_weeks_trading,
            1,
        ),
        (
            "merchants.trade_weeks_carrier",
            &mut k.trade_weeks_carrier,
            1,
        ),
        (
            "merchants.partner_reserve_weeks",
            &mut k.partner_reserve_weeks,
            0,
        ),
        ("merchants.stall_weeks", &mut k.stall_weeks, 1),
        ("merchants.idle_weeks", &mut k.idle_weeks, 1),
        ("merchants.loan_default_weeks", &mut k.loan_default_weeks, 1),
        ("merchants.bill_default_weeks", &mut k.bill_default_weeks, 1),
        ("merchants.exit_wait_weeks", &mut k.exit_wait_weeks, 1),
        ("merchants.restart_wait_weeks", &mut k.restart_wait_weeks, 0),
        ("merchants.loan_wait_weeks", &mut k.loan_wait_weeks, 0),
    ] {
        let default = *field;
        *field = r.int(key, default)?;
        r.forget_default(key, *field == default);
        at_least(key, i64::from(*field), least)?;
    }
    if k.loan_default_weeks <= c.loan_grace_weeks {
        return Err(DataError::Format(
            "config.csv: merchants.loan_default_weeks must be above bank.grace_weeks.".into(),
        ));
    }
    Ok(())
}

/// A key at its default stays out of the data hash.
fn kept(r: &mut Reader, key: &str, default: i64) -> Result<i64, DataError> {
    let value = r.long(key, default)?;
    r.forget_default(key, value == default);
    Ok(value)
}

fn at_least(key: &str, value: i64, least: i64) -> Result<(), DataError> {
    if value < least {
        return Err(DataError::Format(format!(
            "config.csv: {key} must be >= {least}."
        )));
    }
    Ok(())
}
