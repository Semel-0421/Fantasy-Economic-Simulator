use super::TaxAmount;
use crate::agents::intermediation::state::{saved_enum, saved_record, Reader, Wire, Writer};
use crate::stats::Account;
use fes_core::io::IoError;
use std::collections::BTreeMap;

impl Wire for i128 {
    fn write(&self, writer: &mut Writer) {
        writer.write_bytes(&self.to_le_bytes()).unwrap();
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        Ok(Self::from_le_bytes(
            reader.read_bytes(16)?.try_into().unwrap(),
        ))
    }
}

impl Wire for TaxAmount {
    fn write(&self, writer: &mut Writer) {
        self.raw().write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        Ok(Self::from_raw(i128::read(reader)?))
    }
}

saved_record!(
    /// National policy announcement and the first turn to which its rate applies.
    #[derive(Copy)]
    NationalTaxRate {
        announced_turn: i32,
        effective_turn: i32,
        rate_permille: i32,
    }
);

saved_record!(
    /// A taxpayer's historical jurisdiction and rate interval.
    #[derive(Copy, PartialOrd, Ord)]
    TaxPeriodKey {
        taxpayer: Account,
        start_turn: i32,
    }
);

saved_record!(
    /// The original treasury and currency remain usable after the interval closes.
    #[derive(Copy)]
    TaxJurisdictionPeriod {
        nation: i32,
        currency: i32,
        rate_permille: i32,
        end_turn: Option<i32>,
    }
);

saved_enum!(TaxEntryKind {
    0 => GoodsRevenue, 1 => FreightRevenue, 2 => AgencyRevenue, 3 => InsuranceIncome,
    4 => CompensationIncome, 5 => PenaltyIncome, 6 => DisposalIncome, 7 => SeveranceIncome,
    8 => CostOfGoodsSold, 9 => Toll, 10 => Fee, 11 => Escort, 12 => InsurancePremium,
    13 => Upkeep, 14 => Wage, 15 => Interest, 16 => Storage, 17 => ExchangeFee,
    18 => CargoLoss, 19 => CashLoss, 20 => Compensation, 21 => Penalty, 22 => Replacement,
    23 => Depreciation, 24 => Disposal, 25 => Severance, 26 => InventoryExit,
    27 => NameRevenue,
});

impl TaxEntryKind {
    /// Used to net revenue and deductions in the saved jurisdiction interval.
    pub fn is_revenue(self) -> bool {
        matches!(
            self,
            Self::GoodsRevenue
                | Self::FreightRevenue
                | Self::AgencyRevenue
                | Self::InsuranceIncome
                | Self::CompensationIncome
                | Self::PenaltyIncome
                | Self::DisposalIncome
                | Self::SeveranceIncome
                | Self::NameRevenue
        )
    }
}

saved_record!(
    /// One taxable event, including its event-time exchange rate and dispatch evidence.
    TaxAccrual {
        actor: Account,
        week: i32,
        period: TaxPeriodKey,
        currency: i32,
        to_jurisdiction_raw: i64,
        kind: TaxEntryKind,
        amount: TaxAmount,
        links: Vec<(i32, i32)>,
    }
);

saved_record!(
    /// A row vehicle's tax-only book. No life means no periodic wear depreciation.
    #[derive(Copy)]
    TaxVehicleBook {
        taxpayer: Account,
        currency: i32,
        purchase_turn: i32,
        life_weeks: Option<i32>,
        basis: TaxAmount,
        depreciated: TaxAmount,
    }
);

saved_record!(
    /// Absolute quarter number and the taxpayer's applicable jurisdiction interval.
    #[derive(Copy, PartialOrd, Ord)]
    TaxQuarterKey {
        quarter: i32,
        period: TaxPeriodKey,
    }
);

saved_record!(
    /// Actual prepaid tax and fixed assessment, in the period's treasury currency.
    #[derive(Default)]
    TaxQuarterPayments {
        advances_paid: i64,
        assessment: Option<i64>,
    }
);

saved_record!(
    /// A tax-settlement fee awaiting the next week's jurisdiction. Preserve the
    /// debit week's reference rates so a change of headquarters can revalue it.
    PendingTaxFxFee {
        payer: Account,
        week: i32,
        currency: i32,
        amount: i64,
        reference_rates: Vec<i64>,
    }
);

saved_record!(
    /// Frozen last-week inputs pending the next opening. Profit is in Q32 treasury coins.
    PendingTaxQuarter {
        closing_week: i32,
        profits: BTreeMap<TaxPeriodKey, i128>,
    }
);
