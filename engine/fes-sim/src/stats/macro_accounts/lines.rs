//! The boundary of GDP: the side each production class and each journal record enters. Both
//! tables name every case, so a new class or kind does not compile until it has a place.
use crate::stats::office::is_wage;
use crate::stats::production_accounts::ProductionClass;
use crate::stats::{Account, Record, TransferKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionRole {
    MarketOutput,
    /// Goods grown at home, output and income at once.
    OwnAccountOutput,
    Intermediate,
    /// Shown beside the accounts and in neither side.
    Memo,
    /// Another valuation of output counted already.
    Comparator,
}

pub fn production_role(class: ProductionClass) -> ProductionRole {
    use ProductionClass as C;
    use ProductionRole as R;
    match class {
        C::FacilityOutput | C::TransportOutput => R::MarketOutput,
        C::HomeOutput => R::OwnAccountOutput,
        C::PurchasedInput | C::StoredInput | C::PurchasedAid | C::StoredAid | C::FacilityHaul => {
            R::Intermediate
        }
        // Its sellers have no output row, so subtracting it would lower GDP for nothing.
        C::TransportIntermediate | C::ProductSubsidy | C::AidSubsidy => R::Memo,
        C::ConsignedOutput
        | C::FacilityListOutput
        | C::TransportPaid
        | C::StoredDeliveryQuote
        | C::DeliveredOffer
        | C::DeliveryFloatCoins
        | C::DeliveryBillFace => R::Comparator,
    }
}

/// The first four lines are in GDP, the others are memo lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum BoundaryLine {
    /// Wages of the national wallet: government output at cost.
    PublicWages,
    PrivateWages,
    /// Capital formation at the coins paid.
    Construction,
    /// Dividends to their final receiver.
    Dividends,
    /// Wages nobles and the player pay.
    ServiceWages,
    /// Dividends one company pays another, which pays them on.
    CompanyDividends,
    /// Dividends the households hand to an outside holder.
    PassedOnDividends,
    /// Public wages again, by what paid for them; the posting site marks them.
    WagesFromExcess,
    WagesToTowns,
    WagesFromBonds,
    WagesForRoads,
    Subsidy,
    ShipperToll,
    RoadToll,
    /// Less the refunds.
    CompanyTax,
    TaxHouseholds,
    TaxMerchants,
    TaxOther,
}

impl BoundaryLine {
    pub(crate) const COUNT: u8 = Self::TaxOther as u8 + 1;
}

/// The line of a record that is no received leg of a foreign flow; never a line by source.
pub fn boundary_line(record: &Record) -> Option<BoundaryLine> {
    use BoundaryLine as L;
    use TransferKind as T;
    match record.kind {
        kind @ (T::Wage | T::WeeklyWage | T::Upkeep | T::SurplusLevy) => {
            debug_assert!(is_wage(kind));
            Some(wage_line(record.payer))
        }
        T::Construction => Some(L::Construction),
        T::Dividend => Some(dividend_line(record.payer, record.payee)),
        T::Subsidy => Some(L::Subsidy),
        T::ShipperToll => Some(L::ShipperToll),
        T::RoadToll => Some(L::RoadToll),
        T::CompanyTax | T::CompanyTaxRefund => Some(L::CompanyTax),
        T::Tax => Some(match record.payer {
            // Only what households laid into an order is taxed there.
            Account::Households(_) | Account::RequestEscrow(_) => L::TaxHouseholds,
            Account::Merchant(_) => L::TaxMerchants,
            _ => L::TaxOther,
        }),
        T::Purchase
        | T::MetalPurchase
        | T::SiteGoods
        | T::OwnerConsumption
        | T::Rent
        | T::Interest
        | T::Fee
        | T::RouteFee
        | T::EscortFee
        | T::StorageFee
        | T::MarketCommission
        | T::FxFee
        | T::AgencyCommission
        | T::MakersPart
        | T::Royalty
        | T::AgencyPenalty
        | T::Premium
        | T::Claim
        | T::LobbyFee
        | T::CarriageFreight
        | T::CarriageDamages
        | T::DelayPenalty
        | T::StorageReimbursement
        | T::MiningRight
        | T::CompanyTaxDistribution
        | T::TollPart
        | T::ShareIssue
        | T::BondIssue
        | T::BondRedeem
        | T::BondSale
        | T::CrownLoan
        | T::Loan
        | T::Repay
        | T::Deposit
        | T::Withdraw
        | T::Transfer
        | T::InternalFunding
        | T::ProfitShare
        | T::PartnerDistribution
        | T::EstateRecovery
        | T::CrownGrant
        | T::Seeding
        | T::Mint
        | T::WriteOff
        | T::Seizure
        | T::CollateralSeizure
        | T::StolenCash => None,
    }
}

/// The payer's account decides, not its sector: a state enterprise is no government.
fn wage_line(payer: Account) -> BoundaryLine {
    use Account as A;
    match payer {
        A::BankReserve(_) => BoundaryLine::PublicWages,
        A::Noble(_) | A::Player(_) => BoundaryLine::ServiceWages,
        A::Households(_)
        | A::Merchant(_)
        | A::Facility(_)
        | A::Group(_)
        | A::Venture(_)
        | A::Float(_)
        | A::InternationalReserve(_)
        | A::RequestEscrow(_)
        | A::ContractEscrow(_)
        | A::Genesis
        | A::CompanyTaxHold(_)
        | A::RelocationCash(_)
        | A::NationalCustody(_)
        | A::BankVault(_)
        | A::BankTerm(_)
        | A::BankFund(_)
        | A::BankGuarantee(_)
        | A::PostalTransit(_)
        | A::DebtFund(_)
        | A::CrownPurse(_)
        | A::HouseholdHoard(_)
        | A::PlayerHoard(_)
        | A::PoorChest(_) => BoundaryLine::PrivateWages,
    }
}

fn dividend_line(payer: Account, payee: Account) -> BoundaryLine {
    use Account as A;
    if matches!(payer, A::Households(_)) {
        return BoundaryLine::PassedOnDividends;
    }
    match payee {
        // The two banks' accounts hold the player's deposit; the international reserve is the
        // state's account at a node without a nation.
        A::Households(_)
        | A::Player(_)
        | A::Noble(_)
        | A::BankReserve(_)
        | A::CrownPurse(_)
        | A::BankVault(_)
        | A::NationalCustody(_)
        | A::InternationalReserve(_) => BoundaryLine::Dividends,
        A::Merchant(_)
        | A::Facility(_)
        | A::Group(_)
        | A::Venture(_)
        | A::Float(_)
        | A::RequestEscrow(_)
        | A::ContractEscrow(_)
        | A::Genesis
        | A::CompanyTaxHold(_)
        | A::RelocationCash(_)
        | A::BankTerm(_)
        | A::BankFund(_)
        | A::BankGuarantee(_)
        | A::PostalTransit(_)
        | A::DebtFund(_)
        | A::HouseholdHoard(_)
        | A::PlayerHoard(_)
        | A::PoorChest(_) => BoundaryLine::CompanyDividends,
    }
}
