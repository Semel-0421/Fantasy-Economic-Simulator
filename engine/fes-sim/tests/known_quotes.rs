//! The last prices the player saw in each market (V44 Plan B, Task 2).
use crate::common;

use common::build_sample;
use fes_core::io::DotNetReader;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::known_quotes::KnownQuotes;
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::travel::trade_licenses_needed;
use fes_sim::economy::MarketStore;
use fes_sim::views::{known_quotes, KnownMarket};
use fes_sim::world::{node_currency, Component, NodeTable, RouteTable, StartMark};
use fes_sim::{PlayerCommand, SimError, Simulation};

/// The player with an empty cart at market `a`, one road from market `b`, in an open week.
struct Road {
    sim: Simulation,
    a: i32,
    b: i32,
}

fn is_market(sim: &Simulation, node: i32) -> bool {
    sim.world().get::<MarketStore>().market_cell_count[node as usize] > 0
}

fn road() -> Road {
    let mut sim = build_sample(&[]);
    let services = &sim.context().services;
    let (routes, nodes) = (services.get::<RouteTable>(), services.get::<NodeTable>());
    let (a, b) = (0..routes.count())
        .filter(|&r| {
            !routes.is_trail(r) && trade_licenses_needed(nodes, routes, r).next().is_none()
        })
        .map(|r| (routes.from[r], routes.to[r]))
        .find(|&(a, b)| {
            is_market(&sim, a) && is_market(&sim, b) && routes.trip(b, a, None).is_some()
        })
        .expect("a road between two markets of one nation");
    let world = &mut sim.context_mut().world;
    world.get_mut::<CargoTable>().clear(PLAYER_CART);
    let player = world.get_mut::<PlayerState>();
    player.node = a;
    player.coins.fill(1_000_000);
    sim.open_week().unwrap().unwrap();
    Road { sim, a, b }
}

/// (good, price) of every good of the market, by good.
fn prices(sim: &Simulation, node: i32) -> Vec<(i32, i32)> {
    let m = sim.world().get::<MarketStore>();
    (0..m.good_weight.len() as i32)
        .filter_map(|g| m.try_find_cell(node as usize, g).map(|c| (g, m.price[c])))
        .collect()
}

impl Road {
    fn view(&self, node: i32) -> Option<KnownMarket> {
        known_quotes(&self.sim).into_iter().find(|k| k.node == node)
    }

    fn step(&mut self, cmd: Option<PlayerCommand>) {
        if let Some(cmd) = cmd {
            self.sim.queue(cmd.into_command());
        }
        self.sim.step().unwrap();
    }

    /// Goes to `to` and opens the first week there.
    fn go(&mut self, to: i32) {
        self.step(Some(travel(to)));
        while self.sim.world().get::<PlayerState>().is_travelling() {
            self.step(None);
        }
        self.sim.open_week().unwrap().unwrap();
    }

    fn raise_prices(&mut self, node: i32) {
        let m = self.sim.context_mut().world.get_mut::<MarketStore>();
        let start = m.market_cell_start[node as usize] as usize;
        let stop = start + m.market_cell_count[node as usize] as usize;
        m.price[start..stop].iter_mut().for_each(|p| *p += 1_000);
    }
}

fn travel(destination: i32) -> PlayerCommand {
    PlayerCommand::Travel {
        destination,
        way: None,
        guards: false,
        insurance: false,
    }
}

fn reload(sim: &Simulation) -> Result<Simulation, SimError> {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
}

#[test]
fn the_market_here_is_live() {
    let mut r = road();
    let nodes = r.sim.context().services.get::<NodeTable>();
    let here = KnownMarket {
        node: r.a,
        currency: node_currency(nodes, r.a),
        seen_turn: r.sim.turn(),
        weeks_ago: 0,
        prices: prices(&r.sim, r.a),
    };
    assert!(!here.prices.is_empty());
    assert_eq!(known_quotes(&r.sim), [here]);
    r.raise_prices(r.a);
    assert_eq!(r.view(r.a).unwrap().prices, prices(&r.sim, r.a));
}

#[test]
fn the_road_keeps_the_prices_of_the_last_open_week() {
    let mut r = road();
    let (seen, left) = (prices(&r.sim, r.a), r.sim.turn());
    r.step(Some(travel(r.b)));
    r.raise_prices(r.a);
    assert_ne!(prices(&r.sim, r.a), seen);
    let quote = r.view(r.a).unwrap();
    assert_eq!((quote.seen_turn, quote.weeks_ago), (left, 1));
    assert_eq!(quote.prices, seen);
    r.step(None);
    let quote = r.view(r.a).unwrap();
    assert_eq!((quote.prices, quote.weeks_ago), (seen, 2));
}

