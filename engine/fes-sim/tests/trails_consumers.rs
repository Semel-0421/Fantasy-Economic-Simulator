//! Who uses the trails (hex trails, spec 7): trade, the request board and the map view.
use crate::common;
use common::trails::{node, route, routes, TrailMap, EAST, EAST_CITY, WEST, WEST_CITY};
use common::{build_written_roads, coin_gap, quiet_merchants};
use fes_core::QualityGrade;
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::groups::KIND_COMPANY;
use fes_sim::agents::merchants::traits::{trait_of, AGGRESSIVE, EXPEDITION};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::requests::{NewRequest, Poster, RequestBoard};
use fes_sim::agents::{AgentTable, CargoTable, GroupTable, MerchantSystem};
use fes_sim::commands::requests::turns_to;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::Account;
use fes_sim::views;
use fes_sim::world::{NodeTable, RoadDistances, RouteHazards, TrailPaths};
use fes_sim::Simulation;

/// A long trail: more than one turn, still shorter than the way round by road.
fn two_turn_map(config: &[&str]) -> Simulation {
    let sim = TrailMap::new(config).steps(6).build();
    assert_eq!(routes(&sim).travel_turns[route(&sim, WEST, EAST)], 2);
    sim
}

/// One group alone in the western village, with coins and no fear of far
/// places; everyone else rests.
fn lone_merchant(sim: &mut Simulation) -> usize {
    let at = node(sim, WEST);
    let agents = sim.world().get::<AgentTable>();
    let groups = sim.world().get::<GroupTable>();
    let a = (0..agents.count())
        .find(|&a| {
            let owner = usize::try_from(agents.group[a]);
            agents.mode[a] == MODE_AUTOMATED
                && owner.map_or(true, |g| groups.kind[g] == KIND_COMPANY)
        })
        .expect("a group that trades for itself");
    quiet_merchants(sim);
    let agents = sim.context_mut().world.get_mut::<AgentTable>();
    agents.mode[a] = MODE_AUTOMATED;
    agents.home[a] = at;
    agents.node[a] = at;
    agents.destination[a] = -1;
    agents.arrival_turn[a] = -1;
    agents.trait_id[a] = trait_of(AGGRESSIVE, EXPEDITION);
    agents.cash[a] = 100_000;
    a
}

/// Meat, plentiful and cheap in the west, ordered at a high price by households and a dealer
/// with coins in the east.
fn price_gap(sim: &mut Simulation) -> i32 {
    let (west, east) = (node(sim, WEST), node(sim, EAST));
    let database = &sim.context().services.database;
    let meat = database.try_get_good("meat", QualityGrade::Low);
    let good = meat.expect("meat").0;
    let seller = Account::Households(Account::Households(west).node(sim.world()));
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = |at: i32| markets.try_find_cell(at as usize, good).expect("a market");
    let (from, to) = (cell(west), cell(east));
    markets.price[from] = 100;
    markets.price[to] = 10_000;
    assert!(markets.consign_owned(from, seller, 5_000));
    markets.weekly_demand[to] = 200_000;
    let households = sim.context_mut().world.get_mut::<HouseholdCash>();
    households.pending_units[to] = 200_000;
    households.cash.fill(1_000_000_000);
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let dealer = groups.add_wholesaler(east) as usize;
    groups.cash[dealer] = 1_000_000_000;
    good
}

#[test]
fn a_merchant_carries_goods_over_a_trail() {
    let mut sim = two_turn_map(&[]);
    let hazards = sim.context_mut().services.get_mut::<RouteHazards>();
    hazards.base_danger.fill(0);
    let a = lone_merchant(&mut sim);
    let good = price_gap(&mut sim);
    let (east, trail) = (node(&sim, EAST), route(&sim, WEST, EAST));
    let held = |sim: &Simulation| {
        let cargo = sim.world().get::<CargoTable>();
        cargo.quantity_of(fes_sim::agents::cargo::merchant_holder(a as i32), good)
    };
    let coins = coin_gap(&sim);
    MerchantSystem::default().run_detailed(sim.context_mut());
    assert_eq!(coin_gap(&sim), coins, "departure");
    let agents = sim.world().get::<AgentTable>();
    assert_eq!(agents.destination[a], east, "the group took the trail");
    let turns = agents.arrival_turn[a] - sim.context().turn();
    assert!(turns <= routes(&sim).travel_turns[trail]);
    let loaded = held(&sim);
    assert!(loaded > 0, "loaded in the west");
    // The week of arrival is the last of these steps.
    for _ in 0..=turns {
        sim.step().expect("step");
        assert_eq!(coin_gap(&sim), coins, "on the trail");
    }
    assert_eq!(sim.world().get::<AgentTable>().node[a], east);
    assert_eq!(held(&sim), loaded, "the whole load is in the east");
}

