use super::*;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::ContractTable;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

#[test]
fn integer_200_permille_of_100_yields_20() {
    assert_eq!(assess_company_tax(TaxAmount::from_coins(100), 200), 20);
}

#[test]
fn positive_fractional_profit_floors_only_at_assessment() {
    let almost_five = TaxAmount::from_raw(TaxAmount::from_coins(5).raw() - 1);
    let five_and_half =
        TaxAmount::from_raw(TaxAmount::from_coins(5).raw() + i128::from(Fx::ONE_RAW / 2));
    assert_eq!(assess_company_tax(almost_five, 200), 0);
    assert_eq!(assess_company_tax(five_and_half, 200), 1);
    assert_eq!(assess_company_tax(TaxAmount::from_coins(-100), 200), 0);
}

fn key(taxpayer: Account, start_turn: i32) -> TaxPeriodKey {
    TaxPeriodKey {
        taxpayer,
        start_turn,
    }
}

fn period(nation: i32, currency: i32, rate_permille: i32) -> TaxJurisdictionPeriod {
    TaxJurisdictionPeriod {
        nation,
        currency,
        rate_permille,
        end_turn: None,
    }
}

#[test]
fn announced_rate_waits_for_effective_turn_and_old_intervals_stay_addressable() {
    let mut ledger = CompanyTaxLedger::default();
    let rate = NationalTaxRate {
        announced_turn: 52,
        effective_turn: 65,
        rate_permille: 300,
    };
    assert!(ledger.announce_rate(0, rate));
    assert!(!ledger.announce_rate(0, rate));
    assert_eq!(ledger.rate_at(0, 64, 200), 200);
    assert_eq!(ledger.rate_at(0, 65, 200), 300);
    assert_eq!(ledger.rate_at(1, 65, 200), 200);

    let taxpayer = Account::Group(0);
    let old = key(taxpayer, 52);
    let next = key(taxpayer, 65);
    assert!(ledger.open_period(old, period(0, 0, 200)));
    assert!(!ledger.open_period(next, period(0, 0, 300)));
    assert!(ledger.close_period(old, 65));
    assert!(ledger.open_period(next, period(0, 0, 300)));
    assert_eq!(ledger.period_at(taxpayer, 64), Some(old));
    assert_eq!(ledger.period_at(taxpayer, 65), Some(next));
    assert_eq!(ledger.period_at(taxpayer, 51), None);
    assert_eq!(ledger.periods()[&old].rate_permille, 200);
}

fn vehicle(taxpayer: Account) -> TaxVehicleBook {
    let mut book = TaxVehicleBook {
        taxpayer,
        currency: 1,
        purchase_turn: 52,
        life_weeks: Some(520),
        basis: TaxAmount::from_coins(60),
        depreciated: TaxAmount::default(),
    };
    let deduction = TaxAmount::from_raw(i128::from(Fx::ONE_RAW) / 3);
    assert!(book.record_depreciation(deduction));
    assert_eq!(
        book.remaining_book_value().raw() + deduction.raw(),
        book.basis.raw()
    );
    assert!(!book.record_depreciation(TaxAmount::from_coins(60)));
    book
}

fn seeded_contract_table() -> ContractTable {
    let taxpayer = Account::Group(0);
    let old = key(taxpayer, 39);
    let current = key(taxpayer, 52);
    let mut table = ContractTable::default();
    let ledger = &mut table.company_tax;
    assert!(ledger.announce_rate(
        1,
        NationalTaxRate {
            announced_turn: 39,
            effective_turn: 52,
            rate_permille: 300,
        }
    ));
    assert!(ledger.open_period(old, period(0, 0, 200)));
    assert!(ledger.close_period(old, 52));
    assert!(ledger.open_period(current, period(1, 1, 300)));

    let entry = TaxAccrual {
        actor: Account::Merchant(0),
        week: 52,
        period: current,
        currency: 0,
        to_jurisdiction_raw: Fx::from_permille(1_250).raw(),
        kind: TaxEntryKind::Upkeep,
        amount: TaxAmount::from_coins(12),
        links: vec![(6, 8), (2, 4), (6, 8)],
    };
    assert!(!ledger.accrue(TaxAccrual {
        week: 51,
        ..entry.clone()
    }));
    assert!(ledger.accrue(entry));
    assert_eq!(ledger.accruals().len(), 1);
    assert_eq!(ledger.accruals()[0].links, [(2, 4), (6, 8)]);

    ledger.vehicle_books.insert(0, vehicle(taxpayer));
    ledger.quarter_payments.insert(
        TaxQuarterKey {
            quarter: 3,
            period: old,
        },
        TaxQuarterPayments {
            advances_paid: 20,
            assessment: Some(0),
        },
    );
    table.intermediation.debts.push(Debt {
        debtor: Account::BankReserve(0),
        creditor: taxpayer,
        currency: 0,
        kind: DebtKind::TaxRefund,
        accrual_turn: 51,
        row: None,
        outstanding: 20,
    });
    table
}

