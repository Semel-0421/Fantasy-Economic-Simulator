//! The whole turn-0 build: its sections, load/save identity and stepping with no systems.
use fes_core::testing::flat_free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::local_rule::LocalRule;
use fes_sim::agents::{ContractTable, FacilityTable};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder, TURN0_KEYS};

fn source() -> FileDataSource {
    FileDataSource::new(flat_free_data_dir())
}

fn build() -> Simulation {
    SimulationBuilder::from_data(&source(), 1)
        .expect("builder")
        .build()
        .expect("build")
}

#[test]
fn load_then_save_is_identity() {
    let sim = build();
    let keys: Vec<String> = sim.world().sections().into_iter().map(|s| s.key).collect();
    assert_eq!(keys, TURN0_KEYS, "turn-0 keys");
    let saved = sim.save();
    let db = GameDatabase::load(&source()).expect("database");
    let map = MapDef::load(&source()).expect("map");
    let loaded = Simulation::load(db, map, &saved).expect("load");
    assert!(loaded.save() == saved);
}

#[test]
fn step_without_state_changing_systems_only_advances_the_clock() {
    // Production, pricing and merchants change state every turn; without them no ported system does on turn 0.
    // Merchants are removed rather than idled (C# `IdleMerchantBehavior`): this Rust-only test strips
    // every state-changing system, and an idle merchant system would only refresh the derived tolls.
    let mut sim = SimulationBuilder::from_data(&source(), 1)
        .expect("builder")
        .remove_system("agents.production")
        .remove_system("agents.debt_service")
        .remove_system("economy.pricing")
        .remove_system("economy.currency")
        .remove_system("economy.mining_rights")
        .remove_system("economy.treasure")
        .remove_system("agents.merchants")
        .remove_system("agents.banks")
        .remove_system("agents.private_banks")
        .remove_system("agents.roads")
        .remove_system("agents.state_spending")
        .remove_system("agents.labor")
        .remove_system("agents.defense")
        .remove_system("agents.ventures")
        .remove_system("agents.income_tax")
        .remove_system("agents.nobles")
        .remove_system("agents.migration")
        .remove_system("agents.state_projects")
        .remove_system("agents.subsidies")
        .remove_system("agents.investment")
        .remove_system("agents.merchant_vehicles")
        .remove_system("agents.orders")
        .remove_system("agents.demand_forecast")
        .remove_system("agents.merchant_membership")
        .remove_system("agents.contracts")
        .remove_system("agents.strategic_subsidy")
        .remove_system("agents.credit")
        .remove_system("agents.policy")
        .remove_system("agents.merchant_generation")
        .remove_system("agents.guidance")
        .remove_system("agents.groups")
        .remove_system("agents.licenses")
        .remove_system("agents.asset_markets")
        .remove_system("agents.finance")
        .remove_system("agents.requests")
        .remove_system("agents.shorts")
        .remove_system("seasons.store_spoilage")
        .build()
        .expect("build");
    let opening = &sim.world().get::<ContractTable>().intermediation;
    assert!(opening.opening_utilisation.is_empty());
    let before = sim.world().sections();
    let mut rule = sim.world().get::<LocalRule>().clone();
    let mut discontent = sim.world().get::<Discontent>().clone();
    let report = sim.step().expect("step");
    assert_eq!(report.turn, 0);
    assert!(report.events.is_empty());
    assert_eq!(sim.turn(), 1);
    // The close of the week counts it for each treasury that needed nobody.
    rule.stable_weeks.fill(1);
    assert_eq!(sim.world().get::<LocalRule>(), &rule);
    // No price moved, so each swing goes a thirteenth of its way to nothing.
    for swing in &mut discontent.swing {
        *swing -= *swing / 13;
    }
    assert_eq!(sim.world().get::<Discontent>(), &discontent);
    let after = sim.world().sections();
    for (a, b) in before.iter().zip(&after) {
        // The opening, not a system, notes the prices the player sees.
        let counted = [
            "core.clock",
            "agents.known_quotes",
            "agents.local_rule",
            "agents.discontent",
        ];
        if !counted.contains(&a.key.as_str()) {
            assert_eq!(a, b, "{} changed", a.key);
        }
    }
}

#[test]
fn facilities_stand_on_the_map() {
    let sim = build();
    let nodes = sim.context().services.get::<NodeTable>().count() as i32;
    let facilities = sim.world().get::<FacilityTable>();
    assert!(facilities.count() > 0);
    assert!(facilities.node.iter().all(|&n| (0..nodes).contains(&n)));
    assert!(
        facilities.group.iter().all(|&g| g >= 0),
        "every NPC facility has an owner"
    );
}