#[test]
fn the_request_board_sees_a_neighbour_over_a_trail() {
    let mut with = two_turn_map(&[]);
    let mut without = TrailMap::new(&[]).without_tiles().build();
    let seen = |mut sim: Simulation, reach: i32| {
        let (west, east) = (node(&sim, WEST), node(&sim, EAST));
        let good = sim.world().get::<MarketStore>().cell_good[0];
        let turn = sim.context().turn();
        let new = NewRequest {
            poster: Poster::Town(east),
            node: east,
            good,
            min_grade: fes_core::GoodId(good).grade(),
            quantity: 5,
            reward: 10,
            posted: turn,
            deadline: turn + 8,
        };
        let house = Account::Noble(east);
        let world = &mut sim.context_mut().world;
        let r = fes_sim::testing::requests::post_funded(world, new, house);
        let roads = sim.context().services.get::<RoadDistances>();
        let board = sim.world().get::<RequestBoard>();
        let found = board.visible_from(west, roads, reach).any(|q| q == r);
        found
    };
    assert_eq!(turns_to_east(&mut with), Some(2));
    assert_eq!(turns_to_east(&mut without), Some(4));
    assert!(seen(with, 2));
    assert!(!seen(without, 2));
}

/// The distance of a request in the east for the player in the west; None past the reach.
fn turns_to_east(sim: &mut Simulation) -> Option<i32> {
    let (west, east) = (node(sim, WEST), node(sim, EAST));
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = west;
    turns_to(sim.context(), east)
}

#[test]
fn the_map_view_lists_trails_with_their_tiles() {
    let sim = build_written_roads(&[]);
    let map = views::map(sim.context());
    let tiles = sim.context().services.map.tiles.as_ref().expect("tiles");
    let nodes = sim.context().services.get::<NodeTable>();
    let first = sim.context().services.get::<TrailPaths>().first_route;
    assert!(map.routes.len() > first);
    for (r, way) in map.routes.iter().enumerate() {
        assert_eq!(way.trail, r >= first);
        assert_eq!(way.trail, way.terrain == 4);
        if !way.trail {
            assert!(way.tiles.is_empty());
            continue;
        }
        let path: Vec<usize> = way
            .tiles
            .iter()
            .map(|&[q, row]| tiles.index(q, row).expect("a tile of the map"))
            .collect();
        let key = |tile: usize| tiles.node_key[tile].as_deref();
        assert_eq!(key(path[0]), Some(nodes.key_of(way.from)));
        assert_eq!(key(*path.last().unwrap()), Some(nodes.key_of(way.to)));
        for step in path.windows(2) {
            assert!(tiles.neighbours(step[0]).any(|n| n == step[1]));
        }
    }
    for pair in map.routes[first..].chunks(2) {
        let back: Vec<_> = pair[1].tiles.iter().rev().copied().collect();
        assert_eq!(pair[0].tiles, back);
    }
}

#[test]
fn the_tile_view_matches_the_file() {
    let sim = TrailMap::new(&[]).build();
    let view = views::map_tiles(sim.context()).expect("tiles");
    let file = sim.context().services.map.tiles.as_ref().expect("tiles");
    assert_eq!((view.cols, view.rows, view.wrap), (10, 3, true));
    let numbers: Vec<u8> = file.terrain.iter().map(|&t| t as u8).collect();
    assert_eq!((&view.terrain, &view.river), (&numbers, &file.river));
    let mut placed = vec![-1; 30];
    for (column, key) in [(1, WEST_CITY), (3, WEST), (6, EAST), (8, EAST_CITY)] {
        placed[10 + column] = node(&sim, key);
    }
    assert_eq!((view.node, view.land), (placed, None));
    let bare = TrailMap::new(&[]).without_tiles().build();
    assert_eq!(views::map_tiles(bare.context()), None);
}
