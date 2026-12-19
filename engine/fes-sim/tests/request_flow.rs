//! Request-board flow study (request-board plan, Task 2): free data with `FES_STUDY_CONFIG` applied,
//! `FES_STUDY_YEARS` years, seeds `FES_STUDY_SEEDS`. Prints per year the tally counts and per run
//! the delivered and expired shares by poster kind (of the units on offer: open at the player's
//! arrival plus posted and topped up since), the decision shares, lots taken, bankruptcies,
//! the year-3 price-gap pass share and wall seconds; one tab-separated `STUDY` line per seed.
//!
//! Run with: `FES_STUDY_YEARS=1 FES_STUDY_SEEDS=1 cargo test --release -p fes-sim --all-features
//! --test integration request_flow:: -- --ignored --nocapture`
use crate::common;

use common::price_gap::price_gap;
use common::study_config;
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::requests::tally::{PosterKind, RequestOutcome, RequestTally};
use fes_sim::agents::requests::RequestBoard;
use fes_sim::agents::FacilityTable;
use fes_sim::{Simulation, SimulationBuilder};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const WEEKS: i32 = 52;
const KINDS: [(PosterKind, &str); 2] = [
    (PosterKind::Town, "town"),
    (PosterKind::Facility, "facility"),
];
const OUTCOMES: [RequestOutcome; RequestOutcome::COUNT] = [
    RequestOutcome::HasCargo,
    RequestOutcome::NoBudget,
    RequestOutcome::Barred,
    RequestOutcome::PosterFull,
    RequestOutcome::NoSource,
    RequestOutcome::NoRoad,
    RequestOutcome::UnderFixedCost,
    RequestOutcome::NoLot,
    RequestOutcome::NoProfit,
    RequestOutcome::LostToTrade,
    RequestOutcome::Taken,
];
/// The outcomes counted once per decision point (the others once per weighed request).
const DECISIONS: [RequestOutcome; 4] = [
    RequestOutcome::HasCargo,
    RequestOutcome::NoBudget,
    RequestOutcome::LostToTrade,
    RequestOutcome::Taken,
];

/// The counts between two snapshots.
fn since(now: &RequestTally, then: &RequestTally) -> RequestTally {
    let units = |a: [i64; 2], b: [i64; 2]| [a[0] - b[0], a[1] - b[1]];
    let mut decisions = now.decisions;
    for (d, t) in decisions.iter_mut().zip(then.decisions) {
        *d -= t;
    }
    RequestTally {
        decisions,
        weighed: now.weighed - then.weighed,
        picks: now.picks - then.picks,
        posted: units(now.posted, then.posted),
        topped_up: units(now.topped_up, then.topped_up),
        reserved: units(now.reserved, then.reserved),
        delivered: units(now.delivered, then.delivered),
        expired: units(now.expired, then.expired),
        lost: units(now.lost, then.lost),
    }
}

fn pct(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        100.0 * part / whole
    } else {
        0.0
    }
}

/// Units still on the board by poster kind (units in flight are reserved).
fn open_now(sim: &Simulation) -> [i64; 2] {
    let mut open = [0; 2];
    for q in sim.world().get::<RequestBoard>().requests() {
        if !q.closed {
            open[PosterKind::of(q.poster) as usize] += q.outstanding();
        }
    }
    open
}

fn print_counts(label: &str, t: &RequestTally) {
    for (kind, name) in KINDS {
        let k = kind as usize;
        println!(
            "{label} {name}: posted {} topped {} reserved {} delivered {} expired {} lost {}",
            t.posted[k], t.topped_up[k], t.reserved[k], t.delivered[k], t.expired[k], t.lost[k]
        );
    }
    let outcomes: Vec<String> = OUTCOMES
        .iter()
        .map(|&o| format!("{o:?} {}", t.decision(o)))
        .collect();
    println!(
        "{label} decisions: weighed {} picks {}; {}",
        t.weighed,
        t.picks,
        outcomes.join(", ")
    );
}

/// What one seed's run measured.
struct Run {
    tally: RequestTally,
    /// Units open at the player's arrival, by poster kind.
    open_start: [i64; 2],
    bankrupt: Vec<i32>,
    facilities: usize,
    gap: Option<(usize, usize)>,
    seconds: f64,
}

impl Run {
    /// Units on offer during the run: open at the start, posted and topped up.
    fn offered(&self, k: usize) -> i64 {
        self.open_start[k] + self.tally.posted[k] + self.tally.topped_up[k]
    }

    fn bankrupt_pct(&self, year: usize) -> f64 {
        pct(f64::from(self.bankrupt[year]), self.facilities as f64)
    }

    /// Year 1 and the worst later year (the `economy_health` rule).
    fn bankruptcies(&self) -> (f64, f64) {
        let worst = (1..self.bankrupt.len())
            .map(|y| self.bankrupt_pct(y))
            .fold(0.0, f64::max);
        (self.bankrupt_pct(0), worst)
    }

    fn gap_pct(&self) -> Option<f64> {
        self.gap
            .map(|(passed, checked)| pct(passed as f64, checked as f64))
    }
}

