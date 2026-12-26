//! The contract table's typed undo of one company's closing settlement.
use super::ContractTable;
use crate::agents::intermediation::custody::{CustodyClaim, CustodyLedger};
use crate::agents::intermediation::partnership::PartnershipBook;
use crate::agents::intermediation::tax::LedgerUndo;
use crate::agents::intermediation::{
    AgencyShelf, AgencyTerms, CarriageProgress, CarriageTerms, Debt, SpinOffClaim,
};
use crate::agents::merchants::exits::ExitBook;
#[cfg(feature = "testing")]
use crate::world::Component;
use crate::world::PartialUndo;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::size_of;

/// The parts of the table a closing settlement writes, as they were when it began: the debts,
/// the spin-off claims, the custody ledger, the partnership and exit books, the records of
/// contracts with an open custody claim or toll and the tax ledger's settlement parts.
/// Liquidation write-offs only grow while a settlement runs (only `open_quarter` drops some, and
/// no settlement calls it), so their count is kept. The settlement leaves the supply rows, the
/// cargo titles and every other part alone.
#[derive(Clone)]
pub(super) struct SettlementUndo {
    debts: Vec<Debt>,
    spin_off_claims: BTreeMap<i32, SpinOffClaim>,
    write_offs: usize,
    custody: CustodyLedger,
    claimed: ClaimedContracts,
    tax: LedgerUndo,
    partnership: PartnershipBook,
    exits: ExitBook,
}

/// The records a paid or written-off custody claim updates, by contract.
#[derive(Clone, Default)]
struct ClaimedContracts {
    shelves: BTreeMap<i32, AgencyShelf>,
    agencies: BTreeMap<i32, AgencyTerms>,
    progress: BTreeMap<i32, CarriageProgress>,
    carriage: BTreeMap<i32, CarriageTerms>,
}

fn of_contracts<T: Clone>(records: &BTreeMap<i32, T>, open: &BTreeSet<i32>) -> BTreeMap<i32, T> {
    open.iter()
        .filter_map(|id| Some((*id, records.get(id)?.clone())))
        .collect()
}

fn put_back<T: Clone>(records: &mut BTreeMap<i32, T>, kept: &BTreeMap<i32, T>) {
    for (id, record) in kept {
        records.insert(*id, record.clone());
    }
}

impl ClaimedContracts {
    fn of(table: &ContractTable) -> Self {
        let claims = table.custody.claims.iter();
        let open: BTreeSet<i32> = claims
            .filter(|claim| claim.remaining() > 0)
            .map(|claim| claim.contract)
            .collect();
        // A toll that passes to the last member changes its debtor there.
        let progress = table.carriage_progress.iter();
        let progress =
            progress.filter(|(id, record)| open.contains(id) || !record.toll_arrears.is_empty());
        let progress = progress.map(|(&id, record)| (id, record.clone())).collect();
        if open.is_empty() {
            return Self {
                progress,
                ..Self::default()
            };
        }
        // A damages payment also updates the agency that ordered the carriage.
        let agencies = table.intermediation.agencies.iter();
        let agencies = agencies.filter(|&(id, terms)| {
            open.contains(id)
                || terms
                    .transport_contract
                    .is_some_and(|id| open.contains(&id))
        });
        Self {
            shelves: of_contracts(&table.agency_shelf, &open),
            agencies: agencies.map(|(&id, terms)| (id, terms.clone())).collect(),
            progress,
            carriage: of_contracts(&table.intermediation.carriage, &open),
        }
    }

    fn put_back(&self, table: &mut ContractTable) {
        put_back(&mut table.agency_shelf, &self.shelves);
        put_back(&mut table.intermediation.agencies, &self.agencies);
        put_back(&mut table.carriage_progress, &self.progress);
        put_back(&mut table.intermediation.carriage, &self.carriage);
    }

    fn bytes(&self) -> usize {
        self.shelves.len() * size_of::<AgencyShelf>()
            + self.agencies.len() * size_of::<AgencyTerms>()
            + self.progress.len() * size_of::<CarriageProgress>()
            + self.carriage.len() * size_of::<CarriageTerms>()
    }
}

impl SettlementUndo {
    pub(super) fn begin(table: &mut ContractTable) -> Self {
        let state = &table.intermediation;
        Self {
            debts: state.debts.clone(),
            spin_off_claims: state.spin_off_claims.clone(),
            write_offs: state.liquidation_write_offs.len(),
            custody: table.custody.clone(),
            claimed: ClaimedContracts::of(table),
            partnership: table.partnership.clone(),
            exits: table.exits.clone(),
            tax: LedgerUndo::begin(&mut table.company_tax),
        }
    }

