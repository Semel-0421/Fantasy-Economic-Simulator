//! Standing supply contracts and the versioned intermediation extension.
use super::cargo::{merchant_holder, TitledCargoLot};
use super::columns::{read_col, read_list, write_col};
use super::intermediation::tax::CompanyTaxLedger;
use super::intermediation::{
    read_count, AgencyShelf, AggregateCarriage, CarriageAssignment, CarriageProgress, Dismissal,
    IntermediationState, SettlementStatus, SupplyTerms,
};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

const TITLE_VERSION: i32 = 4;
const DETAILED_VERSION: i32 = 5;
const AGGREGATE_VERSION: i32 = 6;
const BOOKS_VERSION: i32 = 7;
const CUSTODY_VERSION: i32 = 9;
const DISMISSAL_VERSION: i32 = 10;
pub(super) const SUCCESSION_VERSION: i32 = 11;
pub(super) const TAX_ALLOTMENT_VERSION: i32 = 12;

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
        // The company-tax extension decodes its optional fields through section end.
        self.company_tax.write_extension(writer);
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
        if self.company_tax.has_allotment_state() {
            TAX_ALLOTMENT_VERSION
        } else {
            SUCCESSION_VERSION
        }
    }

    fn write(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        self.write_with_titles(writer, &self.loaded_titles);
    }

    fn read(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        // Version 8 did not identify the agency's signing row.
        if !(1..=BOOKS_VERSION).contains(&version)
            && !(CUSTODY_VERSION..=TAX_ALLOTMENT_VERSION).contains(&version)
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
                table.earned_freight_unpaid = CarriageProgress::read_unpaid_freight(reader)?;
                table.company_tax = CompanyTaxLedger::read_extension(reader, version)?;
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
mod tests {
    use super::*;
    use crate::agents::intermediation::{
        set_member_group, CarriageTerms, DebtKind, Escrow, RiskTerms, Settlement, SettlementStatus,
        Shipment,
    };
    use crate::agents::{AgentTable, CargoTable, GroupTable};
    use crate::stats::{transfer, Account, TransferKind};
    use crate::world::{node_currency, NodeTable};
    use crate::{SimClock, Simulation};

    fn legacy_supply_payload() -> Vec<u8> {
        let mut legacy = DotNetWriter::new(Vec::new());
        for column in [0, 1, 0, 1, 0, 1, 10] {
            super::super::columns::write_col(&mut legacy, &[column]);
        }
        super::super::columns::write_col(&mut legacy, &[12_i64]);
        super::super::columns::write_col(&mut legacy, &[4]);
        super::super::columns::write_col(&mut legacy, &[48_i64]);
        super::super::columns::write_col(&mut legacy, &[2_i64]);
        legacy.into_inner()
    }

    #[test]
    fn legacy_supply_row_keeps_its_advance_when_saved_in_the_current_format() {
        let mut migrated = ContractTable::default();
        migrated
            .read(&mut DotNetReader::new(&legacy_supply_payload()), 3)
            .unwrap();
        assert_eq!(migrated.prepaid, [48]);
        assert_eq!(migrated.undelivered, [2]);
        assert!(migrated.intermediation.supply[&0].pending_legacy_close);

        let mut current = DotNetWriter::new(Vec::new());
        migrated.write(&mut current);
        let bytes = current.into_inner();
        let mut restored = ContractTable::default();
        restored
            .read(&mut DotNetReader::new(&bytes), migrated.version())
            .unwrap();
        assert_eq!(restored, migrated);
    }

    #[test]
    fn succession_reload_preserves_the_principal_and_previous_regime() {
        use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
        use crate::agents::intermediation::TaxRegime::{Annual, Quarterly};

        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        world.journal.clear();
        world.get_mut::<SimClock>().turn = 52;
        let groups = world.get_mut::<GroupTable>();
        let home = groups.node[0];
        let creditor = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
        let debtor = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        let claim_id = state
            .create_spin_off_claim(debtor, creditor, 0, 105)
            .unwrap();
        let claim = state.spin_off_claims.get_mut(&debtor).unwrap();
        assert_eq!(claim.quarterly_due(2, 40, 35), 35);
        assert!(claim.service_quarter(2, 35));
        assert!(state.record_regime_boundary(debtor, 26, Annual, Quarterly));
        assert!(state.record_regime_boundary(debtor, 52, Quarterly, Annual));

        let original_save = sim.save();
        let mut restored = reload(&sim, &original_save);
        assert_eq!(restored.save(), original_save);
        let world = &mut restored.context_mut().world;
        assert!(world.journal.records().is_empty());
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        assert_eq!(state.regime_at(debtor, 25), Some(Annual));
        assert_eq!(state.regime_at(debtor, 26), Some(Quarterly));
        assert_eq!(state.regime_at(debtor, 51), Some(Quarterly));
        assert_eq!(state.regime_at(debtor, 52), Some(Annual));
        assert_eq!(state.regime_at(creditor, 52), None);
        assert!(state.allocate_contract_id() > claim_id);
        let claim = state.spin_off_claims.get_mut(&debtor).unwrap();
        assert_eq!(claim.id, claim_id);
        assert_eq!(
            (claim.creditor, claim.debtor, claim.currency),
            (creditor, debtor, 0)
        );
        assert_eq!(claim.last_serviced_quarter, Some(2));
        assert_eq!(claim.quarterly_due(2, 100, 100), 0);
        assert!(!claim.service_quarter(2, 35));
        assert_eq!(claim.quarterly_due(3, -1, 100), 0);
        let set_off = claim.set_off(20);
        let closing_payment = claim.closing_due(26);
        assert!(claim.record_closing_payment(closing_payment));
        let write_off = claim.write_off();
        assert_eq!((set_off, closing_payment, write_off), (20, 26, 24));
        assert_eq!(
            claim.original_principal - 35 - set_off - closing_payment - write_off,
            0
        );
        assert_eq!(claim.outstanding_principal, 0);
        assert!(claim.closed);
        assert_eq!(claim.write_off(), 0);

        let final_save = restored.save();
        let closed = reload(&restored, &final_save);
        assert_eq!(closed.save(), final_save);
        assert!(closed.world().journal.records().is_empty());
    }

    #[test]
    fn version_ten_dismissals_load_without_succession_data() {
        let mut table = ContractTable::default();
        table.dismissals.insert(
            0,
            Dismissal {
                employer: 1,
                weeks: 1,
                last_week: 0,
                reserve_only_weeks: 0,
                trigger: None,
                pending: false,
            },
        );
        let mut writer = DotNetWriter::new(Vec::new());
        table.write_supply(&mut writer);
        table.intermediation.write_extension(&mut writer);
        writer.write_i32(0).unwrap(); // Titles.
        CarriageAssignment::write_all(&table.detailed_carriage, &mut writer);
        CarriageProgress::write_all(&table.carriage_progress, &mut writer);
        AggregateCarriage::write_all(&table.aggregate_carriage, &mut writer);
        AgencyShelf::write_all(&table.agency_shelf, &mut writer);
        table.custody.write_all(&mut writer);
        Dismissal::write_all(&table.dismissals, &mut writer);
        CarriageProgress::write_unpaid_freight(&table.earned_freight_unpaid, &mut writer);
        for _ in 0..5 {
            writer.write_i32(0).unwrap(); // The five legacy company-tax collections.
        }
        let bytes = writer.into_inner();

        let mut restored = ContractTable::default();
        restored
            .read(&mut DotNetReader::new(&bytes), DISMISSAL_VERSION)
            .unwrap();
        assert_eq!(restored, table);
        assert!(restored.intermediation.spin_off_claims.is_empty());
        assert!(restored.intermediation.pending_company_exits.is_empty());
        assert!(restored.intermediation.company_estates.is_empty());
        assert_eq!(restored.intermediation.regime_at(1, 13), None);
        assert_eq!(restored.version(), SUCCESSION_VERSION);
    }

    #[test]
    fn succession_reload_rejects_a_claim_with_an_unknown_currency() {
        let mut sim = crate::stats::journal_tests::fixture();
        let state = &mut sim
            .context_mut()
            .world
            .get_mut::<ContractTable>()
            .intermediation;
        assert!(state.create_spin_off_claim(1, 0, i32::MAX, 105).is_some());
        let bytes = sim.save();
        assert!(matches!(
            Simulation::load(
                (*sim.context().services.database).clone(),
                (*sim.context().services.map).clone(),
                &bytes,
            ),
            Err(crate::SimError::Invalid(message)) if message == "invalid saved succession account"
        ));
    }

    #[test]
    fn company_departures_reload_with_their_receivers_and_validate_membership() {
        use crate::agents::groups::{KIND_CARRIER, KIND_PRIVATE_ENTERPRISE};
        use crate::agents::intermediation::{
            set_opening_member_group, CompanyEstate, PendingCompanyExit,
        };

        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        let groups = world.get_mut::<GroupTable>();
        let home = groups.node[0];
        let receiver = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
        let company = groups.add(KIND_CARRIER, home, -1, 0, false);
        let estate = groups.add(KIND_CARRIER, home, -1, 0, false);
        world.get_mut::<SimClock>().turn = crate::clock::WEEKS_PER_QUARTER;
        set_opening_member_group(world, 0, company).unwrap();
        set_opening_member_group(world, 1, receiver).unwrap();
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        let pending = PendingCompanyExit {
            company,
            receiver: Some(receiver),
            purchase: true,
        };
        let released = CompanyEstate { row: 1, receiver };
        state.pending_company_exits.insert(0, pending.clone());
        state.company_estates.insert(estate, released.clone());

        let bytes = sim.save();
        let mut restored = reload(&sim, &bytes);
        let state = &restored.world().get::<ContractTable>().intermediation;
        assert_eq!(state.pending_company_exits[&0], pending);
        assert_eq!(state.company_estates[&estate], released);
        assert_eq!(restored.save(), bytes);

        restored.context_mut().world.get_mut::<AgentTable>().group[1] = estate;
        let bytes = restored.save();
        assert!(matches!(
            Simulation::load(
                (*restored.context().services.database).clone(),
                (*restored.context().services.map).clone(),
                &bytes,
            ),
            Err(crate::SimError::Invalid(message)) if message == "invalid saved company departure"
        ));
    }

    fn reload(sim: &Simulation, bytes: &[u8]) -> Simulation {
        Simulation::load(
            (*sim.context().services.database).clone(),
            (*sim.context().services.map).clone(),
            bytes,
        )
        .unwrap()
    }

    #[test]
    fn legacy_advance_migration_uses_current_header_and_refunds_once() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        world.get_mut::<GroupTable>().cash[0] = 12;
        let buyer_cash = world.get::<GroupTable>().cash[1];
        world.journal.clear();
        let (header, mut sections) = fes_save::read_save(&sim.save()).unwrap();
        let contracts = sections
            .iter_mut()
            .find(|s| s.key == "agents.contracts")
            .unwrap();
        contracts.version = 3;
        contracts.bytes = legacy_supply_payload();
        let mut restored = reload(&sim, &fes_save::write_save(&header, &sections));
        assert!(restored.world().journal.records().is_empty());
        restored
            .pipeline
            .run_system("agents.contracts", &mut restored.ctx)
            .unwrap();
        let world = restored.world();
        assert_eq!(world.get::<GroupTable>().cash[0], 0);
        assert_eq!(world.get::<GroupTable>().cash[1], buyer_cash + 12);
        assert_eq!(world.journal.records().len(), 1);
        let contracts = world.get::<ContractTable>();
        assert_eq!(contracts.count(), 0);
        let debt = &contracts.intermediation.debts[0];
        assert_eq!(
            (debt.debtor, debt.creditor, debt.kind, debt.outstanding),
            (
                Account::Group(0),
                Account::Group(1),
                DebtKind::AdvanceRefund,
                36
            )
        );
        assert_eq!(contracts.intermediation.supply[&0].closed_turn, Some(0));

        let saved = restored.save();
        let mut restored = reload(&restored, &saved);
        assert_eq!(restored.save(), saved);
        restored
            .pipeline
            .run_system("agents.contracts", &mut restored.ctx)
            .unwrap();
        assert_eq!(
            restored.save(),
            saved,
            "the delivery pass may not retry a migrated advance"
        );
    }

    #[test]
    fn mixed_title_and_open_quarter_contracts_round_trip_with_funded_escrow() {
        use crate::agents::cargo::{merchant_holder, CargoLot};
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        world.journal.clear();
        let principal = Account::Group(0);
        let node = principal.node(world);
        let currency = node_currency(nodes, node);
        let holder = merchant_holder(0);
        world.get_mut::<GroupTable>().cash[0] = 40;
        world.get_mut::<SimClock>().turn = 5;
        let agents = world.get_mut::<AgentTable>();
        agents.destination[0] = agents.home[0];
        agents.arrival_turn[0] = 4;
        let contracts = &mut world.get_mut::<ContractTable>().intermediation;
        let partial = contracts.allocate_contract_id();
        let closed = contracts.allocate_contract_id();
        let settlement = Settlement {
            turn: 4,
            currency,
            units: 1,
            payment: 5,
            refund: 0,
            damages: 0,
            penalty: 0,
        };
        let active = CarriageTerms {
            shipper: principal,
            carrier: Account::Group(1),
            owner: principal,
            custodian: Account::Merchant(0),
            lot: 11,
            signed_units: 3,
            delivered_units: 1,
            losses: Vec::new(),
            allowance_units: 0,
            deadline_turn: 4,
            replacement_deadline_turn: 7,
            unit_price: 6,
            freight: 15,
            currency,
            risk: RiskTerms::default(),
            replacement: None,
            penalty: 0,
            status: SettlementStatus::Open,
            settlements: vec![settlement],
            closed_turn: None,
        };
        contracts.carriage.insert(partial, active.clone());
        contracts.carriage.insert(
            closed,
            CarriageTerms {
                delivered_units: 3,
                status: SettlementStatus::Closed,
                closed_turn: Some(4),
                ..active
            },
        );
        contracts.shipments.insert(
            0,
            Shipment {
                contract: closed,
                lot: 11,
                owner: principal,
                facility_title: Some(0),
                agency: None,
                carrying_row: 0,
                weight: 4,
                dispatch_turn: 3,
                arrival_turn: 4,
                reserved_capacity: 4,
                units: 3,
                loss_applied: 0,
            },
        );
        contracts.escrows.insert(
            partial,
            Escrow {
                principal,
                currency,
                node,
                balance: 0,
            },
        );
        let escrow = Account::ContractEscrow(partial);
        let deposit = transfer(world, principal, escrow, 10, TransferKind::InternalFunding);
        assert_eq!(deposit, 10);
        assert_eq!(principal.spendable(world), Some(30));
        assert_eq!(escrow.spendable(world), Some(10));

        let cargo = world.get_mut::<CargoTable>();
        cargo.add_with_basis(holder, 0, 1, None);
        cargo.add_titled_lot(
            holder,
            0,
            principal,
            Some(partial),
            CargoLot::loaded(2, None, node),
        );
        assert_eq!(cargo.quantity_of(holder, 0), 3);
        let bytes = sim.save();
        let mut restored = reload(&sim, &bytes);
        assert_eq!(restored.save(), bytes);
        let world = &mut restored.context_mut().world;
        let contracts = &world.get::<ContractTable>().intermediation;
        assert_eq!(contracts.carriage[&partial].delivered_units, 1);
        assert_eq!(contracts.carriage[&closed].closed_turn, Some(4));
        assert_eq!(contracts.shipments[&0].contract, closed);
        assert_eq!(world.journal.records().len(), 1);
        let cargo = world.get_mut::<CargoTable>();
        assert_eq!(cargo.take_with_basis(holder, 0, 1)[0].units, 1);
        assert_eq!(cargo.take_for_owner(holder, 0, principal, 2)[0].units, 2);
        assert_eq!(cargo.quantity_of(holder, 0), 0);
    }

    #[test]
    fn membership_change_keeps_previous_and_current_quarter_postings_with_their_groups() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        let node = Account::Merchant(0).node(world);
        let (original, receiving) = (0, 1);
        world.get_mut::<AgentTable>().group[0] = original;
        world.get_mut::<AgentTable>().cash[0] = 20;
        world.journal.clear();
        world.get_mut::<SimClock>().turn = 12;
        let payer = Account::Merchant(0);
        let payee = Account::Households(node);
        transfer(world, payer, payee, 5, TransferKind::Purchase);
        let first = crate::stats::aggregate::current_quarter(world, nodes);
        assert_eq!(
            first.by_group[0].by_node[&node].cash_paid[&TransferKind::Purchase],
            5
        );

        world.get_mut::<SimClock>().turn = 13;
        set_member_group(world, 0, receiving).unwrap();
        transfer(world, payer, payee, 7, TransferKind::Purchase);
        let both = crate::stats::aggregate::current_quarter(world, nodes);
        assert_eq!(
            both.by_group[0].by_node[&node].cash_paid[&TransferKind::Purchase],
            5
        );
        assert_eq!(
            both.by_group[1].by_node[&node].cash_paid[&TransferKind::Purchase],
            7
        );
    }

    #[test]
    fn opening_payments_keep_their_owner_through_membership_change() {
        use fes_core::testing::free_data_dir;
        use fes_data::{database::GameDatabase, FileDataSource, MapDef};

        for mode in [1, 2] {
            let source = FileDataSource::new(free_data_dir());
            let mut database = GameDatabase::load(&source).unwrap();
            database.config.world_prehistory_weeks = 0;
            database.config.lod_mode = mode;
            let mut sim =
                crate::SimulationBuilder::new(database, MapDef::load(&source).unwrap(), 42)
                    .with_default_modules()
                    .unwrap()
                    .build()
                    .unwrap();
            let ctx = sim.context_mut();
            let world = &mut ctx.world;
            let payer = Account::Merchant(0);
            let node = payer.node(world);
            let payee = Account::Households(node);
            world.get_mut::<AgentTable>().group[0] = 0;
            world.get_mut::<AgentTable>().cash[0] = 20;
            world.journal.clear();
            world.get_mut::<SimClock>().turn = 13;
            assert_eq!(transfer(world, payer, payee, 5, TransferKind::Purchase), 5);
            assert!(set_member_group(world, 0, 1).is_err());
            super::super::intermediation::set_opening_member_group(world, 0, 1).unwrap();
            assert_eq!(transfer(world, payer, payee, 7, TransferKind::Purchase), 7);
            let check = |quarter: &crate::stats::aggregate::QuarterStats| {
                assert_eq!(
                    quarter.by_group[0].by_node[&node].cash_paid[&TransferKind::Purchase],
                    5
                );
                assert_eq!(
                    quarter.by_group[1].by_node[&node].cash_paid[&TransferKind::Purchase],
                    7
                );
            };
            let current = |sim: &Simulation| {
                let ctx = sim.context();
                crate::stats::aggregate::current_quarter(
                    &ctx.world,
                    ctx.services.get::<NodeTable>(),
                )
            };
            check(&current(&sim));
            let mut restored = reload(&sim, &sim.save());
            check(&current(&restored));
            let ctx = restored.context_mut();
            ctx.world.get_mut::<SimClock>().turn = 25;
            crate::stats::finish_turn(ctx);
            let restored = reload(&restored, &restored.save());
            let world = restored.world();
            check(world.stats_history.quarters.back().unwrap());
            let period = world.journal_archive.read_period(25).unwrap().unwrap();
            check(
                &crate::stats::aggregate::fold_archived_quarter(restored.context(), &period, 25)
                    .unwrap(),
            );
        }
    }

    #[test]
    fn payroll_reload_services_departed_row_without_repeating_the_current_week() {
        use crate::agents::intermediation::{hiring::pay_weekly_wages, Employment};
        let mut sim = crate::stats::journal_tests::seeded_fixture();
        let ctx = sim.context_mut();
        let world = &mut ctx.world;
        let nodes = ctx.services.get::<NodeTable>();
        world.journal.clear();
        let row = world
            .get::<AgentTable>()
            .owner
            .iter()
            .position(|&owner| owner == crate::agents::facilities::OWNER_NPC)
            .unwrap();
        let home = world.get::<AgentTable>().home[row];
        let group = world.get::<AgentTable>().group[row];
        let groups = world.get_mut::<GroupTable>();
        groups.node[group as usize] = home;
        groups.cash[group as usize] = 0;
        world.get_mut::<AgentTable>().cash[row] = 0;
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .insert(
                row as i32,
                Employment {
                    employer: group,
                    pre_hire_group: None,
                },
            );
        assert_eq!(pay_weekly_wages(world, nodes, 10), 0);
        let bytes = sim.save();
        let mut restored = reload(&sim, &bytes);
        let ctx = restored.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let world = &mut ctx.world;
        assert_eq!(pay_weekly_wages(world, nodes, 10), 0);
        assert_eq!(world.journal.accruals().len(), 1);
        world
            .get_mut::<ContractTable>()
            .intermediation
            .employment
            .clear();
        world.get_mut::<GroupTable>().cash[group as usize] = 13;
        world.get_mut::<SimClock>().turn += 1;
        assert_eq!(pay_weekly_wages(world, nodes, 10), 10);
        assert!(world.get::<ContractTable>().intermediation.debts.is_empty());
        assert_eq!(world.journal.records().len(), 1);
        let bytes = restored.save();
        assert_eq!(reload(&restored, &bytes).save(), bytes);
    }
}
