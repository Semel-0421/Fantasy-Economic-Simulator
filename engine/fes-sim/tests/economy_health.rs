//! The economy-flow health check (spec section 9): free mode, 30 years, seeds 1 to 3. Run explicitly when evaluating economy-flow balance.
//!
//! Run with: `cargo test --release -p fes-sim --test integration economy_health:: -- --ignored --nocapture`
use crate::common;
#[path = "common/freight.rs"]
mod freight;

use common::price_gap::price_gap;
use fes_core::testing::free_data_dir;
use fes_core::QualityGrade;
use fes_data::FileDataSource;
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::requests::tally::{PosterKind, RequestTally};
use fes_sim::agents::requests::{RequestBoard, RequestFilled};
use fes_sim::agents::FacilityTable;
use fes_sim::context::SimContext;
use fes_sim::economy::MarketStore;
use fes_sim::error::SimError;
use fes_sim::module::{Module, SimBuilder};
use fes_sim::pipeline::{sim_order, SimPhase, System};
use fes_sim::stats::GoodsRecord;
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
    /// Actual units sold this year, observed at the end of each week.
    traded: [[i64; GOODS.len()]; YEARS],
    /// Completed requests (events, not units), used separately for the activity check.
    fulfilled_requests: [[i64; GOODS.len()]; YEARS],
    /// Weekly closes with at least one unreserved request for the good.
    open_request_weeks: [[i32; GOODS.len()]; YEARS],
}

type Shared = Arc<Mutex<Stats>>;

/// The year a week of play falls in; weeks count from the player's arrival (`StartMark`).
fn year_of(weeks: i32) -> usize {
    ((weeks / WEEKS) as usize).min(YEARS - 1)
}

impl Stats {
    fn observe_open_requests(&mut self, year: usize, world: &fes_sim::WorldState) -> i128 {
        let weights = &world.get::<MarketStore>().good_weight;
        let mut open_weight = 0_i128;
        let mut open_goods = [false; GOODS.len()];
        for request in world
            .get::<RequestBoard>()
            .requests()
            .iter()
            .filter(|r| !r.closed && r.open > 0)
        {
            open_weight += i128::from(request.open) * i128::from(weights[request.good as usize]);
            let base = request.good / QualityGrade::COUNT as i32;
            if let Some(slot) = self.watched.iter().position(|&g| g == base) {
                open_goods[slot] = true;
            }
        }
        for (weeks, open) in self.open_request_weeks[year].iter_mut().zip(open_goods) {
            *weeks += i32::from(open);
        }
        open_weight
    }

    fn observe_trades(&mut self, turn: i32, year: usize, goods: &[GoodsRecord]) {
        for sale in goods.iter().rev().take_while(|sale| sale.turn == turn) {
            let base = sale.good / QualityGrade::COUNT as i32;
            if let Some(slot) = self.watched.iter().position(|&g| g == base) {
                self.traded[year][slot] += sale.qty;
            }
        }
    }
}

/// Include finance-phase settlements before the end-of-turn quarterly close clears the journal.
struct WeeklySales(Shared);

impl System for WeeklySales {
    fn id(&self) -> &'static str {
        "test.health_weekly_sales"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Cleanup
    }
    fn order(&self) -> i32 {
        sim_order::LATE
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if !ctx.player_started() {
            return Ok(());
        }
        let year = year_of(ctx.player_weeks());
        self.0
            .lock()
            .unwrap()
            .observe_trades(ctx.turn(), year, ctx.world.journal.goods());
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
        b.add_system(Box::new(WeeklySales(Arc::clone(&self.0))))
    }
}

/// What one seed's run measured.
struct Run {
    stats: Stats,
    facilities: usize,
    gap: (usize, usize, Vec<String>),
    /// Request-board units from the player's arrival to the end.
    requests: RequestTally,
}

fn share(part: i64, whole: i64) -> f64 {
    100.0 * part as f64 / whole.max(1) as f64
}

/// Units asked for (posted and topped up) and delivered, both poster kinds together.
fn delivered_share(t: &RequestTally) -> f64 {
    let asked: i64 = t.posted.iter().chain(&t.topped_up).sum();
    share(t.delivered.iter().sum(), asked)
}

/// `seed N: request units posted+topped A, delivered B (P%), expired C (Q%) [town | facility]`.
fn request_line(seed: u64, t: &RequestTally) -> String {
    let kinds = [PosterKind::Town as usize, PosterKind::Facility as usize];
    let asked = kinds.map(|k| t.posted[k] + t.topped_up[k]);
    let part = |units: &[i64; 2]| {
        let [town, facility] = [0, 1].map(|i| (units[kinds[i]], share(units[kinds[i]], asked[i])));
        format!(
            "{} ({:.1}%) | {} ({:.1}%)",
            town.0, town.1, facility.0, facility.1
        )
    };
    format!(
        "seed {seed}: request units posted+topped {} | {}, delivered {}, expired {} [town | facility]",
        asked[0],
        asked[1],
        part(&t.delivered),
        part(&t.expired)
    )
}