    fn apply(&self, table: &mut ContractTable) {
        let state = &mut table.intermediation;
        state.debts.clone_from(&self.debts);
        state.spin_off_claims.clone_from(&self.spin_off_claims);
        state.liquidation_write_offs.truncate(self.write_offs);
        table.custody.clone_from(&self.custody);
        self.claimed.put_back(table);
        table.partnership.clone_from(&self.partnership);
        table.exits.clone_from(&self.exits);
        self.tax.undo(&mut table.company_tax);
    }
}

fn table(component: &dyn Any) -> &ContractTable {
    component.downcast_ref().expect("the contract table")
}

fn table_mut(component: &mut dyn Any) -> &mut ContractTable {
    component.downcast_mut().expect("the contract table")
}

impl PartialUndo for SettlementUndo {
    fn bytes(&self, component: &dyn Any) -> u64 {
        let custody = &self.custody;
        let bytes = self.debts.len() * size_of::<Debt>()
            + self.spin_off_claims.len() * size_of::<SpinOffClaim>()
            + custody.claims.len() * size_of::<CustodyClaim>()
            + (custody.pending_rows.len() + custody.returns.len()) * size_of::<[i32; 7]>()
            + self.claimed.bytes()
            + self.tax.bytes(&table(component).company_tax);
        bytes as u64
    }

    fn undo(&self, component: &mut dyn Any) {
        self.apply(table_mut(component));
    }

    fn release(&self, component: &mut dyn Any) {
        LedgerUndo::release(&mut table_mut(component).company_tax);
    }

