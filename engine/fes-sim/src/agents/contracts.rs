//! Standing supply contracts and the versioned intermediation extension.
mod rows;
use super::cargo::{merchant_holder, TitledCargoLot};
use super::columns::{read_col, read_list, write_col};
use super::intermediation::carriage::settlement::deadline_damages;
use super::intermediation::interest::{owable, MOST_OWED};
use super::intermediation::partnership::PartnershipBook;
use super::intermediation::relocation::Relocations;
use super::intermediation::tax::CompanyTaxLedger;
use super::intermediation::{
    read_count, AgencyShelf, AggregateCarriage, CarriageAssignment, CarriageProgress, Debt,
    DebtKind, Dismissal, IntermediationState, LateLiability, SettlementStatus, Wire,
};
use super::merchants::exits::ExitBook;
use crate::stats::Account;
use crate::world::{Component, PartialUndo, RollbackRegion};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
pub(crate) use rows::FacilityRefs;
use std::collections::BTreeMap;

pub(crate) mod finished;
mod settlement_undo;

const BOOKS_VERSION: i32 = 20;
const BEFORE_PLOTS: i32 = 19;
/// The parts of the company tax were kept in millionths.
const BEFORE_WALLS: i32 = 18;
/// Before the parts of the company tax that discontent cities let collect.
const BEFORE_TAX_PARTS: i32 = 16;
/// The oldest version read: an older section is refused, not converted (pre-release rule).
const BEFORE_LATE_WEEKS: i32 = 15;

/// The standing supply columns preserve the existing wire layout.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContractTable {
    pub seller: Vec<i32>,
    pub buyer: Vec<i32>,
    pub from_cell: Vec<i32>,
    pub to_cell: Vec<i32>,
    pub from_node: Vec<i32>,
    pub to_node: Vec<i32>,
    pub quantity: Vec<i32>,
    pub unit_price: Vec<i64>,
    pub end_turn: Vec<i32>,
    pub prepaid: Vec<i64>,
    pub undelivered: Vec<i64>,
    pub intermediation: IntermediationState,
    /// Detailed route assignment and deadline valuation, keyed by carriage contract ID.
    pub detailed_carriage: BTreeMap<i32, CarriageAssignment>,
    /// Executable carriage consignments. Older detailed assignments can lack this extension.
    pub carriage_progress: BTreeMap<i32, CarriageProgress>,
    /// Signed aggregate consignments share the carriage terms and have independent routes.
    pub aggregate_carriage: BTreeMap<i32, AggregateCarriage>,
    /// Freight already accrued but still unpaid, keyed by dispatch ID.
    pub(crate) earned_freight_unpaid: BTreeMap<i32, i64>,
    /// Tax evidence, attached separately so legacy contract bodies retain their wire layout.
    pub company_tax: CompanyTaxLedger,
    pub(crate) relocations: Relocations,
    pub(crate) agency_shelf: BTreeMap<i32, AgencyShelf>,
    pub(crate) custody: super::intermediation::custody::CustodyLedger,
    pub(crate) dismissals: BTreeMap<i32, Dismissal>,
    pub(crate) partnership: PartnershipBook,
    pub(crate) exits: ExitBook,
    // During restore only. WorldState attaches these to the physical lots in agents.cargo.
    pub(crate) loaded_titles: Vec<TitledCargoLot>,
}

impl ContractTable {
    pub fn count(&self) -> usize {
        self.seller.len()
    }

    /// Whether `account` still owes or is owed coins under any agreement, ended or not.
    pub(crate) fn has_open_claim(&self, account: Account) -> bool {
        self.has_claim(account, false)
    }

    pub(crate) fn has_retained_claim(&self, account: Account) -> bool {
        self.has_claim(account, true)
    }

