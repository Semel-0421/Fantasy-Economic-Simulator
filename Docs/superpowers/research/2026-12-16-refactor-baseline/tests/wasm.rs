//! The profile pass in wasm32 under Node, timed with `performance.now` (the caller clock), printing
//! the same CSV as the native binary. Ignored by default; run one case with `--include-ignored
//! --nocapture` (see README.md). Smoke runs: `FES_WASM_WEEKS` and `FES_WASM_STARTUP_LIMIT` at
//! build time shorten the run.
#![cfg(target_arch = "wasm32")]
use fes_data::InMemoryDataSource;
use fes_refactor_baseline::{Pass, Profiler, Run, HEADER};
use fes_sim::scenario::ScenarioDef;
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::{console_log, wasm_bindgen_test};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

macro_rules! data {
    ($dir:literal: $($name:literal),*) => {
        [$(($name, include_str!(concat!("../../../../../data/", $dir, "/", $name)))),*]
    };
}

const FULLSCALE: [(&str, &str); 11] = data!("fullscale":
    "config.csv", "eras.csv", "events.csv", "facilities.csv", "goods.csv", "history_events.csv",
    "map_nodes.csv", "map_routes.csv", "market_profiles.csv", "recipes.csv", "specialties.csv"
);
const S1: &str = include_str!("../../../../../data/scenarios/s1_first_venture.ron");

fn now() -> f64 {
    performance_now()
}

fn env_i32(value: Option<&str>) -> Option<i32> {
    value.map(|v| v.parse().expect("an integer"))
}

fn profile(dataset: &str, scenario: Option<ScenarioDef>, seed: u64, weeks: i32) {
    let mut source = InMemoryDataSource::new();
    for (name, text) in FULLSCALE {
        source.add(name, text.strip_prefix('\u{feff}').unwrap_or(text));
    }
    let run = Run {
        dataset,
        source: &source,
        scenario,
        seed,
        weeks: env_i32(option_env!("FES_WASM_WEEKS")).unwrap_or(weeks),
        startup_limit: env_i32(option_env!("FES_WASM_STARTUP_LIMIT")),
    };
    console_log!("{HEADER}");
    let mut out = |line: &str| console_log!("{line}");
    Profiler::new(&run, Pass::Profile, now, &mut out)
        .run()
        .expect("run");
}

#[wasm_bindgen_test]
#[ignore]
fn fullscale_seed1() {
    profile("fullscale", None, 1, 52);
}

#[wasm_bindgen_test]
#[ignore]
fn s1_seed11() {
    let def = ScenarioDef::parse(S1).expect("scenario");
    let seed = def.seed;
    profile("s1", Some(def), seed, 0);
}
