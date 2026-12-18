//! The economy runs before arrival; the player's clock starts only at placement.
use crate::common;
#[path = "prehistory/opening.rs"]
mod opening;

#[test]
fn loading_after_prehistory_runs_no_steps() {
    struct Count(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl fes_sim::System for Count {
        fn id(&self) -> &'static str {
            "agents.guidance"
        }
        fn phase(&self) -> fes_sim::SimPhase {
            fes_sim::SimPhase::Guidance
        }
        fn execute(&mut self, _: &mut fes_sim::SimContext) -> Result<(), fes_sim::SimError> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }
    }
    let sim = build(4, None);
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let services = &sim.context().services;
    let loaded = Simulation::load_with(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
        |b| b.replace_system(Box::new(Count(count.clone()))),
    )
    .unwrap();
    assert_eq!(
        0,
        count.load(std::sync::atomic::Ordering::Relaxed),
        "load must not advance prehistory or warm-up"
    );
    assert_eq!(sim.save(), loaded.save());
}

use fes_core::testing::fixtures_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::start::history::HistoryLog;
use fes_sim::agents::{AgentTable, ContractTable, PlayerState};
use fes_sim::clock::WEEKS_PER_QUARTER;
use fes_sim::commands::trade::BuyGoods;
use fes_sim::economy::MarketStore;
use fes_sim::scenario::{Goal, ObjectiveDef, Opening, ScenarioDef, ScenarioRules};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{CommandResult, Simulation, SimulationBuilder};

fn build(weeks: i32, scenario: Option<ScenarioDef>) -> Simulation {
    let source = common::sample_config(&[&format!("world.prehistory_weeks,{weeks}")]);
    let builder = SimulationBuilder::from_data(&source, 1).unwrap();
    scenario
        .map_or(builder, |d| {
            SimulationBuilder::from_data(&source, 1)
                .unwrap()
                .scenario(d)
        })
        .build()
        .unwrap()
}

fn scenario() -> ScenarioDef {
    ScenarioDef {
        id: "arrival".into(),
        seed: 1,
        start_node: "village_a".into(),
        start_coins: 1000,
        weeks: 3,
        warmup_weeks: 2,
        protected_opening: true,
        objectives: vec![ObjectiveDef {
            id: "profit".into(),
            text: "Profit".into(),
            goal: Goal::NetProfit(1),
        }],
        ..Default::default()
    }
}

fn start_turn(sim: &Simulation) -> i32 {
    let sections = sim.world().sections();
    let mark = sections
        .iter()
        .find(|s| s.key == "world.start_mark")
        .expect("arrival must be saved");
    assert_eq!(mark.version, 1);
    i32::from_le_bytes(mark.bytes.as_slice().try_into().unwrap())
}

#[test]
fn player_arrives_after_prehistory() {
    let sim = build(4, None);
    assert_eq!(sim.turn(), 4);
    assert_eq!(start_turn(&sim), 4);
    let player = sim.world().get::<PlayerState>();
    assert!(player.node >= 0);
    assert_eq!(
        player.coins.iter().sum::<i64>(),
        sim.context().services.database.config.player_start_cash
    );
    common::assert_conserved(&sim, "arrival");
}

#[test]
fn calendar_keeps_running() {
    let mut sim = build(53, None);
    assert_eq!(
        (sim.context().clock().year(), sim.context().clock().week()),
        (1, 1)
    );
    assert_eq!(sim.step().unwrap().turn, 53);
    assert_eq!(sim.turn(), 54);
}

