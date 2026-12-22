use super::macro_accounts::lines::{boundary_line, production_role, BoundaryLine, ProductionRole};
use super::production_accounts::ProductionClass;
use super::{Account, Record, TransferKind};
use Account::*;

fn line(payer: Account, payee: Account, kind: TransferKind) -> Option<BoundaryLine> {
    boundary_line(&Record {
        payer,
        payee,
        amount: 1,
        kind,
        turn: 0,
    })
}

#[test]
fn every_production_class_has_the_role_of_the_boundary_table() {
    use ProductionClass::*;
    use ProductionRole::*;
    let table = [
        (FacilityOutput, MarketOutput),
        (FacilityListOutput, Comparator),
        (PurchasedInput, Intermediate),
        (StoredInput, Intermediate),
        (PurchasedAid, Intermediate),
        (StoredAid, Intermediate),
        (FacilityHaul, Intermediate),
        (TransportOutput, MarketOutput),
        (TransportPaid, Comparator),
        (HomeOutput, OwnAccountOutput),
        (ProductSubsidy, Memo),
        (StoredDeliveryQuote, Comparator),
        (DeliveredOffer, Comparator),
        (DeliveryFloatCoins, Comparator),
        (DeliveryBillFace, Comparator),
        (ConsignedOutput, Comparator),
        (TransportIntermediate, Memo),
        (AidSubsidy, Memo),
    ];
    let built = ProductionClass::ALL.map(|class| (class, production_role(class)));
    assert_eq!(built, table);
}

#[test]
fn a_reserve_wage_is_public_and_other_wages_are_private() {
    use TransferKind::{SurplusLevy, Upkeep, Wage, WeeklyWage};
    for kind in [Wage, WeeklyWage, Upkeep, SurplusLevy] {
        let of = |payer| line(payer, Households(0), kind);
        assert_eq!(of(BankReserve(0)), Some(BoundaryLine::PublicWages));
        // A state enterprise is in the state's sector and is no government.
        assert_eq!(of(Group(0)), Some(BoundaryLine::PrivateWages));
        assert_eq!(of(Facility(0)), Some(BoundaryLine::PrivateWages));
    }
}

#[test]
fn a_nobles_wage_is_no_company_wage() {
    for payer in [Noble(0), Player(0)] {
        let found = line(payer, Households(0), TransferKind::Wage);
        assert_eq!(found, Some(BoundaryLine::ServiceWages));
    }
}

#[test]
fn every_dividend_has_the_line_of_its_accounts() {
    use BoundaryLine::{CompanyDividends, Dividends, PassedOnDividends};
    let table = [
        (Venture(0), BankFund(0), CompanyDividends),
        (Facility(0), Group(0), CompanyDividends),
        (Venture(0), Households(0), Dividends),
        (Group(0), BankReserve(0), Dividends),
        (Group(0), Player(0), Dividends),
        (Group(0), BankVault(0), Dividends),
        (Group(0), NationalCustody(0), Dividends),
        (Group(0), InternationalReserve(0), Dividends),
        (Households(0), Player(0), PassedOnDividends),
        (Households(0), Group(0), PassedOnDividends),
    ];
    for (payer, payee, expected) in table {
        let found = line(payer, payee, TransferKind::Dividend);
        assert_eq!(found, Some(expected), "{payer:?} to {payee:?}");
    }
}
