//! `economy.pricing` against the recorded C# turns, plus the market view (spec 7.2).
use fes_core::io::DotNetReader;
use fes_core::testing::fixtures_dir;
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_core::{Fx, NodeId};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, write_save};
use fes_sim::economy::pricing::{market_view, PricingSystem};
use fes_sim::economy::MarketStore;
use fes_sim::replay::{replay_turn, StepFile, StepResult};
use fes_sim::world::Component;
use fes_sim::{Simulation, SimulationBuilder, System};
use std::path::PathBuf;

const TURNS: [i32; 8] = [0, 1, 3, 51, 52, 53, 103, 104];
const PORTED: [&str; 5] = [
    "agents.lod",
    "economy.world_events",
    "economy.modifier_fold",
    "agents.production",
    "economy.pricing",
];

fn data_dir() -> PathBuf {
    free_data_dir()
}

fn recorded_turn(turn: i32) -> StepFile {
    let path = fixtures_dir().join(format!(
        "runs/Default_Seed1_ThirtyYears/steps/turn_{turn}.bin.gz"
    ));
    StepFile::read(&path).expect("step file")
}

#[test]
fn pricing_matches_on_every_sampled_turn() {
    let source = FileDataSource::new(data_dir());
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    for t in TURNS {
        let step = recorded_turn(t);
        let report = replay_turn(&step, &db, &map, &PORTED).expect("replay");
        assert_eq!(report.first_difference(), None, "turn {t}");
        assert!(
            report.steps.iter().any(
                |s| matches!(s, StepResult::Equal { label } if label == "system:economy.pricing")
            ),
            "turn {t}: economy.pricing did not run in Rust"
        );
    }
}

#[test]
fn historical_pricing_preserves_recorded_prices_and_stock() {
    let source = FileDataSource::new(data_dir());
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    for turn in TURNS {
        let step = recorded_turn(turn);
        let (header, mut sections) = read_save(&step.save).expect("recorded save");
        let pricing = step
            .records
            .iter()
            .position(|record| record.label == "system:economy.pricing")
            .expect("recorded pricing step");
        // Load the recorded inputs immediately before pricing, rebuilding derived market services.
        for changed in step.records[..pricing].iter().flat_map(|r| &r.sections) {
            sections
                .iter_mut()
                .find(|section| section.key == changed.key)
                .expect("recorded section in save")
                .clone_from(changed);
        }
        let mut sim = Simulation::load(db.clone(), map.clone(), &write_save(&header, &sections))
            .expect("load recorded pricing inputs");
        let mut expected = sim.world().get::<MarketStore>().clone();
        if let Some(market) = step.records[pricing]
            .sections
            .iter()
            .find(|section| section.key == expected.key())
        {
            expected
                .read(&mut DotNetReader::new(&market.bytes), market.version)
                .expect("recorded market after pricing");
        }
        PricingSystem::default()
            .execute(sim.context_mut())
            .expect("run pricing");
        let actual = sim.world().get::<MarketStore>();
        assert_eq!(actual.cell_count(), expected.cell_count(), "turn {turn}");
        for cell in 0..expected.cell_count() {
            assert_eq!(
                (actual.price[cell], actual.stock[cell]),
                (expected.price[cell], expected.stock[cell]),
                "turn {turn}, cell {cell} (price, stock)"
            );
        }
    }
}

#[test]
fn market_view_copies_prices() {
    let source = FileDataSource::new(data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 42)
        .expect("builder")
        .build()
        .expect("build");
    sim.step().unwrap();
    let node = 0usize;
    let view = market_view(&sim, NodeId(node as i32));
    let markets = sim.world().get::<MarketStore>();
    let start = markets.market_cell_start[node] as usize;
    let count = markets.market_cell_count[node] as usize;
    assert_eq!(view.quotes.len(), count);
    for (i, q) in view.quotes.iter().enumerate() {
        assert_eq!(q.good.0, markets.cell_good[start + i]);
        assert_eq!(q.price, Fx::from_int(i64::from(markets.price[start + i])));
        let cell = start + i;
        assert_eq!(
            q.stock,
            i64::from(markets.stock[cell]) + i64::from(markets.owned_units(cell))
        );
    }
    // A plain copy: changing the world afterwards does not change the view.
    let before = view.clone();
    sim.step().unwrap();
    assert_eq!(view, before);
    fn is_send<T: Send + Clone>(_: &T) {}
    is_send(&view);
}
