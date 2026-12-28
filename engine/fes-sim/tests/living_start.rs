//! The living-start success test (living-start spec section 6), free mode seeds 1 to 3 and the
//! full-scale world: what the player meets at arrival, after the prehistory. It prints its numbers.
//!
//! The full gate checks year one. The long gate checks all 30 years for each seed.
//! Run with: `cargo test --release -p fes-sim --test integration living_start:: -- --nocapture`
//!
//! Living: price gaps wider than the merchant's trade band in at least 30% of (road-linked city
//! pair, raw good) entries: seeds 1/2/3 show 45.0/43.6/36.4% after the bulk-trade change (41.4/40.7/37.1% before it).
//! Every continent has a region short and a region in surplus of a necessity (its price 10%
//! above or below the continent's median region price). Running:
//! facility bankruptcies, counted from the arrival over the facilities alive then, under 10% in
//! the first year (asserted) and no later year above 20% (OPEN: printed, not asserted; the measured
//! numbers and cause are in `economy_health.rs`). Sized: hand tools made per week at least 80% of
//! the primary facilities' tool need on every continent. Chronicle: every applied event is listed.
use crate::common;
use crate::common::shared_world;

use common::price_gap::price_gap;
use fes_core::testing::free_data_dir;
use fes_core::{Fx, QualityGrade, WorldLevel};
use fes_data::FileDataSource;
use fes_sim::agents::investment::output_scale;
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::start::demand::regions;
use fes_sim::agents::start::history::HistoryLog;
use fes_sim::agents::FacilityTable;
use fes_sim::economy::MarketStore;
use fes_sim::world::{NodeTable, StartMark};
use fes_sim::{views, Simulation};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const WEEKS: i32 = 52;
/// A region is short (surplus) of a necessity when its price is this far above (below) the median.
const BAND: f64 = 0.10;

fn arrival(dir: PathBuf, seed: u64) -> Simulation {
    common::build(&FileDataSource::new(dir), seed)
}

/// Share of (city pair, raw good) entries whose gap is above the trade band, and the numbers.
fn living_gaps(sim: &Simulation) -> (usize, usize) {
    let (passed, checked, _) = price_gap(sim);
    (checked - passed, checked)
}

/// Per continent: the (region, good) pairs short of and in surplus of a necessity.
fn short_and_surplus(sim: &Simulation) -> Vec<(usize, usize)> {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    let rs = regions(nodes);
    let price_of = |node: i32, good: i32| -> Option<f64> {
        let (start, count) = (
            m.market_cell_start[node as usize] as usize,
            m.market_cell_count[node as usize] as usize,
        );
        (start..start + count)
            .find(|&c| m.cell_good[c] == good)
            .map(|c| f64::from(m.price[c]))
    };
    let mut out = vec![(0, 0); nodes.continent_count() as usize];
    for base in 0..db.base_good_count() as i32 {
        let good = base * QualityGrade::COUNT as i32 + QualityGrade::Mid as i32;
        let def = db.good(fes_core::GoodId(good));
        if def.traits.is_luxury || def.traits.is_semi || def.base_demand <= 0 {
            continue;
        }
        for (c, tally) in out.iter_mut().enumerate() {
            let mut prices: Vec<f64> = rs
                .iter()
                .filter(|r| nodes.continent[r.city as usize] == c as i32)
                .filter_map(|r| price_of(r.city, good))
                .collect();
            if prices.len() < 3 {
                continue;
            }
            prices.sort_by(f64::total_cmp);
            let median = prices[prices.len() / 2];
            tally.0 += prices
                .iter()
                .filter(|&&p| p >= median * (1.0 + BAND))
                .count();
            tally.1 += prices
                .iter()
                .filter(|&&p| p <= median * (1.0 - BAND))
                .count();
        }
    }
    out
}

/// Hand tools made a week against the primaries' need, per continent: (supply, need).
fn tool_coverage(sim: &Simulation) -> Vec<(i64, i64)> {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let fs = sim.world().get::<FacilityTable>();
    let tools = db
        .try_get_good("hand_tools", QualityGrade::Mid)
        .unwrap()
        .base_index();
    let mut out = vec![(0, 0); nodes.continent_count() as usize];
    for f in 0..fs.count() {
        let c = nodes.continent[fs.node[f] as usize] as usize;
        let def = &db.facilities[fs.def_index[f] as usize];
        let recipe = &db.recipes[def.method(db.era()).recipe];
        for line in &recipe.outputs {
            if line.good.base_index() == tools {
                out[c].0 += i64::from(line.quantity) * output_scale(fs.level[f], &db.config).raw()
                    / Fx::ONE_RAW;
            }
        }
        if def.tier == fes_core::IndustryTier::Primary {
            out[c].1 += recipe
                .aids
                .iter()
                .filter(|l| l.good.base_index() == tools)
                .map(|l| i64::from(l.quantity))
                .sum::<i64>();
        }
    }
    out
}

