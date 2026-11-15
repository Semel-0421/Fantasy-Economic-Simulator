//! Aggregate regions fill requests by flow (economy-flow spec 6.5): units leave the source
//! market's real stock, the escrow pays the source, the rest of the reward stays with the flow,
//! the goods arrive after the road travel time, all within the region's pooled capacity.
mod common;

use common::{continent_count, continent_money, sample_config};
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::requests::{NewRequest, Poster, Request, RequestBoard};
use fes_sim::agents::{AgentTable, CargoTable, FacilityTable, InputStore, PurseState};
use fes_sim::economy::MarketStore;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::Simulation;

const MERCHANT_HOLDER_BASE: i32 = 2 << 28;
/// Groups that carry little, so the pooled capacity binds before the poster's room does.
const SMALL: [&str; 5] = [
    "merchants.continent.max_weight,20",
    "merchants.nation.max_weight,20",
    "merchants.region.max_weight,20",
    "merchants.city.max_weight,20",
    "merchants.village.max_weight,20",
];

struct Scene {
    sim: Simulation,
    f: usize,
    good: i32,
    source: i32,
    /// Road turns from the source to the poster.
    turns: i32,
    money0: Vec<i64>,
}

fn find_one_input_facility(sim: &Simulation) -> (usize, i32) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let markets = sim.world().get::<MarketStore>();
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let good = recipe.inputs[0].good.0;
        if markets
            .try_find_cell(facilities.node[f] as usize, good)
            .is_some()
        {
            return (f, good);
        }
    }
    panic!("no facility with one input");
}

fn money(sim: &Simulation) -> Vec<i64> {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .collect()
}

/// Every node aggregate; a request for `quantity` units at a facility; `groups` identical idle
/// groups at a source market `min_turns`..3 road turns away that stocks `stock` units of the good.
fn scene(extra: &[&str], quantity: i64, stock: i32, groups: usize, min_turns: i32) -> Scene {
    let mut config = vec!["facility.dividend_permille,0", "lod.mode,2"];
    config.extend_from_slice(extra);
    let mut sim = common::build(&sample_config(&config), 42);
    let (f, good) = find_one_input_facility(&sim);
    let node = sim.world().get::<FacilityTable>().node[f];
    let roads = sim.context().services.get::<RoadDistances>();
    let continent = sim.context().services.get::<NodeTable>().continent.clone();
    let (source, turns) = roads
        .within(node, 3)
        .iter()
        .copied()
        .find(|&(n, t)| {
            t >= min_turns
                && continent[n as usize] == continent[node as usize]
                && sim
                    .world()
                    .get::<MarketStore>()
                    .try_find_cell(n as usize, good)
                    .is_some()
        })
        .expect("a market of the good within reach");
    let cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(source as usize, good)
        .unwrap();
    {
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        markets.stock.fill(0);
        markets.stock[cell] = stock;
    }
    let price = i64::from(sim.world().get::<MarketStore>().price[cell]);
    {
        let store = sim.context_mut().world.get_mut::<InputStore>();
        let held: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
        for (g, q) in held {
            store.take(f, g, q);
        }
    }
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = 1_000_000_000;
    idle_groups(&mut sim, groups, source);
    let turn = sim.context().turn();
    let reward = price * 4;
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] -= reward * quantity;
    sim.context_mut()
        .world
        .get_mut::<RequestBoard>()
        .push(Request::new(NewRequest {
            poster: Poster::Facility(f as i32),
            node,
            good,
            min_grade: fes_core::GoodId(good).grade(),
            quantity,
            reward,
            posted: turn,
            deadline: turn + 12,
        }));
    let money0 = money(&sim);
    Scene {
        sim,
        f,
        good,
        source,
        turns,
        money0,
    }
}

fn board(s: &Scene) -> &RequestBoard {
    s.sim.world().get::<RequestBoard>()
}

