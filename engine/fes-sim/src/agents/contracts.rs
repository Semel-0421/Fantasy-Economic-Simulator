//! Standing supply contracts and the versioned intermediation extension.
use super::cargo::{merchant_holder, TitledCargoLot};
use super::columns::{read_col, read_list, write_col};
use super::intermediation::relocation::Relocations;
use super::intermediation::tax::CompanyTaxLedger;
use super::intermediation::{
    read_count, AgencyShelf, AggregateCarriage, CarriageAssignment, CarriageProgress, Debt,
    Dismissal, IntermediationState, SettlementStatus, SupplyTerms,
};
use crate::stats::Account;
use crate::world::{Component, PartialUndo, RollbackRegion};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

mod settlement_undo;

const TITLE_VERSION: i32 = 4;
const DETAILED_VERSION: i32 = 5;
const AGGREGATE_VERSION: i32 = 6;
const BOOKS_VERSION: i32 = 7;
const CUSTODY_VERSION: i32 = 9;
const DISMISSAL_VERSION: i32 = 10;
pub(super) const SUCCESSION_VERSION: i32 = 11;
pub(super) const TAX_ALLOTMENT_VERSION: i32 = 12;
const RELOCATION_VERSION: i32 = 13;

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
    // During restore only. WorldState attaches these to the physical lots in agents.cargo.
    pub(crate) loaded_titles: Vec<TitledCargoLot>,
}

impl ContractTable {
    pub fn count(&self) -> usize {
        self.seller.len()
    }

