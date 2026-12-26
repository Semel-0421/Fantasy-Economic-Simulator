//! The macro figures the statistics office has released, for the front end.
use crate::stats::aggregate::Scope;
use crate::stats::macro_accounts::published;
use crate::stats::macro_accounts::release::{gdp_lines, money_lines, Line, Unit};
use crate::stats::office::Period;
use crate::SimContext;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroView {
    pub year: i32,
    /// 0 for the year.
    pub quarter: u8,
    pub lines: Vec<MacroLineView>,
}

/// The value is a decimal string: a sum may pass what a JavaScript number holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroLineView {
    pub key: &'static str,
    pub value: String,
    /// `coins`, `permille`, `ratio_q16` or `units`.
    pub unit: &'static str,
}

/// Q16 to a whole number, halves up.
fn whole(value: i128) -> i128 {
    (value + 32_768) >> 16
}

fn line_view(line: &Line) -> MacroLineView {
    let (value, unit) = match line.unit {
        Unit::Coins => (whole(line.value), "coins"),
        Unit::Rate => (whole(line.value * 1000), "permille"),
        Unit::Ratio => (line.value, "ratio_q16"),
        Unit::Units => (line.value, "units"),
    };
    MacroLineView {
        key: line.key,
        value: value.to_string(),
        unit,
    }
}

pub fn macro_release(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroView> {
    let (year, quarter) = period.key()?;
    let figures = published(ctx, scope, period)?;
    let mut lines = gdp_lines(figures, scope);
    lines.extend(money_lines(figures));
    Some(MacroView {
        year,
        quarter,
        lines: lines.iter().map(line_view).collect(),
    })
}
