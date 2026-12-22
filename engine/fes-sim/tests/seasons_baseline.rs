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
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{GoodId, QualityGrade, WorldLevel};
use fes_data::defs::RecipeLine;
use fes_data::FileDataSource;
use fes_sim::agents::requests::{Poster, RequestBoard};
use fes_sim::agents::{FacilityTable, InputStore};
use fes_sim::economy::MarketStore;
use fes_sim::seasons_baseline::{self as rec, longest_sold_out, wanted};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};
use std::collections::{BTreeMap, BTreeSet};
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
    /// Weeks in which the staple's cells had `bid` (before the guard), `placed` (after it) or
    /// `unmet` (households) above 0, and the sums of each over the run.
    bid_weeks: usize,
    placed_weeks: usize,
    unmet_weeks: usize,
    bid_sum: i64,
    placed_sum: i64,
    unmet_sum: i64,
    /// Weeks that ended with a unit on some grade's shelf.
    shelf_weeks: usize,
}

/// Facility rows before prehistory and at turn 0 (rows are only appended).
struct Founding {
    at_start: usize,
    at_turn0: usize,
}

fn build(dir: PathBuf) -> (Simulation, Duration, Founding) {
    let start = Instant::now();
    // The same path as `common::build` (`build` is `pause_before_prehistory().resume()`).
    let paused = SimulationBuilder::from_data(&FileDataSource::new(dir), 1)
        .expect("builder")
        .pause_before_prehistory()
        .expect("pause");
    let at_start = paused.context().world.get::<FacilityTable>().count();
    let sim = paused.resume().expect("build");
    let at_turn0 = sim.world().get::<FacilityTable>().count();
    (sim, start.elapsed(), Founding { at_start, at_turn0 })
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
                    bid_weeks: 0,
                    placed_weeks: 0,
                    unmet_weeks: 0,
                    bid_sum: 0,
                    placed_sum: 0,
                    unmet_sum: 0,
                    shelf_weeks: 0,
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
    facts: &mut Facts,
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
            println!(
                "{label}: turn {turn} at {t:.1}s ({:.3}s/turn)",
                t / turn as f64
            );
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
        let col = |v: &[i64], c: usize| v.get(c).copied().unwrap_or(0);
        for t in tracks.iter_mut() {
            let empty = t.cells.iter().all(|&c| m.shelf_units(c) <= 0);
            let wanted = t.cells.iter().any(|&c| wanted(&week, c));
            t.weeks.push(empty && wanted);
            let bid: i64 = t.cells.iter().map(|&c| col(&week.bid, c)).sum();
            let placed: i64 = t.cells.iter().map(|&c| col(&week.placed, c)).sum();
            let unmet: i64 = t.cells.iter().map(|&c| col(&week.unmet, c)).sum();
            t.bid_weeks += usize::from(bid > 0);
            t.placed_weeks += usize::from(placed > 0);
            t.unmet_weeks += usize::from(unmet > 0);
            t.bid_sum += bid;
            t.placed_sum += placed;
            t.unmet_sum += unmet;
            t.shelf_weeks += usize::from(!empty);
        }
        facts.note(sim, tracks, &week);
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
    // Markets are node-table indices (sorted by level), not map file order.
    let name = |market: usize| {
        format!(
            "{} ({:?})",
            nodes.key_of(market as i32),
            nodes.level_of(market as i32)
        )
    };
    let map_node = |market: usize| {
        let key = nodes.key_of(market as i32);
        map.nodes
            .iter()
            .find(|n| n.key == key)
            .expect("node in map")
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
    let village = (0..nodes.count()).find(|&i| {
        nodes.level_of(i as i32) == WorldLevel::Village
            && map_node(i).tags.iter().any(|t| t == "plains")
            && tracks.iter().any(|t| t.staple == "grain" && t.market == i)
    });
    match village {
        None => println!("{label}: no plains village holds a grain cell"),
        Some(v) => {
            println!("  tags {}", map_node(v).tags.join("|"));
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
                    t.weeks
                        .iter()
                        .map(|&w| if w { '#' } else { '.' })
                        .collect::<String>()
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

/// What one facility did over the run.
#[derive(Clone, Default)]
struct History {
    /// The first recorded turn the row existed in.
    first_turn: usize,
    ran_weeks: usize,
    ran_last: bool,
    /// Weeks that ended with grain in the input store, and the most it held.
    grain_weeks: usize,
    grain_peak: i64,
}

#[derive(Default)]
struct Facts {
    turn: usize,
    facilities: Vec<History>,
    /// Weeks a facility bid for grain in a market: before the guard, after it.
    grain_bids: BTreeMap<(usize, usize), (usize, usize)>,
}

impl Facts {
    fn note(&mut self, sim: &Simulation, tracks: &[Track], week: &rec::WeekDemand) {
        self.turn += 1;
        for f in 0..sim.world().get::<FacilityTable>().count() {
            if f == self.facilities.len() {
                self.facilities.push(History {
                    first_turn: self.turn,
                    ..History::default()
                });
            }
            let held = grain_held(sim, f);
            let h = &mut self.facilities[f];
            h.ran_last = week.ran.get(f).copied().unwrap_or(false);
            h.ran_weeks += usize::from(h.ran_last);
            h.grain_weeks += usize::from(held > 0);
            h.grain_peak = h.grain_peak.max(held);
        }
        let seen: BTreeSet<(usize, usize, bool)> = week
            .bidders
            .iter()
            .filter_map(|&(f, cell, placed)| {
                let t = tracks
                    .iter()
                    .find(|t| t.staple == "grain" && t.cells.contains(&cell))?;
                Some((t.market, f, placed))
            })
            .collect();
        for (market, f, placed) in seen {
            let weeks = self.grain_bids.entry((market, f)).or_default();
            if placed {
                weeks.1 += 1;
            } else {
                weeks.0 += 1;
            }
        }
    }
}

fn grain_held(sim: &Simulation, f: usize) -> i64 {
    let slots = sim.world().get::<InputStore>().slots(f);
    slots
        .iter()
        .filter(|s| base_key(sim, s.good) == "grain")
        .map(|s| s.qty)
        .sum()
}

fn facility_line(sim: &Simulation, f: usize, founding: &Founding, facts: &Facts) -> String {
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let fac = sim.world().get::<FacilityTable>();
    let h = &facts.facilities[f];
    let grain = grain_held(sim, f);
    let board = sim.world().get::<RequestBoard>();
    let asked: i64 = board
        .requests()
        .iter()
        .filter(|r| r.poster == Poster::Facility(f as i32) && base_key(sim, r.good) == "grain")
        .map(|r| r.outstanding())
        .sum();
    let def = &db.facilities[fac.def_index[f] as usize];
    let recipe = &db.recipes[def.recipe];
    let lines = |v: &[RecipeLine]| {
        v.iter()
            .map(|l| format!("{}x{}", base_key(sim, l.good.0), l.quantity))
            .collect::<Vec<_>>()
            .join("+")
    };
    let founded = if f < founding.at_start {
        "start".to_string()
    } else if f < founding.at_turn0 {
        "prehistory".to_string()
    } else {
        format!("after-turn-0(week {})", h.first_turn)
    };
    format!(
        "f{f} {} @{} owner {} level {} cash {} grain_in_store {grain} \
         (peak {}, weeks>0 {}) grain_requested {asked} founded {founded} ran_last_turn {} ran_weeks {}/{TURNS} recipe [{}] -> [{}] aids [{}]",
        def.key,
        nodes.key_of(fac.node[f]),
        fac.owner[f],
        fac.level[f],
        fac.cash[f],
        h.grain_peak,
        h.grain_weeks,
        h.ran_last,
        h.ran_weeks,
        lines(&recipe.inputs),
        lines(&recipe.outputs),
        lines(&recipe.aids),
    )
}

/// The bid/placed/unmet split for every market over 8 weeks, and for each market whose grain
/// run is over 8 weeks (plus the two nodes the review named): every facility at the node, the
/// grain makers of its region and the region's grain shelves.
fn diagnose(sim: &Simulation, label: &str, tracks: &[Track], founding: &Founding, facts: &Facts) {
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let fac = sim.world().get::<FacilityTable>();
    println!("== {label}: bid (before guard) / placed (after guard) / unmet, runs over 8 ==");
    for t in tracks.iter().filter(|t| longest_sold_out(&t.weeks) > 8) {
        println!(
            "  {label} {} {} ({:?}): longest {}, sold-out {}, shelf>0 weeks {}, \
             bid weeks {} sum {}, placed weeks {} sum {}, unmet weeks {} sum {}",
            t.staple,
            nodes.key_of(t.market as i32),
            nodes.level_of(t.market as i32),
            longest_sold_out(&t.weeks),
            t.weeks.iter().filter(|&&w| w).count(),
            t.shelf_weeks,
            t.bid_weeks,
            t.bid_sum,
            t.placed_weeks,
            t.placed_sum,
            t.unmet_weeks,
            t.unmet_sum,
        );
    }
    let mut markets: Vec<usize> = tracks
        .iter()
        .filter(|t| t.staple == "grain" && longest_sold_out(&t.weeks) > 8)
        .map(|t| t.market)
        .collect();
    for key in ["bor_n1_r1_c1", "bor_n1_r2_c2_v1"] {
        match nodes.try_find(key) {
            Some(n) if !markets.contains(&(n.0 as usize)) => {
                println!("{label}: review node {key} added (grain run not over 8)");
                markets.push(n.0 as usize);
            }
            Some(_) => {}
            None => println!("{label}: review node {key} not in this map"),
        }
    }
    let makes_grain = |f: usize| {
        let def = &db.facilities[fac.def_index[f] as usize];
        db.recipes[def.recipe]
            .outputs
            .iter()
            .any(|l| base_key(sim, l.good.0) == "grain")
    };
    for market in markets {
        let region = nodes.ancestor_at(market as i32, WorldLevel::Region);
        println!(
            "== {label}: facilities at {} ({:?}), region {} ==",
            nodes.key_of(market as i32),
            nodes.level_of(market as i32),
            nodes.key_of(region)
        );
        for f in (0..fac.count()).filter(|&f| fac.node[f] as usize == market) {
            println!("  {}", facility_line(sim, f, founding, facts));
        }
        println!("  -- grain bidders in this market (weeks before guard / placed):");
        for ((_, f), (bid, placed)) in facts.grain_bids.range((market, 0)..(market + 1, 0)) {
            println!(
                "  {bid}/{placed} {}",
                facility_line(sim, *f, founding, facts)
            );
        }
        println!("  -- grain makers in region {}:", nodes.key_of(region));
        for f in (0..fac.count())
            .filter(|&f| nodes.ancestor_at(fac.node[f], WorldLevel::Region) == region)
            .filter(|&f| makes_grain(f))
        {
            println!("  {}", facility_line(sim, f, founding, facts));
        }
        println!("  -- grain shelves in region {}:", nodes.key_of(region));
        for t in tracks.iter().filter(|t| {
            t.staple == "grain" && nodes.ancestor_at(t.market as i32, WorldLevel::Region) == region
        }) {
            println!(
                "  {} ({:?}): shelf>0 weeks {}, longest sold-out {}, bid weeks {}, placed weeks {}",
                nodes.key_of(t.market as i32),
                nodes.level_of(t.market as i32),
                t.shelf_weeks,
                longest_sold_out(&t.weeks),
                t.bid_weeks,
                t.placed_weeks,
            );
        }
    }
}

fn base_line(label: &str, dir: PathBuf, plain_budget: Option<Duration>) {
    let (mut sim, built, founding) = build(dir.clone());
    let mut tracks = tracks(&sim);
    let mut facts = Facts::default();
    println!(
        "{label}: build+prehistory {:.1}s, facilities at start {}, at turn 0 {}",
        built.as_secs_f64(),
        founding.at_start,
        founding.at_turn0
    );
    let Some(stepped) = run(label, &mut sim, &mut tracks, &mut facts, true, built) else {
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
    diagnose(&sim, label, &tracks, &founding, &facts);
    drop(sim);
    if plain_budget.is_some_and(|b| built + stepped > b) {
        println!(
            "{label}: plain run skipped (recorded run took {:.1}s)",
            (built + stepped).as_secs_f64()
        );
        return;
    }
    let (mut plain, built, _) = build(dir);
    let stepped = run(
        label,
        &mut plain,
        &mut [],
        &mut Facts::default(),
        false,
        built,
    )
    .expect("plain run");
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
