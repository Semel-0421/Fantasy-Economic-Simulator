//! Standing supply contracts and the versioned intermediation extension.
use super::cargo::TitledCargoLot;
use super::columns::{read_col, read_list, write_col};
use super::intermediation::{read_count, IntermediationState, SupplyTerms};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

const VERSION: i32 = 4;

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
        }
    }
}

impl Component for ContractTable {
    fn key(&self) -> &'static str {
        "agents.contracts"
    }

    fn version(&self) -> i32 {
        VERSION
    }

    fn write(&self, writer: &mut DotNetWriter<Vec<u8>>) {
        self.write_with_titles(writer, &self.loaded_titles);
    }

    fn read(&mut self, reader: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !(1..=VERSION).contains(&version) {
            return Err(IoError::InvalidLength);
        }
        let mut table = Self::default();
        table.read_supply(reader, version)?;
        if version == VERSION {
            table.intermediation = IntermediationState::read_extension(reader, table.count())?;
            table.loaded_titles = (0..read_count(reader)?)
                .map(|_| TitledCargoLot::read(reader))
                .collect::<Result<_, _>>()?;
            if reader.remaining() != 0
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
        restored.read(&mut DotNetReader::new(&bytes), 4).unwrap();
        assert_eq!(restored, migrated);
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
    fn payroll_reload_services_departed_row_without_repeating_the_current_week() {
        use crate::agents::intermediation::{hiring::pay_weekly_wages, Employment};
        let mut sim = crate::stats::journal_tests::fixture();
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
