//! A nation's fiscal state (Plan 4c package C1b; section `economy.fiscal`, version 1): expected
//! tax receipts, the debt service fund, the crown purse and the figures published each year.
//! The formulas are in `fiscal_math`.
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// A nation's fiscal figures as fixed at a year's close (spec A10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FiscalYear {
    /// The year the figures were fixed for; −1 before the first publication.
    pub year: i32,
    /// `E` (A1).
    pub expected: i64,
    /// Tax received in the year just ended (the first 13 weeks at the first publication).
    pub receipts: i64,
    /// Arrears and the service of the coming 52 weeks.
    pub service_due: i64,
    pub pledge_cap: i64,
    pub fund: i64,
    /// Permille; `None` without debt.
    pub tax_cover: Option<i64>,
    pub room: i64,
    /// Permille.
    pub debt_ratio: i64,
    pub arrears: i64,
    pub weeks_behind: i32,
    pub paid_from_fund: i64,
    pub paid_from_excess: i64,
    pub paid_under_target: i64,
    pub crown_received: i64,
    pub crown_granted: i64,
    pub crown_spent: i64,
}

/// Per nation index. Whole coins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fiscal {
    /// Balance of `Account::DebtFund`.
    pub fund: Vec<i64>,
    /// Balance of `Account::CrownPurse`.
    pub crown: Vec<i64>,
    /// `E` (A1).
    pub expected: Vec<i64>,
    /// Net tax of the running year; may be negative within a year.
    pub receipts_year: Vec<i64>,
    /// `R` of the year just ended.
    pub last_receipts: Vec<i64>,
    /// Unpledged net tax carried (`fiscal_math::pledge_part`).
    pub pending: Vec<i64>,
    /// Permille remainder of the pledge carried, 0..=999.
    pub remainder: Vec<i64>,
    /// Σ interest + overdue of the nation's rows after the last service.
    pub arrears: Vec<i64>,
    /// This year's service by source, and the crown purse's flows, for the view.
    pub paid_from_fund: Vec<i64>,
    pub paid_from_excess: Vec<i64>,
    pub paid_under_target: Vec<i64>,
    pub crown_received: Vec<i64>,
    pub crown_granted: Vec<i64>,
    pub crown_spent: Vec<i64>,
    /// One per nation, fixed at the year's close.
    pub published: Vec<FiscalYear>,
}

/// The `i64` fields of `FiscalYear` in struct order, `tax_cover` as −1 for `None`.
const PUBLISHED_I64: usize = 14;

impl FiscalYear {
    fn i64_fields(&self) -> [i64; PUBLISHED_I64] {
        [
            self.expected,
            self.receipts,
            self.service_due,
            self.pledge_cap,
            self.fund,
            self.tax_cover.unwrap_or(-1),
            self.room,
            self.debt_ratio,
            self.arrears,
            self.paid_from_fund,
            self.paid_from_excess,
            self.paid_under_target,
            self.crown_received,
            self.crown_granted,
        ]
    }

    fn valid(&self) -> bool {
        let rest = [
            self.expected,
            self.service_due,
            self.pledge_cap,
            self.fund,
            self.room,
            self.arrears,
            self.paid_from_fund,
            self.paid_from_excess,
            self.paid_under_target,
            self.crown_received,
            self.crown_granted,
            self.crown_spent,
            i64::from(self.weeks_behind),
        ];
        self.year >= -1
            && self.tax_cover.is_none_or(|cover| cover >= 0)
            && (0..=1000).contains(&self.debt_ratio)
            && rest.iter().all(|&v| v >= 0)
    }
}

impl Fiscal {
    pub fn new(nations: usize) -> Self {
        let zero = || vec![0; nations];
        Self {
            fund: zero(),
            crown: zero(),
            expected: zero(),
            receipts_year: zero(),
            last_receipts: zero(),
            pending: zero(),
            remainder: zero(),
            arrears: zero(),
            paid_from_fund: zero(),
            paid_from_excess: zero(),
            paid_under_target: zero(),
            crown_received: zero(),
            crown_granted: zero(),
            crown_spent: zero(),
            published: vec![
                FiscalYear {
                    year: -1,
                    ..FiscalYear::default()
                };
                nations
            ],
        }
    }

