//! How long standing takes to reach a privilege, and what gifts cost (spec 5.14 F15).
//!
//! Each year `standing = (standing + gain) × keep` (seasons spec P2), so a steady gain rests
//! at `gain × keep ÷ (1 − keep)`.

use std::fmt::Write as _;

/// Numbers of the seasons spec that the data files do not hold yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandingDesign {
    /// Share of standing kept each year (P2).
    pub keep: f64,
    /// Coins of gift for one point (P3).
    pub gift_coins: f64,
    /// Coins of tax paid for one point (P2).
    pub tax_coins: f64,
    /// Jobs kept for one point (P2).
    pub jobs: f64,
}

/// Thresholds of the first privileges (P5).
pub const PRIVILEGES: [(&str, f64); 5] = [
    ("tax relief", 300.0),
    ("guild favour", 300.0),
    ("corvee grant", 400.0),
    ("royal favour", 500.0),
    ("trade priority", 600.0),
];

impl StandingDesign {
    pub fn placeholders() -> Self {
        Self {
            keep: 0.9,
            gift_coins: 50.0,
            tax_coins: 100.0,
            jobs: 10.0,
        }
    }

    /// Where a steady yearly gain settles.
    pub fn resting(&self, gain: f64) -> f64 {
        gain * self.keep / (1.0 - self.keep)
    }

    /// The yearly gain that just holds a threshold.
    pub fn gain_needed(&self, threshold: f64) -> f64 {
        threshold * (1.0 - self.keep) / self.keep
    }

    /// Years from zero to the threshold at a steady gain; `None` when it is never reached.
    pub fn years_to(&self, threshold: f64, gain: f64) -> Option<u32> {
        if self.resting(gain) < threshold {
            return None;
        }
        let mut standing = 0.0;
        let mut years = 0;
        while standing < threshold {
            standing = (standing + gain) * self.keep;
            years += 1;
        }
        Some(years)
    }

    /// Coins of gifts a year that hold a threshold on top of a contribution gain.
    pub fn yearly_gift(&self, threshold: f64, gain: f64) -> f64 {
        (self.gain_needed(threshold) - gain).max(0.0) * self.gift_coins
    }
}

/// Appends the table to the report and its rows to the CSV.
pub fn report(text: &mut String, csv: &mut String) {
    let d = StandingDesign::placeholders();
    writeln!(
        text,
        "one point: {:.0} coins of tax, {:.0} jobs kept a year, or {:.0} coins of gift; {:.0}% kept each year",
        d.tax_coins,
        d.jobs,
        d.gift_coins,
        d.keep * 100.0
    )
    .unwrap();
    for (name, threshold) in PRIVILEGES {
        let need = d.gain_needed(threshold);
        let years = |gain: f64| {
            d.years_to(threshold, gain)
                .map_or("never".to_string(), |y| format!("{y} years"))
        };
        writeln!(
            text,
            "{name} ({threshold:.0}): holds at a gain of {need:.1} a year = {:.0} coins of tax or {:.0} jobs or {:.0} coins of gifts; from zero at gain 50: {}, at 100: {}, at 200: {}",
            need * d.tax_coins,
            need * d.jobs,
            need * d.gift_coins,
            years(50.0),
            years(100.0),
            years(200.0),
        )
        .unwrap();
        writeln!(
            csv,
            "standing,,{name},,{threshold},{need},{},",
            need * d.gift_coins
        )
        .unwrap();
    }
}
