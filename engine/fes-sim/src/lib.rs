//! Simulation core: components, the world container, the clock, the tier schedule and the turn pipeline.
pub mod agents;
pub mod builder;
pub mod clock;
pub mod commands;
pub mod context;
pub mod economy;
pub mod error;
pub mod event_record;
pub mod events;
#[cfg(feature = "testing")]
pub mod full_run;
pub mod module;
pub mod money_text;
pub mod parallel;
pub mod pipeline;
pub mod preview;
pub(crate) mod probe;
#[cfg(feature = "testing")]
pub mod replay;
#[cfg(feature = "testing")]
pub mod replay_services;
pub mod scenario;
pub mod schedule;
pub mod seasons;
pub mod simulation;
pub mod stats;
#[cfg(feature = "testing")]
pub mod testing;
pub mod turn_opening;
pub mod type_map;
pub mod views;
pub mod world;

pub use builder::{SimulationBuilder, WarmedSimulation};
pub use clock::SimClock;
pub use commands::player_command::PlayerCommand;
pub use commands::{
    Command, CommandApplied, CommandQueue, CommandRejected, CommandResult, CommandSystem,
    RejectCode, RejectReason,
};
pub use context::{Services, SimContext};
pub use error::SimError;
pub use event_record::SimEventRecord;
pub use events::{EventBus, SimEvent};
pub use module::{module_order, Module, SimBuilder};
pub use pipeline::{ordinal_cmp, sim_order, SimPhase, System, TurnPipeline};
pub use schedule::TierSchedule;
pub use simulation::{Simulation, TurnReport};
pub use turn_opening::{ApplyOutcome, TurnOpening};
pub use world::{Component, WorldState};

use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_save::RawSection;

/// Every save section of the turn-0 world, by key (the default modules' components).
pub const TURN0_KEYS: &[&str] = &[
    "agents.asset_markets",
    "agents.auctions",
    "agents.bank_shares",
    "agents.banks",
    "agents.bill_room",
    "agents.bills",
    "agents.bonds",
    "agents.buildings",
    "agents.cargo",
    "agents.company_members",
    "agents.company_shares",
    "agents.contracts",
    "agents.custody",
    "agents.demand_forecast",
    "agents.development",
    "agents.discontent",
    "agents.dispositions",
    "agents.eras",
    "agents.facilities",
    "agents.finance",
    "agents.fund_units",
    "agents.fund_venture_shares",
    "agents.funds",
    "agents.groups",
    "agents.guidance",
    "agents.guild_memberships",
    "agents.income_tax",
    "agents.input_store",
    "agents.known_quotes",
    "agents.labor",
    "agents.land",
    "agents.licenses",
    "agents.loans",
    "agents.local_rule",
    "agents.margin",
    "agents.merchant_genetics",
    "agents.merchants",
    "agents.migration",
    "agents.money_orders",
    "agents.nobles",
    "agents.npc_loans",
    "agents.orders",
    "agents.player",
    "agents.policy",
    "agents.private_banks",
    "agents.purses",
    "agents.receipts",
    "agents.regional_guilds",
    "agents.requests",
    "agents.research",
    "agents.share_capital",
    "agents.share_income",
    "agents.shares",
    "agents.ship",
    "agents.short_licences",
    "agents.shorts",
    "agents.splendour",
    "agents.standing_crops",
    "agents.term_buckets",
    "agents.term_deposits",
    "agents.term_funding",
    "agents.trade_books",
    "agents.trader_loans",
    "agents.ventures",
    "core.clock",
    "core.turn_opening",
    "economy.coinage",
    "economy.credibility",
    "economy.currency",
    "economy.fiscal",
    "economy.fresh_groups",
    "economy.household_cash",
    "economy.household_hoards",
    "economy.households",
    "economy.markets",
    "economy.metal_flows",
    "economy.mining_rights",
    "economy.modifiers",
    "economy.player_hoards",
    "economy.treasure",
    "economy.week_demand",
    "stats.merchant_exits",
    "world.roads",
    "world.start_mark",
    "world.tile_roads",
    "world.works",
];

/// Builds the turn-0 world with the default modules and returns its sections in key order (the
/// parity runner's `BuildWorld`).
pub fn build_world(db: &GameDatabase, map: &MapDef, seed: u64) -> Result<Vec<RawSection>, String> {
    let sim = SimulationBuilder::new(db.clone(), map.clone(), seed)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .map_err(|e| e.to_string())?;
    Ok(sim.world().sections())
}

#[cfg(test)]
fn survey_definitions() -> (GameDatabase, MapDef) {
    survey_definitions_in(fes_core::testing::flat_free_data_dir())
}

#[cfg(test)]
fn survey_definitions_in(dir: std::path::PathBuf) -> (GameDatabase, MapDef) {
    let source = fes_data::FileDataSource::new(dir);
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    (db, MapDef::load(&source).unwrap())
}