/// Bankrupt counts by year and the number of facilities alive at arrival.
fn bankruptcies(sim: &mut Simulation, years: usize) -> (Vec<i32>, usize) {
    let alive = sim.world().get::<FacilityTable>().count();
    let start = sim.world().get::<StartMark>().turn;
    let counts = Arc::new(Mutex::new(vec![0i32; years]));
    let into = Arc::clone(&counts);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            if (e.facility as usize) < alive {
                let year = (((e.turn - start) / WEEKS) as usize).min(years - 1);
                into.lock().unwrap()[year] += 1;
            }
            Ok(())
        });
    for _ in 0..years as i32 * WEEKS {
        sim.step().expect("step");
    }
    let counts = counts.lock().unwrap();
    (counts.clone(), alive)
}

fn check_chronicle(sim: &Simulation, failures: &mut Vec<String>, label: &str) {
    let log = sim.world().get::<HistoryLog>();
    let chronicle = views::chronicle(sim.context());
    println!(
        "{label}: chronicle {} lines, {} planned",
        chronicle.len(),
        log.events().len()
    );
    if chronicle.is_empty() || chronicle.len() != log.applied().len() {
        failures.push(format!(
            "{label}: chronicle has {} lines for {} applied events",
            chronicle.len(),
            log.applied().len()
        ));
    }
    for (row, applied) in chronicle.iter().zip(log.applied()) {
        if row.kind != format!("{:?}", applied.event.kind)
            || (row.place, row.turn) != (applied.event.node, applied.turn)
        {
            failures.push(format!("{label}: chronicle line {row:?} differs"));
        }
    }
}

fn check_sized(sim: &Simulation, failures: &mut Vec<String>, label: &str) {
    for (c, (supply, need)) in tool_coverage(sim).into_iter().enumerate() {
        println!(
            "{label}: continent {c} hand tools {supply} of need {need} ({:.0}%)",
            100.0 * supply as f64 / need.max(1) as f64
        );
        if need == 0 || supply * 100 < need * 80 {
            failures.push(format!("{label}: continent {c} tools {supply}/{need}"));
        }
    }
}

#[test]
#[ignore = "long gate: Three seeds, one year each after arrival"]
fn living_start_free_mode() {
    check_free_start(1..=3, 1)
}
#[test]
#[ignore = "long gate: 30 years"]
fn living_start_free_mode_thirty_years_seed_1() {
    check_free_start(1..=1, 30)
}
#[test]
#[ignore = "long gate: 30 years"]
fn living_start_free_mode_thirty_years_seed_2() {
    check_free_start(2..=2, 30)
}
#[test]
#[ignore = "long gate: 30 years"]
fn living_start_free_mode_thirty_years_seed_3() {
    check_free_start(3..=3, 30)
}
fn check_free_start(seeds: std::ops::RangeInclusive<u64>, years: usize) {
    let mut failures = Vec::new();
    for seed in seeds {
        let label = format!("free seed {seed}");
        let started = std::time::Instant::now();
        let mut sim = arrival(free_data_dir(), seed);
        println!("{label}: start in {:?}", started.elapsed());
        let (gap, checked) = living_gaps(&sim);
        let share = 100.0 * gap as f64 / checked.max(1) as f64;
        println!("{label}: gaps above the trade band {gap}/{checked} ({share:.1}%)");
        if checked == 0 || share < 30.0 {
            failures.push(format!("{label}: only {share:.1}% of entries show a gap"));
        }
        for (c, (short, surplus)) in short_and_surplus(&sim).into_iter().enumerate() {
            println!("{label}: continent {c} short {short}, surplus {surplus} (region, necessity)");
            if short == 0 || surplus == 0 {
                failures.push(format!(
                    "{label}: continent {c} short {short} surplus {surplus}"
                ));
            }
        }
        check_sized(&sim, &mut failures, &label);
        check_chronicle(&sim, &mut failures, &label);
        let (counts, alive) = bankruptcies(&mut sim, years);
        println!("{label}: bankrupt count {} / {alive}", counts[0]);
        let years: Vec<_> = counts
            .iter()
            .map(|&n| 100.0 * f64::from(n) / alive as f64)
            .collect();
        let later = years[1..].iter().copied().fold(0.0, f64::max);
        println!(
            "{label}: bankrupt year 1 {:.1}%, worst later {later:.1}%",
            years[0]
        );
        if years[0] >= 10.0 {
            failures.push(format!("{label}: year-1 bankruptcies {:.1}%", years[0]));
        }
        if later > 20.0 {
            println!("{label}: OPEN later-year bankruptcies up to {later:.1}% (limit 20%)");
        }
    }
    assert!(
        failures.is_empty(),
        "living start:\n{}",
        failures.join("\n")
    );
}