#[test]
fn opening_protection_starts_at_placement() {
    let mut def = scenario();
    // Resolve the shipped sample map's actual start key.
    let base = build(0, None);
    let nodes = base.context().services.get::<fes_sim::world::NodeTable>();
    def.start_node = nodes
        .key_of(base.world().get::<PlayerState>().node)
        .to_string();
    let mut sim = build(4, Some(def));
    assert_eq!(sim.turn(), 6);
    assert_eq!(
        sim.context().services.get::<ScenarioRules>().opening,
        Opening::Waiting
    );
    let node = sim.world().get::<PlayerState>().node as usize;
    let market = sim.world().get::<MarketStore>();
    assert!(market.market_cell_count[node] > 0);
    let cell = market.market_cell_start[node] as usize;
    let good = market.cell_good[cell];
    common::set_market_offer(&mut sim, cell, 1);
    sim.context_mut().world.get_mut::<MarketStore>().price[cell] = 1;
    let purchase = BuyGoods {
        good,
        quantity: 1,
        pay_from_deposit: false,
    };
    assert_eq!(sim.preview(&purchase), CommandResult::Ok);
    sim.queue(Box::new(purchase));
    sim.step().unwrap();
    assert!(matches!(
        sim.context().services.get::<ScenarioRules>().opening,
        Opening::Bought { .. }
    ));
}

#[test]
fn save_after_arrival_resumes_identically() {
    let mut sim = build(4, None);
    assert_eq!(start_turn(&sim), 4);
    sim.step().unwrap();
    let services = &sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert_eq!(start_turn(&loaded), 4);
    for _ in 0..4 {
        assert_eq!(sim.step().unwrap(), loaded.step().unwrap());
        assert_eq!(sim.save(), loaded.save());
    }
}

#[test]
fn scenario_warmup_runs_after_prehistory() {
    let mut def = scenario();
    let base = build(0, None);
    def.start_node = base
        .context()
        .services
        .get::<fes_sim::world::NodeTable>()
        .key_of(base.world().get::<PlayerState>().node)
        .to_string();
    let mut sim = build(4, Some(def));
    assert_eq!(sim.turn(), 6);
    assert_eq!(start_turn(&sim), 6);
    let statement = sim.statement().unwrap();
    assert_eq!(
        (statement.weeks, statement.start_coins, statement.net_profit),
        (0, 1000, 0)
    );
    assert!(!sim.scenario_ended());
    assert_eq!(sim.objectives().len(), 1);
    for week in 1..=3 {
        sim.step().unwrap();
        assert_eq!(sim.statement().unwrap().weeks, week);
        assert_eq!(sim.scenario_ended(), week == 3);
    }
}

#[test]
fn zero_weeks_matches_today() {
    let sim = build(0, None);
    assert_eq!(sim.turn(), 0);
    assert_eq!(start_turn(&sim), 0);
    let text =
        std::fs::read_to_string(fixtures_dir().join("runs/Default_Seed1_ThirtyYears/turn0.json"))
            .unwrap();
    let fixture: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        sim.world_hash(),
        fixture["world_hash"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
    );
}

