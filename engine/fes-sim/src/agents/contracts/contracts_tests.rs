use super::*;
use crate::agents::intermediation::{
    set_member_group, CarriageTerms, DebtKind, Escrow, IntermediationState, RiskTerms, Settlement,
    SettlementStatus, Shipment,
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

/// A reloaded-ready simulation holding one serviced spin-off claim and two regime boundaries.
fn succession_fixture() -> (Simulation, i32, i32, i32) {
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
    (sim, creditor, debtor, claim_id)
}

fn assert_claim_closes(claim: &mut crate::agents::intermediation::SpinOffClaim) {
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
}

#[test]
fn succession_reload_preserves_the_principal_and_previous_regime() {
    use crate::agents::intermediation::TaxRegime::{Annual, Quarterly};

    let (sim, creditor, debtor, claim_id) = succession_fixture();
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
    assert_claim_closes(claim);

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

fn insert_partial_and_closed_carriage(
    contracts: &mut IntermediationState,
    (partial, closed): (i32, i32),
    principal: Account,
    currency: i32,
    node: i32,
) {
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
    insert_partial_and_closed_carriage(contracts, (partial, closed), principal, currency, node);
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
        let mut sim = crate::SimulationBuilder::new(database, MapDef::load(&source).unwrap(), 42)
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
            crate::stats::aggregate::current_quarter(&ctx.world, ctx.services.get::<NodeTable>())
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