    #[cfg(feature = "testing")]
    fn undone(&self, component: &dyn Any) -> Box<dyn Component> {
        let mut table = table(component).clone();
        self.apply(&mut table);
        Box::new(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::intermediation::custody::ClaimCause;
    use crate::agents::intermediation::tax::{
        TaxAccrual, TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey, TaxQuarterKey,
    };
    use crate::agents::intermediation::{
        CarriageIntake, DebtKind, LoadingState, RiskTerms, Settlement, SettlementStatus,
    };
    use crate::stats::Account;
    use fes_core::Fx;

    const OWNER: Account = Account::Group(1);

    fn debt(kind: DebtKind, outstanding: i64) -> Debt {
        Debt {
            debtor: OWNER,
            creditor: Account::Households(0),
            currency: 0,
            kind,
            accrual_turn: 25,
            row: Some(0),
            outstanding,
        }
    }

    fn agency(transport_contract: Option<i32>) -> AgencyTerms {
        AgencyTerms {
            lot: -1,
            agent_row: 0,
            transport_contract,
            shipment: None,
            carrying_row: None,
            loading: LoadingState::Pending,
            consignor: OWNER,
            custodian: Account::Merchant(0),
            destination: 0,
            eta: 0,
            signed_turn: 0,
            end_turn: 30,
            original_units: 5,
            unit_floor: 1,
            minimum_units: 0,
            minimum_revenue: 0,
            currency: 0,
            commission_permille: 0,
            risk: RiskTerms::default(),
            penalty: 0,
            waived: false,
            excluded_weeks: Vec::new(),
            recalls: 0,
            losses: Vec::new(),
            cash_compensated_units: 0,
            sales: Vec::new(),
            commission_balance: 0,
            penalty_balance: 9,
            closed_turn: None,
            commission_since: None,
        }
    }

    fn carriage() -> CarriageTerms {
        CarriageTerms {
            shipper: OWNER,
            carrier: Account::Group(2),
            owner: OWNER,
            custodian: Account::Merchant(0),
            lot: 7,
            signed_units: 9,
            delivered_units: 0,
            losses: Vec::new(),
            allowance_units: 0,
            deadline_turn: 6,
            replacement_deadline_turn: 10,
            unit_price: 9,
            freight: 30,
            currency: 0,
            risk: RiskTerms::default(),
            replacement: None,
            penalty: 0,
            status: SettlementStatus::Open,
            settlements: Vec::new(),
            closed_turn: None,
        }
    }

    fn accrual(period: TaxPeriodKey, week: i32) -> TaxAccrual {
        TaxAccrual {
            actor: period.taxpayer,
            week,
            period,
            currency: 0,
            to_jurisdiction_raw: Fx::ONE_RAW,
            kind: TaxEntryKind::GoodsRevenue,
            amount: TaxAmount::from_coins(3),
            links: Vec::new(),
        }
    }

    fn settled_table() -> (ContractTable, [TaxPeriodKey; 2]) {
        let mut table = ContractTable::default();
        for (contract, cause) in [(7, ClaimCause::Damages), (8, ClaimCause::AgencyPenalty)] {
            let debt = debt(DebtKind::Shipper, 20);
            table.custody.add_claim(contract, cause, debt);
        }
        table.agency_shelf.insert(8, shelf());
        table.intermediation.agencies.insert(8, agency(None));
        table.intermediation.agencies.insert(9, agency(Some(7)));
        let progress = CarriageProgress::new(CarriageIntake::MarketShelf, 0, 1);
        table.carriage_progress.insert(7, progress);
        table.intermediation.carriage.insert(7, carriage());
        let state = &mut table.intermediation;
        state.debts.push(debt(DebtKind::Wage, 4));
        state.liquidation_write_offs.push(debt(DebtKind::Tax, 2));
        assert!(state.create_spin_off_claim(1, 3, 0, 50).is_some());
        let periods = [1, 2].map(|group| TaxPeriodKey {
            taxpayer: Account::Group(group),
            start_turn: 13,
        });
        let ledger = &mut table.company_tax;
        for (period, week) in periods.into_iter().zip([[24, 25], [23, 25]]) {
            let record = TaxJurisdictionPeriod {
                nation: 0,
                currency: 0,
                rate_permille: 200,
                end_turn: None,
            };
            assert!(ledger.open_period(period, record));
            let key = TaxQuarterKey { quarter: 1, period };
            ledger
                .quarter_payments
                .entry(key)
                .or_default()
                .advances_paid = 5;
            for week in week {
                assert!(ledger.accrue(accrual(period, week)));
            }
        }
        assert!(ledger.accrue(accrual(periods[0], 25)));
        (table, periods)
    }

    fn shelf() -> AgencyShelf {
        AgencyShelf {
            good: 0,
            arrived: None,
            returned: 0,
            storage_withheld: 0,
            reimbursement_due: 6,
            reimbursement_paid: 0,
        }
    }

    /// Writes each part the way a closing settlement does.
    fn settle(table: &mut ContractTable, [closing, kept]: [TaxPeriodKey; 2]) {
        let state = &mut table.intermediation;
        state.debts.clear();
        state.debts.push(debt(DebtKind::Tax, 1));
        state.spin_off_claims.get_mut(&1).unwrap().closed = true;
        state
            .liquidation_write_offs
            .push(debt(DebtKind::SpinOff, 50));
        state.agencies.get_mut(&8).unwrap().penalty_balance = 0;
        state.agencies.get_mut(&9).unwrap().cash_compensated_units = 2;
        let terms = state.carriage.get_mut(&7).unwrap();
        terms.settlements.push(Settlement {
            turn: 26,
            currency: 0,
            units: 0,
            payment: 0,
            refund: 0,
            damages: 20,
            penalty: 0,
        });
        table.carriage_progress.get_mut(&7).unwrap().damages_paid = 20;
        table.agency_shelf.get_mut(&8).unwrap().reimbursement_paid = 6;
        for claim in &mut table.custody.claims {
            claim.paid = 20;
        }
        let ledger = &mut table.company_tax;
        let key = TaxQuarterKey {
            quarter: 1,
            period: closing,
        };
        ledger.quarter_payments.get_mut(&key).unwrap().assessment = Some(2);
        assert!(ledger.accrue(accrual(kept, 26)));
        ledger.retain_accruals(|entry| entry.period != closing || entry.week > 25);
        assert!(ledger.accrue(accrual(closing, 26)));
    }

    #[test]
    fn the_undo_puts_back_each_part_a_settlement_writes() {
        let (mut table, periods) = settled_table();
        let start = table.clone();
        let undo = SettlementUndo::begin(&mut table);
        settle(&mut table, periods);
        assert_eq!(table.company_tax.accruals().len(), 4);
        assert!(undo.bytes(&table) > 0);
        let mut settled = table.clone();
        undo.apply(&mut table);
        assert!(table == start);

        // Released, the settled table keeps its writes and takes a new undo.
        undo.release(&mut settled);
        let kept = settled.clone();
        assert!(kept != start);
        SettlementUndo::begin(&mut settled).apply(&mut settled);
        assert!(settled == kept);
    }
}
