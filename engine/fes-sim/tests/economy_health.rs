//! The economy-flow health check (spec section 9), as a printing harness for now: free mode, 30
//! years, seeds 1 to 3. Task 8 turns the printout into asserts.
//!
//! Run with: `cargo test --release -p fes-sim --test economy_health -- --ignored --nocapture`
use fes_core::testing::free_data_dir;
use fes_core::QualityGrade;
use fes_data::FileDataSource;
use fes_sim::agents::nobles::NobleState;
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::requests::{Poster, RequestExpired, RequestFilled, RequestPosted};
use fes_sim::agents::{DemandForecast, FacilityTable};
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
    /// Base-good index of the watched goods, then of the cart.
    watched: Vec<i32>,
    cart: i32,
    bankrupt: [i32; YEARS],
    /// Units traded per watched good: what the market sold out of supply and stock when it repriced.
    traded: [[i64; GOODS.len()]; YEARS],
    carts_made: [i64; YEARS],
    /// Town requests posted a year, and the houses with an empty purse at the end of the year.
    town_posted: [i64; YEARS],
    /// Requests delivered in full, and requests that ended unfilled, a year.
    filled: [i64; YEARS],
    expired: [i64; YEARS],
    dry_houses: [i32; YEARS],
    /// Supply and stock of every cell just before the pricing system runs.
    pre_supply: Vec<i32>,
    pre_stock: Vec<i32>,
}

type Shared = Arc<Mutex<Stats>>;

fn year_of(turn: i32) -> usize {
    ((turn / WEEKS) as usize).min(YEARS - 1)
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
        let year = year_of(ctx.turn());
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

/// Counts carts the production system made this turn, right after it ran.
struct AfterProduction(Shared);

impl System for AfterProduction {
    fn id(&self) -> &'static str {
        "test.health_after_production"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }
    fn order(&self) -> i32 {
        50
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let year = year_of(ctx.turn());
        let m = ctx.world.get::<MarketStore>();
        let produced = &ctx.world.get::<DemandForecast>().produced;
        let dry = ctx
            .world
            .get::<NobleState>()
            .cash
            .iter()
            .filter(|&&c| c <= 0)
            .count() as i32;
        let mut s = self.0.lock().unwrap();
        if ctx.turn() % WEEKS == WEEKS - 1 {
            s.dry_houses[year] = dry;
        }
        let cart = s.cart;
        for (good, made) in m.cell_good.iter().zip(produced) {
            if good / QualityGrade::COUNT as i32 == cart {
                s.carts_made[year] += made;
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
        b.add_system(Box::new(AfterPricing(Arc::clone(&self.0))))?;
        b.add_system(Box::new(AfterProduction(Arc::clone(&self.0))))
    }
}

fn run(seed: u64) -> (Stats, usize) {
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
        s.cart = base("cart");
    }
    let facilities = sim.world().get::<FacilityTable>().count();
    let into = Arc::clone(&stats);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            into.lock().unwrap().bankrupt[year_of(e.turn)] += 1;
            Ok(())
        });
    let posted = Arc::clone(&stats);
    sim.context_mut()
        .events
        .subscribe::<RequestPosted>(move |e, _| {
            if matches!(e.poster, Poster::Town(_)) {
                posted.lock().unwrap().town_posted[year_of(e.turn)] += 1;
            }
            Ok(())
        });
    let filled = Arc::clone(&stats);
    sim.context_mut()
        .events
        .subscribe::<RequestFilled>(move |e, _| {
            filled.lock().unwrap().filled[year_of(e.turn)] += 1;
            Ok(())
        });
    let expired = Arc::clone(&stats);
    sim.context_mut()
        .events
        .subscribe::<RequestExpired>(move |e, _| {
            expired.lock().unwrap().expired[year_of(e.turn)] += 1;
            Ok(())
        });
    for _ in 0..YEARS as i32 * WEEKS {
        sim.step().expect("step");
    }
    drop(sim);
    let stats = Arc::try_unwrap(stats)
        .ok()
        .expect("one owner")
        .into_inner()
        .unwrap();
    (stats, facilities)
}

#[test]
#[ignore = "30 years x 3 seeds: run in release with --ignored --nocapture"]
fn economy_health() {
    for seed in 1..=3u64 {
        let started = std::time::Instant::now();
        let (s, facilities) = run(seed);
        println!(
            "seed {seed}: {facilities} facilities at start, {:?}",
            started.elapsed()
        );
        println!(
            "year  bankrupt%   {:>10} {:>10} {:>10}   carts  town_req  dry_houses  filled  expired",
            GOODS[0], GOODS[1], GOODS[2]
        );
        for y in 0..YEARS {
            println!(
                "{:>4}  {:>8.1}   {:>10} {:>10} {:>10}   {:>5}  {:>8}  {:>10}  {:>6}  {:>7}",
                y + 1,
                100.0 * f64::from(s.bankrupt[y]) / facilities as f64,
                s.traded[y][0],
                s.traded[y][1],
                s.traded[y][2],
                s.carts_made[y],
                s.town_posted[y],
                s.dry_houses[y],
                s.filled[y],
                s.expired[y],
            );
        }
        let by_year_5: i64 = s.carts_made[..5].iter().sum();
        println!("seed {seed}: carts produced by year 5: {}", by_year_5 > 0);
    }
}