#[test]
fn opening_utilisation_is_recorded_without_prehistory() {
    let source = FileDataSource::new(fes_core::testing::free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    let sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let merchants = ctx.world.get::<AgentTable>();
    let opening = &ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .opening_utilisation;
    assert_eq!(opening.len(), banks.nation_count(nodes) as usize);
    for (&nation, observation) in opening {
        let home_rows = merchants
            .home
            .iter()
            .filter(|&&home| banks.nation_of(nodes, home) == nation)
            .count() as i64;
        assert_eq!(
            observation.denominator,
            home_rows * i64::from(WEEKS_PER_QUARTER)
        );
    }
}

#[test]
fn paused_opening_resumes_through_history_and_survives_load() {
    for merchant_mode in [1, 2] {
        for weeks in [0, 2] {
            let source = common::sample_config(&[
                "world.sized_start,1",
                &format!("world.prehistory_weeks,{weeks}"),
                &format!("lod.mode,{merchant_mode}"),
            ]);
            let builder = || SimulationBuilder::from_data(&source, 1).unwrap();
            let paused = builder().pause_before_prehistory().unwrap();
            let ctx = paused.context();
            assert_eq!(ctx.turn(), 0);
            assert_eq!(ctx.world.group_statements, Default::default());
            assert!(ctx.world.try_get::<HistoryLog>().is_none());
            let opening = ctx
                .world
                .get::<ContractTable>()
                .intermediation
                .opening_utilisation
                .clone();
            assert!(!opening.is_empty());

            let sim = paused.resume().unwrap();
            assert_eq!(sim.turn(), weeks);
            assert_eq!(start_turn(&sim), weeks);
            assert_ne!(sim.world().group_statements, Default::default());
            assert_eq!(sim.world().try_get::<HistoryLog>().is_some(), weeks > 0);
            assert_eq!(
                sim.world()
                    .get::<ContractTable>()
                    .intermediation
                    .opening_utilisation,
                opening
            );
            let save = sim.save();
            assert_eq!(builder().build().unwrap().save(), save);
            let services = &sim.context().services;
            let loaded =
                Simulation::load((*services.database).clone(), (*services.map).clone(), &save)
                    .unwrap();
            assert_eq!(loaded.save(), save);
        }
    }
}

#[derive(Debug)]
struct BeforeArrivalCommand;

impl fes_sim::Command for BeforeArrivalCommand {
    fn validate(&self, _: &fes_sim::SimContext) -> CommandResult {
        CommandResult::Ok
    }
    fn apply(&self, _: &mut fes_sim::SimContext) {
        panic!("no player commands before arrival");
    }
}

struct ObserveArrival(std::sync::Arc<std::sync::atomic::AtomicI32>);

impl fes_sim::System for ObserveArrival {
    fn id(&self) -> &'static str {
        "agents.guidance"
    }
    fn phase(&self) -> fes_sim::SimPhase {
        fes_sim::SimPhase::Guidance
    }
    fn order(&self) -> i32 {
        0
    }
    fn initialize(&mut self, ctx: &mut fes_sim::SimContext) -> Result<(), fes_sim::SimError> {
        ctx.commands.enqueue(BeforeArrivalCommand);
        Ok(())
    }
    fn execute(&mut self, ctx: &mut fes_sim::SimContext) -> Result<(), fes_sim::SimError> {
        assert!(ctx.world.get::<PlayerState>().coins.iter().all(|&v| v == 0));
        assert!(ctx.commands.applied_this_turn().is_empty());
        let rules = ctx.services.try_get::<ScenarioRules>();
        assert_eq!(
            rules.is_some_and(|r| r.random_events_off),
            ctx.turn() >= 4,
            "normal prehistory, followed by scenario warm-up"
        );
        assert!(rules.is_none_or(|r| r.opening == Opening::Off));
        assert!(ctx
            .world
            .get::<fes_sim::agents::FacilityTable>()
            .owner
            .iter()
            .all(|&o| o != fes_sim::agents::facilities::OWNER_PLAYER));
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn prehistory_has_no_player_and_precedes_scenario_rules() {
    let source = common::sample_config(&["world.prehistory_weeks,4"]);
    let mut def = scenario();
    let base = build(0, None);
    def.start_node = base
        .context()
        .services
        .get::<fes_sim::world::NodeTable>()
        .key_of(base.world().get::<PlayerState>().node)
        .to_string();
    let count = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(0));
    let paused = SimulationBuilder::from_data(&source, 1)
        .unwrap()
        .scenario(def)
        .replace_system(Box::new(ObserveArrival(count.clone())))
        .pause_before_prehistory()
        .unwrap();
    assert_eq!(paused.context().commands.len(), 1);
    assert_eq!(count.load(std::sync::atomic::Ordering::Relaxed), 0);
    let sim = paused.resume().unwrap();
    assert_eq!(count.load(std::sync::atomic::Ordering::Relaxed), 6);
    assert_eq!(
        sim.world().get::<PlayerState>().coins.iter().sum::<i64>(),
        1000
    );
}

#[test]
#[ignore = "native release timing, report only"]
fn prehistory_build_timing() {
    for dir in [
        fes_core::testing::free_data_dir(),
        fes_core::testing::fullscale_data_dir(),
    ] {
        let source = fes_data::FileDataSource::new(dir.clone());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_sized_start = true;
        db.config.world_prehistory_weeks = 52;
        let map = MapDef::load(&source).unwrap();
        let now = std::time::Instant::now();
        let sim = SimulationBuilder::new(db, map, 1)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        println!(
            "{}: build + 52 weeks = {:.6} s, turn={}",
            dir.display(),
            now.elapsed().as_secs_f64(),
            sim.turn()
        );
        assert_eq!(sim.turn(), 52);
    }
}
