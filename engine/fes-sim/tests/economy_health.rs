//! The economy-flow health check (spec section 9): free mode, 30 years, seeds 1 to 3. Run explicitly when evaluating economy-flow balance.
//!
//! Run with: `cargo test --release -p fes-sim --test economy_health -- --ignored --nocapture`
mod common;
#[path = "common/freight.rs"]
mod freight;

use common::price_gap::price_gap;
use fes_core::testing::free_data_dir;
use fes_core::QualityGrade;
use fes_data::FileDataSource;
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::requests::{RequestBoard, RequestFilled};
use fes_sim::agents::FacilityTable;
use fes_sim::context::SimContext;
use fes_sim::economy::MarketStore;
use fes_sim::error::SimError;
use fes_sim::module::{Module, SimBuilder};
use fes_sim::pipeline::{SimPhase, System};
use fes_sim::SimulationBuilder;
use std::sync::{Arc, Mutex};

const YEARS: usize = 30;
const WEEKS: i32 = 52;
const GOODS: [&str; 3] = ["bread", "clothes", "hand_tools"];

/// What the probes collect, per year.
#[derive(Default)]
struct Stats {
    /// Base-good indices of the watched goods.
    watched: Vec<i32>,
    bankrupt: [i32; YEARS],
    /// Units traded per watched good: what the market sold out of supply and stock when it repriced.
    traded: [[i64; GOODS.len()]; YEARS],
    /// Requests for a watched good delivered in full, a year: units bought by delivery.
    delivered: [[i64; GOODS.len()]; YEARS],
    /// Supply and stock of every cell just before the pricing system runs.
    pre_supply: Vec<i32>,
    pre_stock: Vec<i32>,
}

type Shared = Arc<Mutex<Stats>>;

/// The year a week of play falls in; weeks count from the player's arrival (`StartMark`).
fn year_of(weeks: i32) -> usize {
    ((weeks / WEEKS) as usize).min(YEARS - 1)
}

/// Remembers supply and stock just before pricing (production, merchants and facilities are done).
struct BeforePricing(Shared);

impl System for BeforePricing {
    fn id(&self) -> &'static str {
        "test.health_before_pricing"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Markets
    }
    fn order(&self) -> i32 {
        99
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if !ctx.player_started() {
            return Ok(());
        }
        let m = ctx.world.get::<MarketStore>();
        let mut s = self.0.lock().unwrap();
        s.pre_supply.clone_from(&m.supply);
        s.pre_stock.clone_from(&m.stock);
        Ok(())
    }
}

/// After pricing: a cell that repriced (supply and demand back to zero) sold what supply and stock
/// lost, which is `min(demand, supply + stock)` of the pricing step: household and facility buying.
struct AfterPricing(Shared);

impl System for AfterPricing {
    fn id(&self) -> &'static str {
        "test.health_after_pricing"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Markets
    }
    fn order(&self) -> i32 {
        101
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if !ctx.player_started() {
            return Ok(());
        }
        let year = year_of(ctx.player_weeks());
        let m = ctx.world.get::<MarketStore>();
        let mut s = self.0.lock().unwrap();
        for c in 0..m.cell_count() {
            let base = m.cell_good[c] / QualityGrade::COUNT as i32;
            let Some(slot) = s.watched.iter().position(|&g| g == base) else {
                continue;
            };
            let repriced = m.supply[c] == 0 && m.demand[c] == 0;
            if repriced {
                let sold =
                    i64::from(s.pre_supply[c]) + i64::from(s.pre_stock[c]) - i64::from(m.stock[c]);
                s.traded[year][slot] += sold.max(0);
            }
        }
        Ok(())
    }
}

struct Probes(Shared);

impl Module for Probes {
    fn id(&self) -> &'static str {
        "test.health_probes"
    }
    fn requires(&self) -> &[&'static str] {
        &["world", "economy", "agents"]
    }
    fn register(&self, b: &mut SimBuilder) -> Result<(), SimError> {
        b.add_system(Box::new(BeforePricing(Arc::clone(&self.0))))?;
        b.add_system(Box::new(AfterPricing(Arc::clone(&self.0))))
    }
}