    fn has_claim(&self, account: Account, passing_debts: bool) -> bool {
        let names = |debt: &Debt| [debt.debtor, debt.creditor].contains(&account);
        let stays = |debt: &Debt| {
            debt.outstanding > 0
                && (debt.creditor == account || (!passing_debts && debt.debtor == account))
        };
        let mut tolls = self
            .carriage_progress
            .values()
            .flat_map(|progress| &progress.toll_arrears);
        let mut claims = self.custody.claims.iter();
        let mut debts = self.intermediation.debts.iter();
        debts.any(stays)
            || tolls.any(|toll| stays(&toll.debt))
            || claims.any(|claim| claim.remaining() > 0 && names(&claim.debt))
    }

    pub fn remove_row_swap_back(&mut self, row: usize) {
        self.seller.swap_remove(row);
        self.buyer.swap_remove(row);
        self.from_cell.swap_remove(row);
        self.to_cell.swap_remove(row);
        self.from_node.swap_remove(row);
        self.to_node.swap_remove(row);
        self.quantity.swap_remove(row);
        self.unit_price.swap_remove(row);
        self.end_turn.swap_remove(row);
        self.prepaid.swap_remove(row);
        self.undelivered.swap_remove(row);
        self.intermediation.supply_ids.swap_remove(row);
    }

    fn write_supply(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        write_col(writer, &self.seller);
        write_col(writer, &self.buyer);
        write_col(writer, &self.from_cell);
        write_col(writer, &self.to_cell);
        write_col(writer, &self.from_node);
        write_col(writer, &self.to_node);
        write_col(writer, &self.quantity);
        write_col(writer, &self.unit_price);
        write_col(writer, &self.end_turn);
        write_col(writer, &self.prepaid);
        write_col(writer, &self.undelivered);
    }

    fn read_supply(&mut self, reader: &mut DotNetReader) -> Result<(), IoError> {
        read_list(reader, &mut self.seller)?;
        let count = self.count();
        macro_rules! column {
            ($($field:ident),+) => {
                $(self.$field.resize(count, 0);
                read_col(reader, &mut self.$field)?;)+
            };
        }
        column!(
            buyer, from_cell, to_cell, from_node, to_node, quantity, unit_price, end_turn, prepaid
        );
        self.undelivered.resize(count, 0);
        read_col(reader, &mut self.undelivered)
    }

    fn read_finance(&mut self, reader: &mut DotNetReader) -> Result<(), IoError> {
        self.earned_freight_unpaid = CarriageProgress::read_unpaid_freight(reader)?;
        let allotment = reader.read_bool()?;
        self.company_tax = CompanyTaxLedger::read_extension(reader, allotment)?;
        self.relocations = Relocations::read(reader)?;
        self.partnership = PartnershipBook::read_all(reader)?;
        self.exits = ExitBook::read_all(reader)?;
        Ok(())
    }

    pub(crate) fn write_with_titles(
        &self,
        writer: &mut DotNetWriter<Vec<u8>>,
        titles: &[TitledCargoLot],
    ) {
        self.write_supply(writer);
        self.intermediation.write_extension(writer);
        writer
            .write_i32(i32::try_from(titles.len()).expect("saved title count"))
            .unwrap();
        for title in titles {
            title.write(writer);
            writer.write_u8(u8::from(title.replacement)).unwrap();
        }
        CarriageAssignment::write_all(&self.detailed_carriage, writer);
        CarriageProgress::write_all(&self.carriage_progress, writer);
        AggregateCarriage::write_all(&self.aggregate_carriage, writer);
        AgencyShelf::write_all(&self.agency_shelf, writer);
        self.custody.write_all(writer);
        Dismissal::write_all(&self.dismissals, writer);
        self.intermediation.write_succession(writer);
        CarriageProgress::write_unpaid_freight(&self.earned_freight_unpaid, writer);
        writer
            .write_bool(self.company_tax.has_allotment_state())
            .unwrap();
        self.company_tax.write_extension(writer);
        self.relocations.write(writer);
        self.partnership.write_all(writer);
        self.exits.write_all(writer);
        self.write_late_weeks(writer);
        self.company_tax.write_parts(writer);
        self.exits.estates.write_plots(writer);
    }

