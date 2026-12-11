use super::*;
use crate::stats::TransferKind;

fn statement(quarter: u8) -> Statement {
    let mut s = Statement {
        year: 1,
        quarter,
        ..Default::default()
    };
    s.balance.claims_due = 40;
    s.balance.equity = Some(100);
    s.cash_flow.financing = 25;
    s.income.cash_received.insert(TransferKind::BondIssue, 25);
    s
}

#[test]
fn distortion_carries_forward_as_gap() {
    let mut fraud = FraudState::default();
    let honest = statement(1);
    fraud.set(1, FraudMethod::InsuranceReserve, 30);
    fraud.set(1, FraudMethod::FinancingAsOperating, 12);
    let (filed, detected) = fraud.close(1, &honest, false, None);
    assert!(!detected);
    assert_eq!(
        (filed.balance.claims_due, filed.balance.equity),
        (10, Some(130))
    );
    assert_eq!(
        (filed.cash_flow.operating, filed.cash_flow.financing),
        (12, 13)
    );
    assert_eq!(honest, statement(1));
    assert_eq!(
        fraud.available(1, &honest, FraudMethod::InsuranceReserve),
        10
    );
    let (next, _) = fraud.close(1, &statement(2), false, None);
    assert_eq!(next.balance.claims_due, 10);
    assert_eq!(next.cash_flow.operating, 0);
    assert_eq!(fraud.annual(1, &statement(0)).cash_flow.operating, 12);
}

#[test]
fn bankruptcy_always_detects_and_republishes() {
    let mut fraud = FraudState::default();
    fraud.set(3, FraudMethod::FinancingAsOperating, 20);
    fraud.close(3, &statement(1), false, None);
    assert_eq!(
        fraud.close(3, &statement(2), true, None),
        (statement(2), true)
    );
    assert!(!fraud.has_exposure(3));
}

#[test]
fn deferred_methods_and_unknown_equity() {
    let mut fraud = FraudState::default();
    let mut honest = statement(1);
    honest.balance.equity = None;
    for method in [
        FraudMethod::InputStock,
        FraudMethod::BadBills,
        FraudMethod::EarlyContractRevenue,
        FraudMethod::VentureAtCost,
    ] {
        assert!(!fraud.set(1, method, 1));
        assert_eq!(cap(&honest, method), 0);
    }
    fraud.set(1, FraudMethod::InsuranceReserve, 10);
    assert_eq!(fraud.close(1, &honest, false, None).0.balance.equity, None);
}

#[test]
fn annual_audit_uses_supplied_roll_at_exact_threshold() {
    let mut fraud = FraudState::default();
    fraud.set(1, FraudMethod::InsuranceReserve, 10);
    let mut same = fraud.clone();
    assert!(fraud.close(1, &statement(4), false, Some((10, 100, 19))).1);
    assert!(!same.close(1, &statement(4), false, Some((10, 100, 20))).1);
}

#[test]
fn financing_excludes_opening_capital_and_carries_detection_risk_into_next_year() {
    let mut fraud = FraudState::default();
    let mut honest = statement(4);
    honest.income.cash_received.clear();
    honest
        .income
        .cash_received
        .insert(TransferKind::Seeding, 25);
    assert_eq!(cap(&honest, FraudMethod::FinancingAsOperating), 0);
    fraud.set(1, FraudMethod::FinancingAsOperating, 25);
    fraud.close(1, &statement(4), false, None);
    let mut next_year = statement(1);
    next_year.year = 2;
    assert_eq!(
        fraud.close(1, &next_year, false, None),
        (next_year.clone(), false)
    );
    next_year.quarter = 0;
    assert_eq!(fraud.annual(1, &next_year), next_year);
    assert!(fraud.detect(1));
    assert!(!fraud.detect(1));
}

#[test]
fn a_smaller_reserve_caps_publication_without_erasing_the_carried_gap() {
    let mut fraud = FraudState::default();
    fraud.set(1, FraudMethod::InsuranceReserve, 25);
    fraud.close(1, &statement(1), false, None);
    let mut smaller = statement(2);
    smaller.balance.claims_due = 5;
    let (filed, _) = fraud.close(1, &smaller, false, None);
    assert_eq!(
        (filed.balance.claims_due, filed.balance.equity),
        (0, Some(105))
    );
    let (restored, _) = fraud.close(1, &statement(3), false, None);
    assert_eq!(
        (restored.balance.claims_due, restored.balance.equity),
        (15, Some(125))
    );
}
