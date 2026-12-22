//! Seasons stage 1, Task 0 Step 5: the sold-out base line (scratch, branch
//! `claude/seasons-baseline`, never merged).
//!
//! Builds `data/free` and `data/fullscale` from their own directories and config (seed 1, era 1,
//! their own prehistory), steps 156 turns and prints Task 9's `longest_sold_out` per staple per
//! market, a plains village's grain cells, and the maximum per staple. The same run without the
//! recording must end on the same world hash.
//!
//! Run: `cargo nextest run -p fes-sim --all-features --run-ignored only
//! -E 'test(/^seasons_baseline::/)' --no-capture`
use crate::common;
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{GoodId, QualityGrade};
use fes_data::FileDataSource;
use fes_sim::economy::MarketStore;
use fes_sim::seasons_baseline::{self as rec, longest_sold_out, wanted};
use fes_sim::world::NodeTable;
use fes_sim::Simulation;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const TURNS: usize = 156;
const STAPLES: [&str; 4] = ["grain", "flour", "bread", "porridge"];
/// The full-scale plain (unrecorded) run is skipped when the recorded one took longer, so the
/// test stays under 10 minutes.
const PLAIN_RUN_BUDGET: Duration = Duration::from_secs(240);
/// Whole-test budget (the nextest override stops the test at 540 s): when the recorded run's
/// projection passes it after `PROBE_TURNS` turns, the test prints the time per turn and stops.
const RUN_BUDGET: Duration = Duration::from_secs(500);
const PROBE_TURNS: usize = 2;

/// Per staple, per market (node) holding a cell of it: the cells and the weekly sold-out flags.
struct Track {
    staple: &'static str,
    market: usize,
    cells: Vec<usize>,
    weeks: Vec<bool>,
}

fn build(dir: PathBuf) -> (Simulation, Duration) {
    let start = Instant::now();
    let sim = common::build(&FileDataSource::new(dir), 1);
    (sim, start.elapsed())
}

fn base_key(sim: &Simulation, good: i32) -> &str {
    &sim.context().services.database.good(GoodId(good)).base_key
}

fn tracks(sim: &Simulation) -> Vec<Track> {
    let m = sim.world().get::<MarketStore>();
    let mut out = Vec::new();
    for staple in STAPLES {
        for market in 0..m.market_cell_start.len() {
            let start = m.market_cell_start[market] as usize;
            let end = start + m.market_cell_count[market] as usize;
            let cells: Vec<usize> = (start..end)
                .filter(|&c| base_key(sim, m.cell_good[c]) == staple)
                .collect();
            if !cells.is_empty() {
                out.push(Track {
                    staple,
                    market,
                    cells,
                    weeks: Vec::with_capacity(TURNS),
                });
            }
        }
    }
    out
}

/// Steps `TURNS` turns; with `record`, notes each turn's sold-out flags. Returns the step time,
/// or `None` when the projection of `built + TURNS` turns passes `RUN_BUDGET`.
fn run(
    label: &str,
    sim: &mut Simulation,
    tracks: &mut [Track],
    record: bool,
    built: Duration,
) -> Option<Duration> {
    let cells = sim.world().get::<MarketStore>().price.len();
    if record {
        rec::enable();
        rec::clear(cells);
    } else {
        rec::disable();
    }
    let start = Instant::now();
    for turn in 1..=TURNS {
        sim.step().expect("step");
        if turn % 10 == 0 || turn <= PROBE_TURNS {
            let t = start.elapsed().as_secs_f64();
            println!("{label}: turn {turn} at {t:.1}s ({:.3}s/turn)", t / turn as f64);
        }
        if turn == PROBE_TURNS {
            let per_turn = start.elapsed() / PROBE_TURNS as u32;
            let projected = built + per_turn * TURNS as u32;
            if projected > RUN_BUDGET {
                println!(
                    "{label}: STOP: {:.3}s/turn over {PROBE_TURNS} turns, build {:.1}s, \
                     projected {:.0}s for {TURNS} turns (budget {}s)",
                    per_turn.as_secs_f64(),
                    built.as_secs_f64(),
                    projected.as_secs_f64(),
                    RUN_BUDGET.as_secs()
                );
                rec::disable();
                return None;
            }
        }
        if !record {
            continue;
        }
        let week = rec::snapshot().expect("recording");
        let m = sim.world().get::<MarketStore>();
        for t in tracks.iter_mut() {
            let empty = t.cells.iter().all(|&c| m.shelf_units(c) <= 0);
            let wanted = t.cells.iter().any(|&c| wanted(&week, c));
            t.weeks.push(empty && wanted);
        }
        rec::clear(cells);
    }
    rec::disable();
    Some(start.elapsed())
}