    fn write_late_weeks(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        let progress = self.carriage_progress.iter();
        let carriages: BTreeMap<i32, LateLiability> = progress
            .filter_map(|(&id, progress)| Some((id, progress.late_liability?)))
            .collect();
        carriages.write(writer);
    }

    fn read_late_weeks(&mut self, reader: &mut DotNetReader) -> Result<(), IoError> {
        for (id, late) in BTreeMap::<i32, LateLiability>::read(reader)? {
            let progress = self.carriage_progress.get_mut(&id);
            progress.ok_or(IoError::InvalidLength)?.late_liability = Some(late);
        }
        Ok(())
    }

    fn read_titles(reader: &mut DotNetReader) -> Result<Vec<TitledCargoLot>, IoError> {
        (0..read_count(reader)?)
            .map(|_| {
                let mut lot = TitledCargoLot::read(reader)?;
                lot.replacement = match reader.read_u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(IoError::InvalidLength),
                };
                Ok(lot)
            })
            .collect()
    }

    fn valid_assignments(&self) -> bool {
        let mut active_destinations = BTreeMap::new();
        for (&id, assignment) in &self.detailed_carriage {
            let Some(terms) = self.intermediation.carriage.get(&id) else {
                return false;
            };
            if assignment.row < 0
                || assignment.destination < 0
                || assignment.good < 0
                || !(0..=MOST_OWED).contains(&terms.freight)
                || assignment.deadline_value.as_ref().is_some_and(|value| {
                    let most = deadline_damages(terms.signed_units, value);
                    value.currency < 0
                        || value.to_principal_raw <= 0
                        || most.is_none_or(|damages| damages > MOST_OWED)
                })
                || assignment
                    .replacement_losses
                    .iter()
                    .any(|loss| loss.units <= 0)
            {
                return false;
            }
            if terms.status != SettlementStatus::Closed
                && !self.aggregate_carriage.contains_key(&id)
                && active_destinations
                    .insert(assignment.row, assignment.destination)
                    .is_some_and(|old| old != assignment.destination)
            {
                return false;
            }
        }
        let mut carriages = self.intermediation.carriage.values();
        carriages.all(|terms| (0..=MOST_OWED).contains(&terms.penalty))
            && self.valid_carriage_progress()
            && self.valid_aggregate_shipments()
            && self
                .loaded_titles
                .iter()
                .all(|lot| self.valid_carriage_title(lot))
    }

    fn valid_carriage_progress(&self) -> bool {
        let mut dispatches = std::collections::BTreeSet::new();
        self.aggregate_carriage.iter().all(|(&id, shipment)| {
            shipment.origin >= 0
                && shipment.source_holder >= 0
                && shipment.replacement_ready.is_none_or(|turn| turn >= 0)
                && self.carriage_progress.contains_key(&id)
        }) && self.carriage_progress.iter().all(|(&id, progress)| {
            self.detailed_carriage.contains_key(&id)
                && [progress.dispatch, progress.replacement_dispatch]
                    .into_iter()
                    .all(|dispatch| {
                        (0..self.intermediation.next_contract_id).contains(&dispatch)
                            && dispatches.insert(dispatch)
                    })
                && progress.fault_weeks >= 0
                && progress.toll_arrears.iter().all(|arrear| {
                    [progress.dispatch, progress.replacement_dispatch].contains(&arrear.dispatch)
                        && arrear.debt.kind == DebtKind::Toll
                        && owable(arrear.debt.outstanding)
                        && arrear.debt.currency >= 0
                })
                && [
                    progress.original_paid,
                    progress.original_refunded,
                    progress.penalties_paid,
                    progress.damages_paid,
                ]
                .into_iter()
                .all(|amount| amount >= 0)
                && progress
                    .late_liability
                    .is_none_or(|late| self.valid_late_liability(id, progress, late))
                && self.valid_unpaid_freight(id, progress)
        }) && self
            .earned_freight_unpaid
            .keys()
            .all(|dispatch| dispatches.contains(dispatch))
    }

    /// An open carriage settles its liability once nothing of it is held any more.
    fn valid_late_liability(
        &self,
        id: i32,
        progress: &CarriageProgress,
        late: LateLiability,
    ) -> bool {
        let terms = &self.intermediation.carriage[&id];
        let value = self.detailed_carriage[&id].deadline_value.as_ref();
        let mut titles = self.loaded_titles.iter();
        let (damages, penalty) = terms.unpaid_liability(value, progress);
        let fits = |principal: i64, interest: i64| {
            interest >= 0 && principal.saturating_add(interest) <= MOST_OWED
        };
        terms.status != SettlementStatus::Closed
            && late.since >= 0
            && !titles.any(|lot| lot.contract_id == Some(id))
            && fits(damages, late.damages_interest)
            && fits(penalty, late.penalty_interest)
    }

    /// Whether every late liability is of `week` or before.
    pub(crate) fn late_by(&self, week: i32) -> bool {
        let mut progress = self.carriage_progress.values();
        progress.all(|progress| {
            progress
                .late_liability
                .is_none_or(|late| late.since <= week)
        })
    }

    /// An unpaid commission is a debt since version 16; before, it was a balance of its agency.
    fn valid_commissions(&self, version: i32) -> bool {
        let older = version <= BEFORE_LATE_WEEKS;
        let mut agencies = self.intermediation.agencies.values();
        let mut debts = self.intermediation.debts.iter();
        agencies.all(|terms| match terms.commission_balance {
            0 => true,
            balance => older && owable(balance),
        }) && !(older && debts.any(|debt| debt.kind == DebtKind::Commission))
    }

    fn valid_unpaid_freight(&self, id: i32, progress: &CarriageProgress) -> bool {
        let terms = &self.intermediation.carriage[&id];
        let remaining = |principal: i64, paid: i64, refunded: i64| {
            principal.saturating_sub(paid).saturating_sub(refunded)
        };
        let original = remaining(
            terms.freight,
            progress.original_paid,
            progress.original_refunded,
        );
        let replacement = terms.replacement.as_ref().map_or(0, |extra| {
            remaining(
                extra.freight_deposited,
                extra.freight_paid,
                extra.freight_refunded,
            )
        });
        [
            (progress.dispatch, original),
            (progress.replacement_dispatch, replacement),
        ]
        .into_iter()
        .all(|(dispatch, limit)| {
            self.earned_freight_unpaid
                .get(&dispatch)
                .is_none_or(|amount| {
                    (terms.status != SettlementStatus::Closed
                        || self.custody.returns.contains_key(&id))
                        && (1..=limit).contains(amount)
                })
        })
    }

    fn valid_carriage_title(&self, lot: &TitledCargoLot) -> bool {
        let Some((id, assignment)) = lot.contract_id.and_then(|id| {
            self.detailed_carriage
                .get(&id)
                .map(|assignment| (id, assignment))
        }) else {
            return !lot.replacement;
        };
        let terms = &self.intermediation.carriage[&id];
        let owner = if lot.replacement {
            terms
                .replacement
                .as_ref()
                .map(|replacement| replacement.owner)
        } else {
            Some(terms.owner)
        };
        let source = self
            .aggregate_carriage
            .get(&id)
            .filter(|_| !lot.replacement && !self.carriage_progress[&id].departed)
            .map(|load| load.source_holder);
        let correct_holder = source.map_or_else(
            || lot.holder.checked_sub(merchant_holder(0)) == Some(assignment.row),
            |source| lot.holder == source,
        );
        correct_holder && lot.good == assignment.good && Some(lot.owner) == owner
    }

    fn valid_aggregate_shipments(&self) -> bool {
        self.intermediation
            .shipments
            .iter()
            .all(|(&dispatch, shipment)| {
                let id = shipment.contract;
                if !self.aggregate_carriage.contains_key(&id) {
                    return true;
                }
                let progress = &self.carriage_progress[&id];
                let terms = &self.intermediation.carriage[&id];
                let owner = if dispatch == progress.dispatch && progress.departed {
                    Some(terms.owner)
                } else if dispatch == progress.replacement_dispatch && progress.replacement_departed
                {
                    terms.replacement.as_ref().map(|extra| extra.owner)
                } else {
                    None
                };
                Some(shipment.owner) == owner
                    && shipment.lot == terms.lot
                    && shipment.carrying_row == self.detailed_carriage[&id].row
                    && shipment.dispatch_turn < shipment.arrival_turn
                    && shipment.units >= 0
                    && shipment.loss_applied >= 0
                    && (0..=shipment.weight).contains(&shipment.reserved_capacity)
            })
    }
}