fn held(s: &Scene) -> i64 {
    s.sim.world().get::<InputStore>().held(s.f, s.good)
}

fn step(s: &mut Scene) {
    s.sim.step().expect("step");
}

fn assert_money(s: &Scene, what: &str) {
    assert_eq!(s.money0, money(&s.sim), "{what}");
}

fn in_flight(s: &Scene) -> i64 {
    mine(s).iter().map(|fl| fl.qty).sum()
}

#[test]
fn aggregate_fill_takes_real_stock() {
    let mut s = scene(&[], 20, 6, 1, 1);
    step(&mut s);
    let sent = in_flight(&s);
    assert!(sent > 0, "the flow filled part of the request");
    assert!(sent <= 6, "no more than the source holds: {sent}");
    assert_eq!(sent, 6, "the whole stock went, the request wants more");
    let q = board(&s).requests()[0];
    assert_eq!(q.reserved, sent, "reserved so nobody fills them twice");
    let fl = mine(&s)[0];
    assert_eq!(
        fl.paid,
        q.reward * fl.qty,
        "the escrow paid the units that left"
    );
    assert_eq!(
        q.escrow,
        q.reward * q.open,
        "escrow of the open units stays"
    );
    let purse = s.sim.world().get::<PurseState>();
    assert!(purse.float[purse.node_float[s.source as usize] as usize] > 0);
    assert_money(&s, "after departure");
}

#[test]
fn aggregate_fill_arrives_after_travel() {
    let mut s = scene(&[], 20, 2000, 1, 2);
    assert!(s.turns >= 2);
    let start = s.sim.context().turn();
    step(&mut s);
    let fl = *mine(&s).first().expect("a flight");
    assert_eq!(fl.arrives, start + s.turns);
    assert_eq!(held(&s), 0, "still on the road");
    assert_money(&s, "in flight");
    while s.sim.context().turn() <= fl.arrives {
        assert_eq!(held(&s), 0, "not before the road time");
        step(&mut s);
        assert_money(&s, "on the road");
    }
    assert!(held(&s) >= fl.qty, "the goods reached the poster's store");
    assert_money(&s, "after arrival");
}

#[test]
fn aggregate_fill_respects_capacity() {
    let shipped = |groups| {
        let mut s = scene(&SMALL, 100_000, 1_000_000, groups, 1);
        step(&mut s);
        let weight = i64::from(s.sim.world().get::<MarketStore>().good_weight[s.good as usize]);
        (in_flight(&s), weight)
    };
    let (one, weight) = shipped(1);
    let (three, _) = shipped(3);
    assert!(one > 0);
    assert!(one < 100_000, "the pooled capacity binds");
    assert!(three <= 3 * one + 3 * weight.max(1), "{three} vs {one}");
    assert!(three >= 3 * one - 3 * weight.max(1), "{three} vs {one}");
}

#[test]
fn closed_request_still_gets_the_goods_in_flight() {
    let mut s = scene(&[], 20, 2000, 1, 2);
    step(&mut s);
    let fl = *mine(&s).first().expect("a flight");
    let turn = s.sim.context().turn();
    s.sim
        .context_mut()
        .world
        .get_mut::<RequestBoard>()
        .set_deadline(0, turn);
    while s.sim.context().turn() <= fl.arrives {
        step(&mut s);
        assert_money(&s, "after the deadline");
    }
    assert!(!mine(&s).contains(&fl), "the flight landed");
    assert!(held(&s) >= fl.qty, "goods delivered to the poster anyway");
}

#[test]
fn save_in_flight_resumes_identically() {
    let mut s = scene(&[], 20, 2000, 1, 2);
    step(&mut s);
    assert!(!mine(&s).is_empty());
    let services = &s.sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &s.sim.save(),
    )
    .expect("load");
    assert_eq!(s.sim.world_hash(), loaded.world_hash());
    for _ in 0..6 {
        s.sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(s.sim.world_hash(), loaded.world_hash());
    }
}