fn saved(table: &ContractTable) -> Vec<u8> {
    let mut writer = DotNetWriter::new(Vec::new());
    table.write(&mut writer);
    writer.into_inner()
}

#[test]
fn tax_only_contract_section_preserves_fractional_books_periods_links_and_refund() {
    let table = seeded_contract_table();
    assert_eq!(table.version(), 11);
    let bytes = saved(&table);
    let mut restored = ContractTable::default();
    restored
        .read(&mut DotNetReader::new(&bytes), table.version())
        .unwrap();
    assert_eq!(restored, table);
    assert_eq!(saved(&restored), bytes);
}

#[test]
fn malformed_tax_book_is_rejected_and_legacy_body_stays_empty() {
    let mut table = seeded_contract_table();
    table
        .company_tax
        .vehicle_books
        .get_mut(&0)
        .unwrap()
        .depreciated = TaxAmount::from_coins(61);
    assert!(matches!(
        ContractTable::default().read(&mut DotNetReader::new(&saved(&table)), table.version()),
        Err(IoError::InvalidLength)
    ));
    let empty = ContractTable::default();
    let mut restored = table;
    restored
        .read(&mut DotNetReader::new(&empty.legacy_fixture(4)), 4)
        .unwrap();
    assert!(restored.company_tax.is_empty());
    assert_eq!(restored.company_tax.rate_at(0, 200, 100), 100);
}

#[test]
fn tax_save_keeps_the_populated_aggregate_extension() {
    use crate::agents::intermediation::{
        AggregateCarriage, CarriageAssignment, CarriageIntake, CarriageProgress, CarriageTerms,
        RiskTerms, SettlementStatus,
    };
    let mut table = seeded_contract_table();
    let contract = table.intermediation.allocate_contract_id();
    let replacement_dispatch = table.intermediation.allocate_contract_id();
    let shipper = Account::Merchant(0);
    table.intermediation.carriage.insert(
        contract,
        CarriageTerms {
            shipper,
            owner: shipper,
            carrier: Account::Group(0),
            custodian: shipper,
            lot: contract,
            signed_units: 5,
            delivered_units: 0,
            losses: Vec::new(),
            allowance_units: 0,
            deadline_turn: 54,
            replacement_deadline_turn: 56,
            unit_price: 10,
            freight: 8,
            currency: 0,
            risk: RiskTerms::default(),
            replacement: None,
            penalty: 0,
            status: SettlementStatus::Open,
            settlements: Vec::new(),
            closed_turn: None,
        },
    );
    table.detailed_carriage.insert(
        contract,
        CarriageAssignment {
            row: 1,
            destination: 1,
            good: 0,
            deadline_value: None,
            replacement_losses: Vec::new(),
        },
    );
    table.carriage_progress.insert(
        contract,
        CarriageProgress::new(CarriageIntake::MarketShelf, contract, replacement_dispatch),
    );
    table.aggregate_carriage.insert(
        contract,
        AggregateCarriage {
            source_holder: 10,
            origin: 0,
            replacement_ready: None,
        },
    );
    let bytes = saved(&table);
    let mut restored = ContractTable::default();
    restored
        .read(&mut DotNetReader::new(&bytes), table.version())
        .unwrap();
    assert_eq!(restored, table);
    assert_eq!(saved(&restored), bytes);

    table.company_tax = CompanyTaxLedger::default();
    let legacy = table.legacy_fixture(6);
    restored.read(&mut DotNetReader::new(&legacy), 6).unwrap();
    assert_eq!(restored, table);
}

#[test]
fn simulation_save_registry_reads_the_tax_extension() {
    let mut sim = crate::stats::journal_tests::fixture();
    let expected = seeded_contract_table().company_tax;
    sim.context_mut()
        .world
        .get_mut::<ContractTable>()
        .company_tax = expected.clone();
    let data = sim.context();
    let restored = crate::Simulation::load(
        (*data.services.database).clone(),
        (*data.services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert_eq!(
        restored.world().get::<ContractTable>().company_tax,
        expected
    );
}