impl Component for ContractTable {
    fn key(&self) -> &'static str {
        "agents.contracts"
    }

    fn version(&self) -> i32 {
        BOOKS_VERSION
    }

    fn reads_version(&self, version: i32) -> bool {
        (BEFORE_LATE_WEEKS..=BOOKS_VERSION).contains(&version)
    }

    fn write(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        self.write_with_titles(writer, &self.loaded_titles);
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        (region == RollbackRegion::Settlement)
            .then(|| Box::new(settlement_undo::SettlementUndo::begin(self)) as Box<dyn PartialUndo>)
    }

    fn read(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !self.reads_version(version) {
            return Err(IoError::InvalidLength);
        }
        let mut table = Self::default();
        table.read_supply(reader)?;
        table.intermediation = IntermediationState::read_extension(reader, table.count())?;
        table.loaded_titles = Self::read_titles(reader)?;
        table.detailed_carriage = CarriageAssignment::read_all(reader)?;
        table.carriage_progress = CarriageProgress::read_all(reader)?;
        table.aggregate_carriage = AggregateCarriage::read_all(reader)?;
        table.read_agency_shelf(reader)?;
        table.custody = super::intermediation::custody::CustodyLedger::read_all(reader)?;
        table.dismissals = Dismissal::read_all(reader)?;
        table.intermediation.read_succession(reader)?;
        table.read_finance(reader)?;
        if version > BEFORE_LATE_WEEKS {
            table.read_late_weeks(reader)?;
        }
        if version > BEFORE_TAX_PARTS {
            let in_millionths = version <= BEFORE_WALLS;
            table.company_tax.read_parts(reader, in_millionths)?;
        }
        if version > BEFORE_PLOTS {
            table.exits.estates.read_plots(reader)?;
        }
        if reader.remaining() != 0
            || (!table.custody.is_empty() && !table.custody.valid(&table))
            || !table.valid_assignments()
            || !table.valid_commissions(version)
            || table
                .loaded_titles
                .iter()
                .filter_map(|lot| lot.contract_id)
                .any(|id| !table.intermediation.has_contract(id))
        {
            return Err(IoError::InvalidLength);
        }
        *self = table;
        Ok(())
    }
}

impl ContractTable {
    fn read_agency_shelf(&mut self, reader: &mut DotNetReader) -> Result<(), IoError> {
        let shelf = AgencyShelf::read_all(reader)?;
        if shelf.len() != self.intermediation.agencies.len()
            || shelf
                .keys()
                .any(|id| !self.intermediation.agencies.contains_key(id))
        {
            return Err(IoError::InvalidLength);
        }
        self.agency_shelf = shelf;
        Ok(())
    }
}

#[cfg(test)]
#[path = "contracts/contracts_tests.rs"]
pub(crate) mod tests;