    pub fn nation_count(&self) -> usize {
        self.fund.len()
    }

    fn columns(&self) -> [&Vec<i64>; 14] {
        [
            &self.fund,
            &self.crown,
            &self.expected,
            &self.receipts_year,
            &self.last_receipts,
            &self.pending,
            &self.remainder,
            &self.arrears,
            &self.paid_from_fund,
            &self.paid_from_excess,
            &self.paid_under_target,
            &self.crown_received,
            &self.crown_granted,
            &self.crown_spent,
        ]
    }

    fn columns_mut(&mut self) -> [&mut Vec<i64>; 14] {
        [
            &mut self.fund,
            &mut self.crown,
            &mut self.expected,
            &mut self.receipts_year,
            &mut self.last_receipts,
            &mut self.pending,
            &mut self.remainder,
            &mut self.arrears,
            &mut self.paid_from_fund,
            &mut self.paid_from_excess,
            &mut self.paid_under_target,
            &mut self.crown_received,
            &mut self.crown_granted,
            &mut self.crown_spent,
        ]
    }

    fn valid(&self) -> bool {
        let non_negative = [
            &self.fund,
            &self.crown,
            &self.expected,
            &self.arrears,
            &self.paid_from_fund,
            &self.paid_from_excess,
            &self.paid_under_target,
            &self.crown_received,
            &self.crown_granted,
            &self.crown_spent,
        ];
        non_negative.iter().all(|c| c.iter().all(|&v| v >= 0))
            && self.remainder.iter().all(|r| (0..=999).contains(r))
            && self.published.iter().all(FiscalYear::valid)
    }
}

impl Component for Fiscal {
    fn key(&self) -> &'static str {
        "economy.fiscal"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for column in self.columns() {
            write_i64s(w, column);
        }
        let years: Vec<i32> = self.published.iter().map(|p| p.year).collect();
        write_i32s(w, &years);
        for field in 0..PUBLISHED_I64 {
            let column: Vec<i64> = self
                .published
                .iter()
                .map(|p| p.i64_fields()[field])
                .collect();
            write_i64s(w, &column);
            if field == 8 {
                // `weeks_behind` stands after `arrears` in the struct.
                let weeks: Vec<i32> = self.published.iter().map(|p| p.weeks_behind).collect();
                write_i32s(w, &weeks);
            }
        }
        let spent: Vec<i64> = self.published.iter().map(|p| p.crown_spent).collect();
        write_i64s(w, &spent);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 1 {
            return Err(IoError::InvalidLength);
        }
        for column in self.columns_mut() {
            read_i64s(r, column)?;
        }
        let nations = self.published.len();
        let mut years = vec![0i32; nations];
        read_i32s(r, &mut years)?;
        let mut fields = vec![vec![0i64; nations]; PUBLISHED_I64];
        let mut weeks = vec![0i32; nations];
        for (field, column) in fields.iter_mut().enumerate() {
            read_i64s(r, column)?;
            if field == 8 {
                read_i32s(r, &mut weeks)?;
            }
        }
        let mut spent = vec![0i64; nations];
        read_i64s(r, &mut spent)?;
        for (n, p) in self.published.iter_mut().enumerate() {
            let f = |field: usize| fields[field][n];
            if f(5) < -1 {
                return Err(IoError::InvalidLength);
            }
            *p = FiscalYear {
                year: years[n],
                expected: f(0),
                receipts: f(1),
                service_due: f(2),
                pledge_cap: f(3),
                fund: f(4),
                tax_cover: (f(5) >= 0).then(|| f(5)),
                room: f(6),
                debt_ratio: f(7),
                arrears: f(8),
                weeks_behind: weeks[n],
                paid_from_fund: f(9),
                paid_from_excess: f(10),
                paid_under_target: f(11),
                crown_received: f(12),
                crown_granted: f(13),
                crown_spent: spent[n],
            };
        }
        if !self.valid() {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }

    fn reads_version(&self, version: i32) -> bool {
        version == 1
    }
}