    /// Whether `account` still owes or is owed coins under any agreement, ended or not.
    pub(crate) fn has_open_claim(&self, account: Account) -> bool {
        let names = |debt: &Debt| [debt.debtor, debt.creditor].contains(&account);
        let mut tolls = self
            .carriage_progress
            .values()
            .flat_map(|progress| &progress.toll_arrears);
        let mut claims = self.custody.claims.iter();
        let mut debts = self.intermediation.debts.iter();
        debts.any(|debt| debt.outstanding > 0 && names(debt))
            || tolls.any(|toll| toll.debt.outstanding > 0 && names(&toll.debt))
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

    fn read_supply(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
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
        self.undelivered.clear();
        self.undelivered.resize(count, 0);
        if version >= 3 {
            read_col(reader, &mut self.undelivered)?;
        }
        Ok(())
    }

    fn read_finance(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        self.earned_freight_unpaid = CarriageProgress::read_unpaid_freight(reader)?;
        let has_relocation = version == RELOCATION_VERSION;
        let tax_version = if !has_relocation {
            version
        } else if reader.read_bool()? {
            TAX_ALLOTMENT_VERSION
        } else {
            SUCCESSION_VERSION
        };
        self.company_tax = CompanyTaxLedger::read_extension(reader, tax_version)?;
        if has_relocation {
            self.relocations = Relocations::read(reader)?;
        }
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
        if !self.relocations.is_empty() {
            writer
                .write_bool(self.company_tax.has_allotment_state())
                .unwrap();
        }
        self.company_tax.write_extension(writer);
        if !self.relocations.is_empty() {
            self.relocations.write(writer);
        }
    }

    fn read_titles(
        reader: &mut DotNetReader,
        version: i32,
    ) -> Result<Vec<TitledCargoLot>, IoError> {
        (0..read_count(reader)?)
            .map(|_| {
                let mut lot = TitledCargoLot::read(reader)?;
                if version >= DETAILED_VERSION {
                    lot.replacement = match reader.read_u8()? {
                        0 => false,
                        1 => true,
                        _ => return Err(IoError::InvalidLength),
                    };
                }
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
                || assignment.deadline_value.as_ref().is_some_and(|value| {
                    value.unit_price < 0 || value.currency < 0 || value.to_principal_raw <= 0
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
        self.valid_carriage_progress()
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
                        && arrear.debt.kind == super::intermediation::DebtKind::Toll
                        && arrear.debt.outstanding > 0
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
                && self.valid_unpaid_freight(id, progress)
        }) && self
            .earned_freight_unpaid
            .keys()
            .all(|dispatch| dispatches.contains(dispatch))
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
        if !self.relocations.is_empty() {
            RELOCATION_VERSION
        } else if self.company_tax.has_allotment_state() {
            TAX_ALLOTMENT_VERSION
        } else {
            SUCCESSION_VERSION
        }
    }

    fn write(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        self.write_with_titles(writer, &self.loaded_titles);
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        (region == RollbackRegion::Settlement)
            .then(|| Box::new(settlement_undo::SettlementUndo::begin(self)) as Box<dyn PartialUndo>)
    }

    fn read(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        // Version 8 did not identify the agency's signing row.
        if !(1..=BOOKS_VERSION).contains(&version)
            && !(CUSTODY_VERSION..=RELOCATION_VERSION).contains(&version)
        {
            return Err(IoError::InvalidLength);
        }
        let mut table = Self::default();
        table.read_supply(reader, version)?;
        if version >= TITLE_VERSION {
            table.intermediation = IntermediationState::read_extension(reader, table.count())?;
            table.loaded_titles = Self::read_titles(reader, version)?;
            if version >= DETAILED_VERSION {
                table.detailed_carriage = CarriageAssignment::read_all(reader)?;
                table.carriage_progress = Self::read_progress(reader, version)?;
            }
            if version >= AGGREGATE_VERSION {
                table.aggregate_carriage = AggregateCarriage::read_all(reader)?;
            }
            if version >= CUSTODY_VERSION {
                table.read_agency_shelf(reader)?;
                table.custody = super::intermediation::custody::CustodyLedger::read_all(reader)?;
            }
            if version >= DISMISSAL_VERSION {
                table.dismissals = Dismissal::read_all(reader, version == DISMISSAL_VERSION)?;
            }
            if version >= SUCCESSION_VERSION {
                table.intermediation.read_succession(reader)?;
            }
            if version >= BOOKS_VERSION {
                table.read_finance(reader, version)?;
            }
            if reader.remaining() != 0
                || (version < CUSTODY_VERSION && !table.intermediation.agencies.is_empty())
                || (!table.custody.is_empty() && !table.custody.valid(&table))
                || (version == AGGREGATE_VERSION && table.aggregate_carriage.is_empty())
                || (version == BOOKS_VERSION
                    && table.company_tax.is_empty()
                    && table.earned_freight_unpaid.is_empty())
                || ((DETAILED_VERSION..BOOKS_VERSION).contains(&version)
                    && table.detailed_carriage.is_empty())
                || (version >= DETAILED_VERSION && !table.valid_assignments())
                || table
                    .loaded_titles
                    .iter()
                    .filter_map(|lot| lot.contract_id)
                    .any(|id| !table.intermediation.has_contract(id))
            {
                return Err(IoError::InvalidLength);
            }
        } else {
            for _ in 0..table.count() {
                let state = &mut table.intermediation;
                let id = state.allocate_contract_id();
                state.supply_ids.push(id);
                state.supply.insert(
                    id,
                    SupplyTerms {
                        pending_legacy_close: true,
                        ..SupplyTerms::default()
                    },
                );
            }
        }
        *self = table;
        Ok(())
    }
}

impl ContractTable {
    #[cfg(test)]
    pub(super) fn legacy_fixture(&self, version: i32) -> Vec<u8> {
        assert!(matches!(version, TITLE_VERSION | AGGREGATE_VERSION));
        let mut writer = DotNetWriter::new(Vec::new());
        self.write_supply(&mut writer);
        self.intermediation.write_extension(&mut writer);
        writer.write_i32(0).unwrap(); // No titles in these test fixtures.
        if version == AGGREGATE_VERSION {
            CarriageAssignment::write_all(&self.detailed_carriage, &mut writer);
            if !self.carriage_progress.is_empty() {
                CarriageProgress::write_all(&self.carriage_progress, &mut writer);
            }
            AggregateCarriage::write_all(&self.aggregate_carriage, &mut writer);
        }
        writer.into_inner()
    }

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

    fn read_progress(
        reader: &mut DotNetReader,
        version: i32,
    ) -> Result<BTreeMap<i32, CarriageProgress>, IoError> {
        if version >= BOOKS_VERSION {
            return CarriageProgress::read_all(reader);
        }
        if reader.remaining() == 0 {
            return Ok(BTreeMap::new());
        }
        let progress = CarriageProgress::read_all(reader)?;
        if progress.is_empty() {
            return Err(IoError::InvalidLength);
        }
        Ok(progress)
    }
}

#[cfg(test)]
#[path = "contracts/contracts_tests.rs"]
mod tests;