fn run(seed: u64) -> Run {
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
    let arrival = sim.request_tally();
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
                s.fulfilled_requests[year_of(e.turn - start)][slot] += 1;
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
        let open_weight = stats
            .lock()
            .unwrap()
            .observe_open_requests(year_of(turn), sim.world());
        open_weight_weeks += open_weight;
        weeks_with_open_requests += i32::from(open_weight > 0);
        if turn == 3 * WEEKS - 1 {
            gap = price_gap(&sim);
        }
    }
    let weeks = YEARS as i32 * WEEKS;
    println!("seed {seed}: mean weekly merchant arrival weight {:.1}; mean weekly unreserved request weight {:.1}; backlog at {weeks_with_open_requests}/{weeks} weekly closes",
        arrived_weight as f64 / f64::from(weeks), open_weight_weeks as f64 / f64::from(weeks));
    let requests = since(&sim.request_tally(), &arrival);
    drop(sim);
    let stats = Arc::try_unwrap(stats)
        .ok()
        .expect("one owner")
        .into_inner()
        .unwrap();
    Run {
        stats,
        facilities,
        gap,
        requests,
    }
}

/// The unit counts between two snapshots.
fn since(now: &RequestTally, then: &RequestTally) -> RequestTally {
    let less = |a: [i64; 2], b: [i64; 2]| [a[0] - b[0], a[1] - b[1]];
    RequestTally {
        posted: less(now.posted, then.posted),
        topped_up: less(now.topped_up, then.topped_up),
        reserved: less(now.reserved, then.reserved),
        delivered: less(now.delivered, then.delivered),
        expired: less(now.expired, then.expired),
        lost: less(now.lost, then.lost),
        ..*now
    }
}

/// Every tracked good sells or fills a request each year.
fn check_goods(seed: u64, s: &Stats, failures: &mut Vec<String>) {
    for (slot, good) in GOODS.iter().enumerate() {
        let units: i64 = s.traded.iter().map(|year| year[slot]).sum();
        let minimum = s.traded.iter().map(|year| year[slot]).min().unwrap();
        let requests: i64 = s.fulfilled_requests.iter().map(|year| year[slot]).sum();
        println!("seed {seed}, {good}: {units} units sold over {YEARS} years; annual minimum {minimum}; {requests} completed requests");
        let idle: Vec<usize> = (0..YEARS)
            .filter(|&y| s.traded[y][slot] == 0 && s.fulfilled_requests[y][slot] == 0)
            .map(|y| y + 1)
            .collect();
        for &year in &idle {
            let weeks = s.open_request_weeks[year - 1][slot];
            println!("seed {seed}, {good}, year {year}: unreserved requests at {weeks}/{WEEKS} weekly closes");
        }
        if !idle.is_empty() {
            failures.push(format!(
                "seed {seed}: {good} had no sales or completed requests in years {idle:?}"
            ));
        }
    }
}

/// Balance acceptance criteria from the economy-flow plan, Task 8.
#[test]
#[ignore = "30-year, three-seed economy-flow balance study"]
fn economy_health() {
    let mut failures = Vec::new();
    let mut open = Vec::new();
    let mut open_requests = Vec::new();
    for seed in 1..=3u64 {
        let started = std::time::Instant::now();
        let Run {
            stats: s,
            facilities,
            gap,
            requests,
        } = run(seed);
        println!("{}", request_line(seed, &requests));
        open_requests.push(format!(
            "seed {seed}: delivered {:.1}% of requested units",
            delivered_share(&requests)
        ));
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
        check_goods(seed, &s, &mut failures);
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
    for line in &open_requests {
        println!("OPEN (requests): {line}");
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

#[test]
fn annual_units_use_only_this_weeks_filled_sales_across_grades() {
    use fes_sim::stats::Account;
    let sale = |turn, good, qty| GoodsRecord {
        seller: Account::Group(0),
        buyer: Account::Households(1),
        turn,
        good,
        qty,
        value: 5 * qty,
    };
    let grades = QualityGrade::COUNT as i32;
    let rows = [
        sale(51, grades, 99),
        sale(52, grades, 3),
        sale(52, grades + 1, 7),
        sale(52, 4 * grades, 2),
    ];
    let mut stats = Stats {
        watched: vec![1, 2, 3],
        ..Stats::default()
    };
    stats.observe_trades(51, 0, &rows[..1]);
    stats.observe_trades(52, 1, &rows);
    assert_eq!(stats.traded[0], [99, 0, 0]);
    assert_eq!(stats.traded[1], [10, 0, 0]);
}

#[test]
fn counts_finance_order_collection_before_the_quarter_closes() {
    use fes_sim::agents::{order_system::OrderSystem, AgentTable, OrderTable};
    use fes_sim::clock::WEEKS_PER_QUARTER;
    use fes_sim::stats::Account;
    use fes_sim::TurnPipeline;

    let mut sim = common::build_sample(&["orders.lead_weeks,1"]);
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0];
    let market = ctx.world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    let base = market.cell_good[cell] / QualityGrade::COUNT as i32;
    common::set_owner_offer(market, cell, Account::Facility(0), 2);
    market.price[cell] = 10;
    ctx.world.get_mut::<AgentTable>().cash[0] = 20;
    ctx.world
        .get_mut::<OrderTable>()
        .add(0, node, cell as i32, 2, 0, 0);
    ctx.clock_mut().turn = WEEKS_PER_QUARTER - 2;
    OrderSystem.execute(ctx).unwrap();
    ctx.clock_mut().advance();
    let stats: Shared = Arc::default();
    stats.lock().unwrap().watched.push(base);
    let mut pipeline = TurnPipeline::new(vec![
        Box::new(WeeklySales(Arc::clone(&stats))),
        Box::new(OrderSystem),
    ]);
    pipeline.advance(ctx).unwrap();
    assert!(ctx.world.journal.goods().is_empty());
    assert_eq!(stats.lock().unwrap().traded[0][0], 2);
}
