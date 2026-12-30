use super::*;
use crate::agents::cargo::warehouse_holder;
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::tax::{
    TaxAccrual, TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey,
};
use crate::agents::intermediation::{
    CarriageTollArrear, DebtKind, RiskTerms, SettlementStatus, TitleEvent,
};

fn debt(debtor: Account, creditor: Account) -> Debt {
    Debt {
        debtor,
        creditor,
        currency: 0,
        kind: DebtKind::Toll,
        accrual_turn: 5,
        row: Some(8),
        outstanding: 10,
    }
}

#[test]
fn only_live_contract_titles_and_claims_hold_facility_rows() {
    let mut table = ContractTable::default();
    let state = &mut table.intermediation;
    let title = |facility| TitleEvent {
        turn: 2,
        lot: 0,
        owner: Account::Facility(facility),
        units: 1,
    };
    state.supply.insert(
        0,
        SupplyTerms {
            title_events: vec![title(0)],
            ..SupplyTerms::default()
        },
    );
    state.supply.insert(
        1,
        SupplyTerms {
            closed_turn: Some(3),
            title_events: vec![title(1)],
            ..SupplyTerms::default()
        },
    );
    state.shipments.insert(
        2,
        Shipment {
            contract: Shipment::DIRECT_FACILITY,
            lot: 2,
            owner: Account::Facility(2),
            facility_title: Some(2),
            agency: None,
            carrying_row: 0,
            weight: 1,
            dispatch_turn: 1,
            arrival_turn: 2,
            reserved_capacity: 0,
            units: 0,
            loss_applied: 1,
        },
    );
    state
        .liquidation_write_offs
        .push(debt(Account::Group(1), Account::Facility(3)));
    let open_claim = debt(Account::Merchant(0), Account::Facility(4));
    table.custody.add_claim(0, ClaimCause::Damages, open_claim);
    table.custody.add_claim(
        1,
        ClaimCause::Delay,
        debt(Account::Merchant(0), Account::Facility(5)),
    );
    table.custody.claims[1].written_off = 10;

    let mut used = [false; 9];
    table.referred_facilities(&mut used);
    assert_eq!(
        used,
        [true, false, true, false, true, false, false, false, false]
    );
}

#[test]
fn a_closed_carriage_releases_its_intake_but_not_unpaid_tolls() {
    let mut table = ContractTable::default();
    let terms = CarriageTerms {
        shipper: Account::Merchant(0),
        carrier: Account::Facility(3),
        owner: Account::Merchant(0),
        custodian: Account::Group(1),
        lot: 0,
        signed_units: 1,
        delivered_units: 0,
        losses: Vec::new(),
        allowance_units: 0,
        deadline_turn: 7,
        replacement_deadline_turn: 9,
        unit_price: 1,
        freight: 0,
        currency: 0,
        risk: RiskTerms::default(),
        replacement: None,
        penalty: 0,
        status: SettlementStatus::Open,
        settlements: Vec::new(),
        closed_turn: None,
    };
    table.intermediation.carriage.insert(0, terms);
    let mut progress = CarriageProgress::new(CarriageIntake::FacilityWarehouse(0), 1, 2);
    progress.toll_arrears.push(CarriageTollArrear {
        dispatch: 1,
        debt: debt(Account::Facility(1), Account::BankReserve(0)),
    });
    table.carriage_progress.insert(0, progress);
    table.aggregate_carriage.insert(
        0,
        AggregateCarriage {
            source_holder: warehouse_holder(2),
            origin: 0,
            replacement_ready: None,
        },
    );

    let mut used = [false; 4];
    table.referred_facilities(&mut used);
    assert_eq!(used, [true, true, true, true]);

    let terms = table.intermediation.carriage.get_mut(&0).unwrap();
    terms.closed_turn = Some(8);
    terms.status = SettlementStatus::Closed;
    used.fill(false);
    table.referred_facilities(&mut used);
    assert_eq!(used, [false, true, false, false]);

    table.earned_freight_unpaid.insert(1, 1);
    used.fill(false);
    table.referred_facilities(&mut used);
    assert_eq!(used, [false, true, false, true]);
}

#[test]
fn closed_tax_periods_without_open_evidence_release_the_row() {
    let mut table = ContractTable::default();
    let taxpayer = Account::Facility(0);
    let period = TaxPeriodKey {
        taxpayer,
        start_turn: 0,
    };
    assert!(table.company_tax.open_period(
        period,
        TaxJurisdictionPeriod {
            nation: 0,
            currency: 0,
            rate_permille: 150,
            end_turn: None,
        },
    ));
    let mut used = [false; 2];
    table.referred_facilities(&mut used);
    assert_eq!(used, [true, false]);

    assert!(table.company_tax.accrue(TaxAccrual {
        actor: Account::Facility(1),
        week: 2,
        period,
        currency: 0,
        to_jurisdiction_raw: fes_core::Fx::ONE_RAW,
        kind: TaxEntryKind::GoodsRevenue,
        amount: TaxAmount::from_coins(1),
        links: vec![],
    }));
    assert!(table.company_tax.close_period(period, 13));
    used.fill(false);
    table.referred_facilities(&mut used);
    assert_eq!(used, [true, true]);

    table.company_tax.retain_accruals(|_| false);
    used.fill(false);
    table.referred_facilities(&mut used);
    assert_eq!(used, [false, false]);
}
