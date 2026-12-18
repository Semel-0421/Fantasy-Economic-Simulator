//! The arrival chronicle is a read-only list of applied, rather than planned, history.
use crate::common;
use fes_sim::agents::start::demand::regions;
use fes_sim::agents::start::history::{apply_due, HistoryEvent, HistoryKind, HistoryLog};
use fes_sim::world::NodeTable;
use fes_sim::{views, SimulationBuilder};

#[test]
fn chronicle_lists_applied_events() {
    let source = common::sample_config(&["world.prehistory_weeks,0"]);
    let mut sim = common::build(&source, 1);
    assert!(views::chronicle(sim.context()).is_empty());
    let city = regions(sim.context().services.get::<NodeTable>())[0].city;
    let events = vec![
        HistoryEvent {
            kind: HistoryKind::CropFailure,
            region: 0,
            node: city,
            turn: 0,
        },
        HistoryEvent {
            kind: HistoryKind::NewRoad,
            region: 0,
            node: city,
            turn: 50,
        },
    ];
    std::sync::Arc::make_mut(&mut sim.context_mut().services.database)
        .config
        .world_prehistory_weeks = 52;
    sim.context_mut()
        .world
        .add(HistoryLog::new(events))
        .unwrap();
    assert!(views::chronicle(sim.context()).is_empty());
    apply_due(sim.context_mut()).unwrap();
    let hash = sim.world_hash();
    assert_eq!(
        views::chronicle(sim.context()),
        vec![views::ChronicleView {
            kind: "CropFailure".into(),
            place: city,
            turn: 0,
        }]
    );
    assert_eq!(sim.world_hash(), hash);

    // A real prehistory exposes every applied kind with its actual place and application turn.
    let source = common::sample_config(&["world.prehistory_weeks,52"]);
    let db = fes_data::database::GameDatabase::load(&source).unwrap();
    let map = fes_data::MapDef::load(&source).unwrap();
    let sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let log = sim.world().get::<HistoryLog>();
    let chronicle = views::chronicle(sim.context());
    assert!(!chronicle.is_empty());
    assert_eq!(chronicle.len(), log.applied().len());
    for (row, applied) in chronicle.iter().zip(log.applied()) {
        assert_eq!(row.kind, format!("{:?}", applied.event.kind));
        assert_eq!((row.place, row.turn), (applied.event.node, applied.turn));
    }
}