fn build(seed: u64) -> Simulation {
    let source = study_config::free_with(&study_config::overrides());
    SimulationBuilder::from_data(&source, seed)
        .expect("builder")
        .build()
        .expect("build")
}

fn run(seed: u64, years: usize) -> Run {
    let started = Instant::now();
    let mut sim = build(seed);
    let facilities = sim.world().get::<FacilityTable>().count();
    let start = sim.world().get::<fes_sim::world::StartMark>().turn;
    let bankrupt = Arc::new(Mutex::new(vec![0; years]));
    let into = Arc::clone(&bankrupt);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            let year = (((e.turn - start) / WEEKS) as usize).min(years - 1);
            if (e.facility as usize) < facilities {
                into.lock().unwrap()[year] += 1;
            }
            Ok(())
        });
    let first = sim.request_tally();
    let open_start = open_now(&sim);
    let mut year_start = first;
    let mut gap = None;
    for turn in 0..years as i32 * WEEKS {
        sim.step().expect("step");
        if turn == 3 * WEEKS - 1 {
            let (passed, checked, _) = price_gap(&sim);
            gap = Some((passed, checked));
        }
        if (turn + 1) % WEEKS == 0 {
            let now = sim.request_tally();
            print_counts(
                &format!("seed {seed} year {}", (turn + 1) / WEEKS),
                &since(&now, &year_start),
            );
            year_start = now;
        }
    }
    let tally = since(&sim.request_tally(), &first);
    drop(sim);
    let bankrupt = Arc::try_unwrap(bankrupt).unwrap().into_inner().unwrap();
    Run {
        tally,
        open_start,
        bankrupt,
        facilities,
        gap,
        seconds: started.elapsed().as_secs_f64(),
    }
}

fn report(seed: u64, years: usize, r: &Run) {
    let t = &r.tally;
    print_counts(&format!("seed {seed} run"), t);
    for (kind, name) in KINDS {
        let k = kind as usize;
        let whole = r.offered(k) as f64;
        println!(
            "seed {seed} {name}: delivered {:.1}%, expired {:.1}% of {} units on offer ({} open at the start)",
            pct(t.delivered[k] as f64, whole),
            pct(t.expired[k] as f64, whole),
            r.offered(k),
            r.open_start[k]
        );
    }
    let points: u64 = DECISIONS.iter().map(|&o| t.decision(o)).sum();
    let shares: Vec<String> = OUTCOMES
        .iter()
        .map(|&o| {
            let whole = if DECISIONS.contains(&o) {
                points
            } else {
                t.weighed
            };
            format!("{o:?} {:.1}%", pct(t.decision(o) as f64, whole as f64))
        })
        .collect();
    println!(
        "seed {seed} shares (decision points over {points}, refusals over {} weighed): {}",
        t.weighed,
        shares.join(", ")
    );
    let (first, worst) = r.bankruptcies();
    let gap = r.gap_pct().map_or("n/a".to_string(), |g| format!("{g:.1}"));
    println!(
        "seed {seed}: lots taken {}; bankruptcies year 1 {first:.1}%, worst later year {worst:.1}%; year-3 price gaps pass {gap}%; {:.1} s",
        t.decision(RequestOutcome::Taken),
        r.seconds
    );
    let mut cells = vec![seed.to_string(), years.to_string()];
    for (kind, _) in KINDS {
        let k = kind as usize;
        let whole = r.offered(k) as f64;
        cells.push(r.offered(k).to_string());
        cells.push(t.delivered[k].to_string());
        cells.push(format!("{:.2}", pct(t.delivered[k] as f64, whole)));
        cells.push(format!("{:.2}", pct(t.expired[k] as f64, whole)));
    }
    cells.push(t.weighed.to_string());
    cells.extend(OUTCOMES.iter().map(|&o| t.decision(o).to_string()));
    cells.push(format!("{first:.2}"));
    cells.push(format!("{worst:.2}"));
    cells.push(gap);
    cells.push(format!("{:.1}", r.seconds));
    println!("STUDY\t{}", cells.join("\t"));
}

fn header() -> String {
    let mut cells = vec!["seed", "years"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    for (_, name) in KINDS {
        for column in ["offered", "delivered", "delivered%", "expired%"] {
            cells.push(format!("{name}_{column}"));
        }
    }
    cells.push("weighed".into());
    cells.extend(OUTCOMES.iter().map(|o| format!("{o:?}")));
    for column in ["bankrupt_y1%", "bankrupt_worst%", "gap_pass%", "seconds"] {
        cells.push(column.into());
    }
    format!("STUDY\t{}", cells.join("\t"))
}

#[test]
#[ignore = "request-board study: years of free-data play per seed"]
fn request_flow_study() {
    let years = study_config::years();
    assert!(years >= 1, "FES_STUDY_YEARS >= 1");
    println!(
        "config overrides: {:?}; years {years}; seeds {:?}",
        study_config::overrides(),
        study_config::seeds()
    );
    println!("{}", header());
    for seed in study_config::seeds() {
        let r = run(seed, years);
        report(seed, years, &r);
    }
}
