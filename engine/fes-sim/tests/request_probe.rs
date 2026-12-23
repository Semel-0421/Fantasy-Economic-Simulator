//! Planner probe (not for commit): where do request-board units go? Seed 1, free data, 3 years.
use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;
use fes_sim::agents::requests::{Poster, RequestBoard, RequestExpired, RequestFilled, RequestPosted};
use fes_sim::economy::MarketStore;
use fes_sim::SimulationBuilder;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const YEARS: usize = 3;

#[derive(Default, Debug, Clone)]
struct Y {
    posted: [i64; 2],
    posted_qty: [i64; 2],
    expired: [i64; 2],
    expired_units: [i64; 2],
    filled: [i64; 2],
    new_lots: i64,
    new_lot_units: i64,
    new_flights: i64,
    new_flight_units: i64,
}

fn kind(p: Poster) -> usize {
    match p {
        Poster::Town(_) => 0,
        Poster::Facility(_) => 1,
    }
}

#[test]
#[ignore = "planner probe"]
fn request_probe() {
    let source = FileDataSource::new(free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .unwrap()
        .build()
        .unwrap();
    let start = sim.world().get::<fes_sim::world::StartMark>().turn;
    let years: Arc<Mutex<Vec<Y>>> = Arc::new(Mutex::new(vec![Y::default(); YEARS]));
    let yr = move |t: i32| (((t - start).max(0) / 52) as usize).min(YEARS - 1);
    {
        let y = Arc::clone(&years);
        sim.context_mut().events.subscribe::<RequestPosted>(move |e, _| {
            let mut v = y.lock().unwrap();
            let s = &mut v[yr(e.turn)];
            s.posted[kind(e.poster)] += 1;
            s.posted_qty[kind(e.poster)] += e.quantity;
            Ok(())
        });
        let y = Arc::clone(&years);
        sim.context_mut().events.subscribe::<RequestExpired>(move |e, _| {
            let mut v = y.lock().unwrap();
            let s = &mut v[yr(e.turn)];
            s.expired[kind(e.poster)] += 1;
            s.expired_units[kind(e.poster)] += e.units;
            Ok(())
        });
        let y = Arc::clone(&years);
        sim.context_mut().events.subscribe::<RequestFilled>(move |e, _| {
            y.lock().unwrap()[yr(e.turn)].filled[kind(e.poster)] += 1;
            Ok(())
        });
    }
    let mut seen_lots: BTreeSet<(i32, i32, i64)> = BTreeSet::new();
    let mut seen_flights: BTreeSet<(i32, i32, i32, i64, i32)> = BTreeSet::new();
    for _ in 0..YEARS * 52 {
        sim.step().unwrap();
        let turn = sim.world().get::<fes_sim::SimClock>().turn;
        let board = sim.world().get::<RequestBoard>();
        let mut v = years.lock().unwrap();
        let s = &mut v[yr(turn)];
        for l in board.lots() {
            let rid = board.requests().get(l.request).map_or(-1, |q| fes_sim::agents::requests::request_id(q.poster, q.good));
            if seen_lots.insert((l.group, rid, l.units)) {
                s.new_lots += 1;
                s.new_lot_units += l.units;
            }
        }
        for f in board.flights() {
            if seen_flights.insert((f.request, f.source, f.arrives, f.qty, f.good)) {
                s.new_flights += 1;
                s.new_flight_units += f.qty;
            }
        }
    }
    // Year-end snapshot of open requests.
    let world = sim.world();
    let board = world.get::<RequestBoard>();
    let markets = world.get::<MarketStore>();
    let turn = world.get::<fes_sim::SimClock>().turn;
    let (mut open_n, mut open_units, mut above_local, mut no_local_cell) = ([0i64; 2], [0i64; 2], [0i64; 2], [0i64; 2]);
    let mut left: Vec<i32> = Vec::new();
    for q in board.requests().iter().filter(|q| !q.closed && q.open > 0) {
        let k = kind(q.poster);
        open_n[k] += 1;
        open_units[k] += q.open;
        left.push(q.deadline - turn);
        let n = q.node as usize;
        let first = markets.market_cell_start.get(n).copied().unwrap_or(-1);
        let count = markets.market_cell_count.get(n).copied().unwrap_or(0);
        let cell = (0..count.max(0))
            .map(|i| (first + i) as usize)
            .find(|&c| first >= 0 && markets.cell_good[c] == q.good);
        match cell {
            Some(c) => {
                if q.reward > i64::from(markets.price[c]) {
                    above_local[k] += 1;
                }
            }
            None => no_local_cell[k] += 1,
        }
    }
    left.sort_unstable();
    for (i, y) in years.lock().unwrap().iter().enumerate() {
        println!("year {}: {:?}", i + 1, y);
    }
    println!(
        "open at end [town, facility]: n {open_n:?} units {open_units:?} reward>local price {above_local:?} no local cell {no_local_cell:?}"
    );
    let med = left.get(left.len() / 2).copied().unwrap_or(-1);
    let names = ["took_a_request calls","has cargo","taken","request lost to trade","no request pick","no budget/abroad/empty","requests weighed","deadline/abroad/licence","poster has no room","no source in reach","walk refused","budget<=fixed","lot<=0","profit<=0","pick ok","fit<=0"];
    for (i, n) in names.iter().enumerate() {
        println!("probe {i:2} {n}: {}", fes_sim::PROBE[i].load(std::sync::atomic::Ordering::Relaxed));
    }
    println!("weeks to deadline: min {:?} median {med} max {:?}", left.first(), left.last());
}
