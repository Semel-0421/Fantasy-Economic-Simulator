use fes_core::testing::free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use fes_sim::agents::intermediation::carriage::utilisation::{
    entrant_utilisation, record_opening_utilisation,
};
use fes_sim::agents::intermediation::TaxRegime;
use fes_sim::agents::seeding::continent_money;
use fes_sim::agents::{AgentTable, CargoTable, ContractTable, GroupTable};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{node_currency, NodeBanks, NodeTable};
use fes_sim::{SimContext, SimError, SimPhase, Simulation, SimulationBuilder, System};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct BeforeOpening {
    journal_end: usize,
    coin_supply: Vec<i64>,
    row_cash: Vec<i64>,
    row_groups: Vec<i32>,
    vehicles: Vec<u8>,
    group_cash: Vec<i64>,
    cargo: CargoTable,
    protected_sections: BTreeMap<String, Vec<u8>>,
}

struct CaptureOpening(Arc<Mutex<Option<BeforeOpening>>>);

impl System for CaptureOpening {
    fn id(&self) -> &'static str {
        "agents.guidance"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Guidance
    }

    fn initialize(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let cargo = ctx.world.get_mut::<CargoTable>();
        let holder = merchant_holder(0);
        cargo.change(holder, 0, 2);
        let lot = cargo.take_with_basis(holder, 0, 2).pop().unwrap();
        cargo.add_titled_lot(holder, 0, Account::Facility(0), None, lot);
        let agents = ctx.world.get::<AgentTable>();
        *self.0.lock().unwrap() = Some(BeforeOpening {
            journal_end: ctx.world.journal.records().len(),
            coin_supply: coins(ctx),
            row_cash: agents.cash.clone(),
            row_groups: agents.group.clone(),
            vehicles: agents.vehicle.clone(),
            group_cash: ctx.world.get::<GroupTable>().cash.clone(),
            cargo: ctx.world.get::<CargoTable>().clone(),
            protected_sections: protected_sections(ctx),
        });
        Ok(())
    }

    fn execute(&mut self, _: &mut SimContext) -> Result<(), SimError> {
        Ok(())
    }
}

fn zero_week_builder(merchant_mode: i32, no_merchants: bool) -> SimulationBuilder {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = merchant_mode;
    db.config.world_prehistory_weeks = 0;
    if no_merchants {
        db.config.merchants_per_node.fill(0);
    }
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 1)
        .with_default_modules()
        .unwrap()
}

fn coins(ctx: &SimContext) -> Vec<i64> {
    let nodes = ctx.services.get::<NodeTable>();
    (0..nodes.continent_count() as usize)
        .map(|currency| continent_money(&ctx.world, nodes, currency))
        .collect()
}

fn protected_sections(ctx: &SimContext) -> BTreeMap<String, Vec<u8>> {
    ctx.world
        .sections()
        .into_iter()
        .filter(|section| {
            matches!(
                section.key.as_str(),
                "agents.npc_loans" | "agents.trader_loans" | "economy.markets"
            )
        })
        .map(|section| (section.key, section.bytes))
        .collect()
}

fn assert_row_debits(agents: &AgentTable, before: &BeforeOpening, row_debits: &[i64]) {
    for (i, &debit) in row_debits.iter().enumerate() {
        assert_eq!(before.row_cash[i] - agents.cash[i], debit);
        if debit > 0 {
            assert_ne!(agents.group[i], before.row_groups[i]);
        }
    }
}

fn assert_pooled_capital(ctx: &SimContext, before: &BeforeOpening) {
    let agents = ctx.world.get::<AgentTable>();
    let groups = ctx.world.get::<GroupTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let state = &ctx.world.get::<ContractTable>().intermediation;
    let first_new_group = before.group_cash.len();
    assert_eq!(groups.cash[..first_new_group], before.group_cash);
    let mut row_debits = vec![0; agents.count()];
    let mut group_credits = vec![0; groups.count()];
    for posting in &ctx.world.journal.records()[before.journal_end..] {
        let (Account::Merchant(row), Account::Group(group)) = (posting.payer, posting.payee) else {
            panic!("unexpected opening posting {posting:?}");
        };
        assert_eq!(posting.kind, TransferKind::InternalFunding);
        assert_eq!(agents.group[row as usize], group);
        assert_eq!(
            node_currency(nodes, agents.home[row as usize]),
            node_currency(nodes, groups.node[group as usize])
        );
        row_debits[row as usize] += posting.amount;
        group_credits[group as usize] += posting.amount;
    }
    assert_row_debits(agents, before, &row_debits);
    for (i, &credit) in group_credits.iter().enumerate().skip(first_new_group) {
        assert_eq!(groups.cash[i], credit);
        assert!(matches!(
            groups.kind[i],
            KIND_CARRIER | KIND_TRADING_COMPANY
        ));
        let metadata = &state.groups[&(i as i32)];
        assert_eq!(metadata.tax_regime, TaxRegime::Quarterly);
        assert_eq!(metadata.headquarters, groups.node[i]);
    }
}

#[test]
fn opening_assignment_preserves_coins_title_vehicles_and_loan_balances() {
    for merchant_mode in [1, 2] {
        let snapshot = Arc::new(Mutex::new(None));
        let paused = zero_week_builder(merchant_mode, false)
            .replace_system(Box::new(CaptureOpening(snapshot.clone())))
            .pause_before_prehistory()
            .unwrap();
        let before = snapshot.lock().unwrap().take().unwrap();
        let ctx = paused.context();
        assert_pooled_capital(ctx, &before);
        assert_eq!(coins(ctx), before.coin_supply);
        assert_eq!(ctx.world.get::<AgentTable>().vehicle, before.vehicles);
        assert_eq!(ctx.world.get::<CargoTable>(), &before.cargo);
        assert_eq!(protected_sections(ctx), before.protected_sections);

        let mut sim = paused.resume().unwrap();
        let utilisation = sim
            .world()
            .get::<ContractTable>()
            .intermediation
            .opening_utilisation
            .clone();
        let postings = sim.world().journal.records().to_vec();
        record_opening_utilisation(sim.context_mut(), [(0, i64::MAX)]);
        assert_eq!(
            sim.world()
                .get::<ContractTable>()
                .intermediation
                .opening_utilisation,
            utilisation
        );
        let services = &sim.context().services;
        let loaded = Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &sim.save(),
        )
        .unwrap();
        assert_eq!(loaded.world().journal.records(), postings);
        assert_eq!(loaded.world().get::<CargoTable>(), &before.cargo);
        assert_eq!(loaded.save(), sim.save());
    }
}

#[test]
fn opening_without_home_merchants_records_zero_denominator() {
    for merchant_mode in [1, 2] {
        let paused = zero_week_builder(merchant_mode, true)
            .pause_before_prehistory()
            .unwrap();
        let ctx = paused.context();
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let opening = &ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .opening_utilisation;
        assert!(!opening.is_empty());
        for (&nation, row) in opening {
            assert_eq!(row.denominator, 0);
            let at = banks.nation_node(nodes, nation);
            assert_eq!(entrant_utilisation(ctx, at, &[]), (1, 13));
        }
    }
}