fn report(sim: &Simulation, label: &str, tracks: &[Track]) {
    let ctx = sim.context();
    let map = &ctx.services.map;
    let nodes = ctx.services.get::<NodeTable>();
    assert_eq!(nodes.count(), map.nodes.len(), "node table follows the map");
    let m = sim.world().get::<MarketStore>();
    let name = |market: usize| {
        let n = &map.nodes[market];
        format!("{} ({:?})", n.key, n.level)
    };
    println!("== {label}: longest_sold_out per staple per market ({TURNS} turns) ==");
    for staple in STAPLES {
        let mut rows: Vec<(usize, usize, usize)> = tracks
            .iter()
            .filter(|t| t.staple == staple)
            .map(|t| {
                let total = t.weeks.iter().filter(|&&w| w).count();
                (longest_sold_out(&t.weeks), total, t.market)
            })
            .collect();
        if rows.is_empty() {
            println!("{label} {staple}: not loaded in this era (no market cell)");
            continue;
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
        let over = rows.iter().filter(|r| r.0 > 8).count();
        let any = rows.iter().filter(|r| r.0 > 0).count();
        println!(
            "{label} {staple}: markets {}, with a sold-out week {any}, longest over 8 {over}, MAX {}",
            rows.len(),
            rows[0].0
        );
        for (longest, total, market) in rows.iter().filter(|r| r.0 > 0) {
            println!(
                "  {label} {staple} market {market} {}: longest {longest}, sold-out weeks {total}",
                name(*market)
            );
        }
    }
    // A plains village: its grain cells, through its specialty.
    let village = map.nodes.iter().enumerate().find(|(i, n)| {
        format!("{:?}", n.level) == "Village"
            && n.tags.iter().any(|t| t == "plains")
            && tracks
                .iter()
                .any(|t| t.staple == "grain" && t.market == *i)
    });
    match village {
        None => println!("{label}: no plains village holds a grain cell"),
        Some((v, _)) => {
            println!("{label} plains village {}: grain cells", name(v));
            for t in tracks.iter().filter(|t| t.market == v) {
                for &c in &t.cells {
                    let good = m.cell_good[c];
                    println!(
                        "  cell {c} {} grade {} specialty {} shelf_at_end {} price {}",
                        base_key(sim, good),
                        good % QualityGrade::COUNT as i32,
                        m.cell_specialty[c],
                        m.shelf_units(c),
                        m.price[c],
                    );
                }
                let total = t.weeks.iter().filter(|&&w| w).count();
                println!(
                    "  {} longest {} sold-out weeks {total} weeks {}",
                    t.staple,
                    longest_sold_out(&t.weeks),
                    t.weeks.iter().map(|&w| if w { '#' } else { '.' }).collect::<String>()
                );
            }
        }
    }
    let maxima: Vec<String> = STAPLES
        .iter()
        .map(|s| {
            let max = tracks
                .iter()
                .filter(|t| t.staple == *s)
                .map(|t| longest_sold_out(&t.weeks))
                .max();
            format!("{s} {}", max.map_or("-".to_string(), |x| x.to_string()))
        })
        .collect();
    println!("{label} MAXIMA: {}", maxima.join(", "));
}

fn base_line(label: &str, dir: PathBuf, plain_budget: Option<Duration>) {
    let (mut sim, built) = build(dir.clone());
    let mut tracks = tracks(&sim);
    println!("{label}: build+prehistory {:.1}s", built.as_secs_f64());
    let Some(stepped) = run(label, &mut sim, &mut tracks, true, built) else {
        return;
    };
    let recorded_hash = sim.world_hash();
    println!(
        "{label}: build+prehistory {:.1}s, {TURNS} turns {:.1}s ({:.3}s/turn), hash {recorded_hash:016x}",
        built.as_secs_f64(),
        stepped.as_secs_f64(),
        stepped.as_secs_f64() / TURNS as f64
    );
    report(&sim, label, &tracks);
    drop(sim);
    if plain_budget.is_some_and(|b| built + stepped > b) {
        println!("{label}: plain run skipped (recorded run took {:.1}s)", (built + stepped).as_secs_f64());
        return;
    }
    let (mut plain, built) = build(dir);
    let stepped = run(label, &mut plain, &mut [], false, built).expect("plain run");
    let plain_hash = plain.world_hash();
    println!(
        "{label}: plain run build {:.1}s, turns {:.1}s, hash {plain_hash:016x}",
        built.as_secs_f64(),
        stepped.as_secs_f64()
    );
    assert_eq!(
        recorded_hash, plain_hash,
        "{label}: the recording changed the world"
    );
    println!("{label}: HASH EQUAL with and without the recording");
}

#[test]
#[ignore = "seasons base line: scratch, run by hand"]
fn free() {
    base_line("free", free_data_dir(), None);
}

#[test]
#[ignore = "seasons base line: scratch, run by hand"]
fn fullscale() {
    base_line("fullscale", fullscale_data_dir(), Some(PLAIN_RUN_BUDGET));
}