#[test]
#[ignore = "long gate: Full-scale arrival world"]
fn living_start_full_scale() {
    let started = std::time::Instant::now();
    let sim = &shared_world::fullscale_arrival();
    println!("full scale: start in {:?}", started.elapsed());
    let mut failures = Vec::new();
    check_sized(sim, &mut failures, "full scale");
    check_chronicle(sim, &mut failures, "full scale");
    assert!(
        failures.is_empty(),
        "living start:\n{}",
        failures.join("\n")
    );
    let nodes = sim.context().services.get::<NodeTable>();
    assert!((0..nodes.count() as i32).any(|n| nodes.level_of(n) == WorldLevel::City));
}

/// The web builds a free-mode world from a random seed. Every random start has stock the player
/// can buy at the start village (at least two units of some good; the old flat start left some
/// villages with none, and the web smoke test pinned its seed because of it).
#[test]
#[ignore = "long gate: Builds 40 seeded arrival worlds"]
fn every_random_start_has_saleable_stock() {
    let mut poor = Vec::new();
    for seed in 1..=40u64 {
        let sim = arrival(free_data_dir(), seed);
        let node = sim.world().get::<fes_sim::agents::PlayerState>().node as usize;
        let m = sim.world().get::<MarketStore>();
        let start = m.market_cell_start[node] as usize;
        if !(start..start + m.market_cell_count[node] as usize)
            .any(|c| i64::from(m.stock[c]) + i64::from(m.owned_units(c)) >= 2)
        {
            poor.push(seed);
        }
    }
    println!("seeds 1 to 40 without saleable stock at the start village: {poor:?}");
    assert!(
        poor.is_empty(),
        "no saleable stock at the start for seeds {poor:?}"
    );
}

/// Same map, seed and config give the same start, and a save of the arrival loads back to it.
#[test]
fn living_start_is_deterministic_and_saves() {
    let a = arrival(free_data_dir(), 2);
    let b = arrival(free_data_dir(), 2);
    assert_eq!(a.world_hash(), b.world_hash());
    assert_ne!(
        a.world_hash(),
        arrival(free_data_dir(), 3).world_hash(),
        "different seeds give different worlds"
    );
    common::assert_saved_and_loaded(&a);
}

/// Per continent, the facilities at arrival that make a vehicle good.
fn vehicle_makers(sim: &Simulation, key: &str) -> Option<Vec<usize>> {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let fs = ctx.world.get::<FacilityTable>();
    let good = db.try_get_good(key, QualityGrade::Mid)?.base_index();
    let makes = |def: &fes_data::defs::FacilityDef| {
        db.recipes[def.method(db.era()).recipe]
            .outputs
            .iter()
            .any(|l| l.good.base_index() == good)
    };
    if !db.facilities.iter().any(makes) {
        return None;
    }
    let mut out = vec![0; nodes.continent_count() as usize];
    for f in 0..fs.count() {
        if makes(&db.facilities[fs.def_index[f] as usize]) {
            out[nodes.continent[fs.node[f] as usize] as usize] += 1;
        }
    }
    Some(out)
}

/// Goods merchants buy (carts, wagons) have a maker on every continent: the start sizes vehicle
/// demand from the merchant groups' replacement rate, not from households.
fn check_vehicle_makers(sim: &Simulation, label: &str) {
    let cart = vehicle_makers(sim, "cart").expect("the era has a cart maker");
    for (key, makers) in [
        ("cart", Some(cart)),
        ("wagon", vehicle_makers(sim, "wagon")),
    ] {
        let Some(makers) = makers else { continue };
        println!("{label}: {key} makers per continent {makers:?}");
        assert!(
            makers.iter().all(|&n| n > 0),
            "{label}: a continent has no {key} maker: {makers:?}"
        );
    }
}

#[test]
#[ignore = "long gate: Includes full-scale arrival world"]
fn vehicle_makers_are_placed() {
    for seed in 1..=3u64 {
        check_vehicle_makers(
            &arrival(free_data_dir(), seed),
            &format!("free seed {seed}"),
        );
    }
    check_vehicle_makers(&shared_world::fullscale_arrival(), "full scale");
}