#[test]
fn fullscale_turn_stays_in_budget() {
    let source = fes_data::FileDataSource::new(fes_core::testing::fullscale_data_dir());
    let mut sim = fes_sim::SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .build()
        .expect("build");
    let mut worst = std::time::Duration::ZERO;
    for _ in 0..53 {
        let t = std::time::Instant::now();
        sim.step().expect("step");
        worst = worst.max(t.elapsed());
    }
    let flights = sim.world().get::<RequestBoard>().flights().len();
    println!("full scale: worst turn {worst:?}, {flights} flights in the air");
    let limit = if cfg!(debug_assertions) { 30 } else { 1 };
    assert!(worst.as_secs() < limit, "worst turn {worst:?}");
}

fn mine(s: &Scene) -> Vec<fes_sim::agents::requests::Flight> {
    board(s)
        .flights()
        .iter()
        .filter(|fl| fl.poster == Poster::Facility(s.f as i32) && fl.good == s.good)
        .copied()
        .collect()
}

#[test]
fn no_goods_come_from_nowhere() {
    let mut s = scene(&[], 20, 0, 1, 1);
    step(&mut s);
    assert!(mine(&s).is_empty(), "no source holds the good");
    assert_eq!(board(&s).requests()[0].reserved, 0);
    assert_money(&s, "nothing moved");
}

/// `groups` identical idle automated groups at `source`; every other group stands still.
fn idle_groups(sim: &mut Simulation, groups: usize, source: i32) {
    let w = &mut sim.context_mut().world;
    let agents = w.get_mut::<AgentTable>();
    let idle: Vec<usize> = (0..agents.count())
        .filter(|&a| agents.mode[a] == MODE_AUTOMATED)
        .take(groups)
        .collect();
    assert_eq!(idle.len(), groups, "enough automated groups");
    let first = idle[0];
    for other in 0..agents.count() {
        if !idle.contains(&other) {
            agents.mode[other] = MODE_AUTOMATED + 1;
        }
    }
    for &a in &idle {
        agents.trait_id[a] = agents.trait_id[first];
        agents.vehicle[a] = agents.vehicle[first];
        agents.scale[a] = agents.scale[first];
        agents.home[a] = source;
        agents.node[a] = source;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.cash[a] = 1_000_000;
    }
    for &a in &idle {
        w.get_mut::<CargoTable>()
            .clear(MERCHANT_HOLDER_BASE + a as i32);
    }
}

struct Agg(fes_data::FileDataSource);

impl fes_data::DataSource for Agg {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }
    fn read_text(&self, name: &str) -> Result<String, fes_data::DataError> {
        let text = self.0.read_text(name)?;
        Ok(if name == fes_data::database::CONFIG_FILE {
            text.replace("lod.mode,1", "lod.mode,2")
        } else {
            text
        })
    }
}

#[test]

fn fullscale_aggregate_turn_stays_in_budget() {
    let source = Agg(fes_data::FileDataSource::new(
        fes_core::testing::fullscale_data_dir(),
    ));
    let mut sim = fes_sim::SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .build()
        .expect("build");
    let (mut peak, mut worst, mut sum) = (0, std::time::Duration::ZERO, std::time::Duration::ZERO);
    for _ in 0..53 {
        let t = std::time::Instant::now();
        sim.step().expect("step");
        let d = t.elapsed();
        worst = worst.max(d);
        sum += d;
        peak = peak.max(sim.world().get::<RequestBoard>().flights().len());
    }
    println!(
        "aggregate full scale: peak flights {peak}, worst {worst:?}, avg {:?}",
        sum / 53
    );
    assert!(peak > 0, "the flows filled requests");
    let limit = if cfg!(debug_assertions) { 30 } else { 1 };
    assert!(worst.as_secs() < limit, "worst turn {worst:?}");
}
