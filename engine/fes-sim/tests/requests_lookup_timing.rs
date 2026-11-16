//! Run explicitly in native release, without concurrent builds or benchmarks.
use fes_core::testing::fullscale_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::SimulationBuilder;
use std::time::Instant;

#[test]
#[ignore = "isolated native release performance measurement"]
fn sized_fullscale_turns_stay_below_one_second() {
    if cfg!(debug_assertions) {
        panic!("run with --release");
    }
    let mut sized_worst = 0.0_f64;
    for sized in [true, false] {
        let source = FileDataSource::new(fullscale_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_sized_start = sized;
        db.config.world_prehistory_weeks = 0;
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 1)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let mut samples = Vec::new();
        for turn in 0..10 {
            let now = Instant::now();
            let report = sim.step().unwrap();
            let ms = now.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(report.turn, turn);
            samples.push(ms);
            println!(
                "sized={sized} turn={turn} ms={ms:.6} hash={}",
                sim.world_hash()
            );
            if let Some(dir) = std::env::var_os("FES_LOOKUP_SNAPSHOTS") {
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("{sized}-{turn}.save")),
                    sim.save(),
                )
                .unwrap();
            }
        }
        let worst = samples.iter().copied().fold(0.0_f64, f64::max);
        let average = samples.iter().sum::<f64>() / samples.len() as f64;
        println!("seed=1 prehistory=0 sized={sized} average_ms={average:.6} worst_ms={worst:.6}");
        if sized {
            sized_worst = worst;
        }
    }
    assert!(
        sized_worst < 1000.0,
        "sized worst turn {sized_worst:.6} ms exceeds 1 s"
    );
}