#[test]
fn arrival_adds_a_market_and_a_return_updates_the_old_one() {
    let mut r = road();
    let (first, left) = (prices(&r.sim, r.a), r.sim.turn());
    assert_eq!(r.view(r.b), None);
    r.go(r.b);
    let at_b = r.view(r.b).unwrap();
    assert_eq!((at_b.weeks_ago, &at_b.prices), (0, &prices(&r.sim, r.b)));
    let at_a = r.view(r.a).unwrap();
    assert_eq!((at_a.seen_turn, at_a.prices), (left, first.clone()));
    r.raise_prices(r.a);
    r.go(r.a);
    let at_a = r.view(r.a).unwrap();
    assert_ne!(at_a.prices, first);
    assert_eq!((at_a.weeks_ago, at_a.prices), (0, prices(&r.sim, r.a)));
    let old_b = r.view(r.b).unwrap();
    assert_eq!(
        (old_b.seen_turn, old_b.prices),
        (at_b.seen_turn, at_b.prices)
    );
}

#[test]
fn waiting_ages_the_quotes() {
    let mut r = road();
    r.step(Some(travel(r.b)));
    let mut older = known_quotes(&r.sim);
    r.step(Some(PlayerCommand::WaitOnRoad));
    older.iter_mut().for_each(|k| k.weeks_ago += 1);
    assert_eq!(known_quotes(&r.sim), older);
}

#[test]
fn a_place_without_a_market_shows_nothing() {
    let mut sim = build_sample(&[]);
    let nodes = sim.context().services.get::<NodeTable>().count() as i32;
    let bare = (0..nodes)
        .find(|&n| !is_market(&sim, n))
        .expect("no market");
    sim.context_mut().world.get_mut::<PlayerState>().node = bare;
    assert_eq!(known_quotes(&sim), []);
    sim.open_week().unwrap().unwrap();
    assert_eq!(known_quotes(&sim), []);
}

#[test]
fn before_the_player_arrives_nothing_is_seen() {
    let a = road().a;
    let mut sim = build_sample(&[]);
    let next = sim.turn() + 1;
    let world = &mut sim.context_mut().world;
    world.get_mut::<PlayerState>().node = a;
    world.get_mut::<StartMark>().turn = next;
    assert_eq!(known_quotes(&sim), []);
    sim.open_week().unwrap().unwrap();
    assert_eq!(known_quotes(&sim), []);
}

#[test]
fn quotes_survive_a_save_on_the_road() {
    let mut r = road();
    r.step(Some(travel(r.b)));
    let mut loaded = reload(&r.sim).unwrap();
    assert!(!known_quotes(&loaded).is_empty());
    assert_eq!(known_quotes(&loaded), known_quotes(&r.sim));
    r.go(r.b);
    while loaded.turn() < r.sim.turn() {
        loaded.step().unwrap();
    }
    loaded.open_week().unwrap().unwrap();
    assert_eq!(loaded.world_hash(), r.sim.world_hash());
}

#[test]
fn reading_quotes_changes_nothing() {
    let r = road();
    let hash = r.sim.world_hash();
    known_quotes(&r.sim);
    assert_eq!(r.sim.world_hash(), hash);
}

#[test]
fn an_edited_save_is_refused() {
    type Edit = fn(&mut KnownQuotes, i32);
    let edits: [(&str, Edit); 8] = [
        ("a turn to come", |q, a| q.0.get_mut(&a).unwrap().turn += 1),
        ("a negative turn", |q, a| q.0.get_mut(&a).unwrap().turn = -1),
        ("a node outside the map", |q, a| {
            let seen = q.0.remove(&a).unwrap();
            q.0.insert(i32::MAX, seen);
        }),
        ("a negative node", |q, a| {
            let seen = q.0.remove(&a).unwrap();
            q.0.insert(-1, seen);
        }),
        ("a good of no market", |q, a| {
            q.0.get_mut(&a).unwrap().prices.push((i32::MAX, 1));
        }),
        ("a missing good", |q, a| {
            q.0.get_mut(&a).unwrap().prices.pop();
        }),
        ("no goods", |q, a| q.0.get_mut(&a).unwrap().prices.clear()),
        ("a negative price", |q, a| {
            q.0.get_mut(&a).unwrap().prices[0].1 = -1;
        }),
    ];
    let mut r = road();
    let sound = r.sim.world().get::<KnownQuotes>().clone();
    assert!(reload(&r.sim).is_ok());
    for (what, edit) in edits {
        let quotes = r.sim.context_mut().world.get_mut::<KnownQuotes>();
        *quotes = sound.clone();
        edit(quotes, r.a);
        let error = reload(&r.sim).err().map(|e| e.to_string());
        assert_eq!(error.as_deref(), Some("Invalid known quotes."), "{what}");
    }
}

#[test]
fn a_broken_section_is_refused() {
    let read = |ints: &[i32]| {
        let bytes: Vec<u8> = ints.iter().flat_map(|i| i.to_le_bytes()).collect();
        KnownQuotes::default()
            .read(&mut DotNetReader::new(&bytes), 1)
            .is_ok()
    };
    assert!(read(&[2, 3, 0, 1, 7, 50, 4, 0, 0]));
    assert!(!read(&[-1]), "a negative market count");
    assert!(!read(&[1, 3, 0, -1]), "a negative price count");
    assert!(!read(&[2, 3, 0, 0, 3, 0, 0]), "a market twice");
    assert!(!read(&[i32::MAX]), "fewer markets than counted");
    assert!(!read(&[1, 3, 0, i32::MAX]), "fewer prices than counted");
}