fn run(seed: u64) -> (Stats, usize, (usize, usize, Vec<String>)) {
    let source = FileDataSource::new(free_data_dir());
    let stats: Shared = Arc::default();
    let sim = SimulationBuilder::from_data(&source, seed)
        .expect("builder")
        .add_module(Box::new(Probes(Arc::clone(&stats))))
        .expect("probes");
    let mut sim = sim.build().expect("build");
    {
        let db = &sim.context().services.database;
        let mut s = stats.lock().unwrap();
        let base = |key: &str| db.try_get_good(key, QualityGrade::Mid).expect(key).0 / 4;
        s.watched = GOODS.iter().map(|k| base(k)).collect();
    }
    // Facilities alive at arrival (ids are stable, new ones are appended) and the arrival turn.
    let facilities = sim.world().get::<FacilityTable>().count();
    let start = sim.world().get::<fes_sim::world::StartMark>().turn;
    let into = Arc::clone(&stats);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            if (e.facility as usize) < facilities {
                into.lock().unwrap().bankrupt[year_of(e.turn - start)] += 1;
            }
            Ok(())
        });
    let filled = Arc::clone(&stats);
    sim.context_mut()
        .events
        .subscribe::<RequestFilled>(move |e, _| {
            let mut s = filled.lock().unwrap();
            let base = e.good / QualityGrade::COUNT as i32;
            if let Some(slot) = s.watched.iter().position(|&g| g == base) {
                s.delivered[year_of(e.turn - start)][slot] += 1;
            }
            Ok(())
        });
    let mut gap = (0, 0, Vec::new());
    let mut arrived_weight = 0_i128;
    let mut open_weight_weeks = 0_i128;
    let mut weeks_with_open_requests = 0;
    for turn in 0..YEARS as i32 * WEEKS {
        let loads = freight::OutboundLoads::observe(&sim);
        sim.step().expect("step");
        arrived_weight += i128::from(loads.arrived_weight(&sim));
        let world = sim.world();
        let weights = &world.get::<MarketStore>().good_weight;
        let open_weight: i128 = world
            .get::<RequestBoard>()
            .requests()
            .iter()
            .filter(|r| !r.closed && r.open > 0)
            .map(|r| i128::from(r.open) * i128::from(weights[r.good as usize]))
            .sum();
        open_weight_weeks += open_weight;
        weeks_with_open_requests += i32::from(open_weight > 0);
        if turn == 3 * WEEKS - 1 {
            gap = price_gap(&sim);
        }
    }
    let weeks = YEARS as i32 * WEEKS;
    println!("seed {seed}: mean weekly merchant arrival weight {:.1}; mean weekly unreserved request weight {:.1}; backlog at {weeks_with_open_requests}/{weeks} weekly closes",
        arrived_weight as f64 / f64::from(weeks), open_weight_weeks as f64 / f64::from(weeks));
    drop(sim);
    let stats = Arc::try_unwrap(stats)
        .ok()
        .expect("one owner")
        .into_inner()
        .unwrap();
    (stats, facilities, gap)
}

/// Balance acceptance criteria from the economy-flow plan, Task 8.
#[test]
#[ignore = "30-year, three-seed economy-flow balance study"]
fn economy_health() {
    let mut failures = Vec::new();
    let mut open = Vec::new();
    for seed in 1..=3u64 {
        let started = std::time::Instant::now();
        let (s, facilities, gap) = run(seed);
        println!(
            "seed {seed}: {facilities} facilities at start, {:?}",
            started.elapsed()
        );
        let pct = |y: usize| 100.0 * f64::from(s.bankrupt[y]) / facilities as f64;
        if pct(0) >= 10.0 {
            failures.push(format!(
                "seed {seed}: year-1 bankruptcies {:.1}% >= 10%",
                pct(0)
            ));
        }
        let worst = (1..YEARS).map(pct).fold(0.0, f64::max);
        if worst > 20.0 {
            failures.push(format!(
                "seed {seed}: later-year bankruptcies up to {worst:.1}% > 20%"
            ));
        }
        for (slot, good) in GOODS.iter().enumerate() {
            let idle: Vec<usize> = (0..YEARS)
                .filter(|&y| s.traded[y][slot] + s.delivered[y][slot] == 0)
                .map(|y| y + 1)
                .collect();
            if !idle.is_empty() {
                failures.push(format!(
                    "seed {seed}: {good} traded in no unit in years {idle:?}"
                ));
            }
        }
        println!(
            "seed {seed}: year-3 price gaps: {}/{} entries pass ({:.1}%), failing goods: {}",
            gap.0,
            gap.1,
            100.0 * gap.0 as f64 / gap.1.max(1) as f64,
            gap.2.join(", ")
        );
        if gap.1 == 0 {
            failures.push(format!("seed {seed}: no city pair joined by a road"));
        } else if (gap.0 as f64) < 0.8 * gap.1 as f64 {
            open.push(format!(
                "seed {seed}: price gaps pass in {}/{} (pair, good) entries",
                gap.0, gap.1
            ));
        }
    }
    for line in &open {
        println!("OPEN (price gaps): {line}");
    }
    assert!(
        failures.is_empty(),
        "economy health failed:
{}",
        failures.join(
            "
"
        )
    );
}
