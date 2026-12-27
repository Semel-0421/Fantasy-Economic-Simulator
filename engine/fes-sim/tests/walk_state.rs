//! The player on a tile without a settlement: saved state, place, goods left behind (tile
//! territory, spec 7.4 and 7.10).
use crate::common;

use common::land::{node, tiles, LandMap, VILLAGE, WEST};
use common::metals::assert_physical_balance;
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::{PlayerState, Walk};
use fes_sim::commands::walk::{GoodsLeft, LeaveGoods};
use fes_sim::economy::metal_flows::MetalFlows;
use fes_sim::views::player_place;
use fes_sim::{Command, PlayerCommand, RejectCode, SimEventRecord as E, Simulation};

const SOLITH: usize = 0;

fn player(sim: &Simulation) -> &PlayerState {
    sim.world().get::<PlayerState>()
}

/// The player on the first bare road tile behind the western city.
fn walker(map: &LandMap) -> (Simulation, Walk) {
    let mut sim = map.build();
    let from = node(&sim, WEST);
    let file = tiles(&sim);
    let at = |key: &str| {
        let on = |k: &Option<String>| k.as_deref() == Some(key);
        file.node_key.iter().position(on).unwrap()
    };
    let walk = Walk {
        tile: at(WEST) as i32 + 1,
        region: node(&sim, "x_n1_r1"),
        fee_paid: true,
    };
    assert_ne!(walk.tile, at(VILLAGE) as i32);
    assert_eq!(file.node_key[walk.tile as usize], None);
    let state = sim.context_mut().world.get_mut::<PlayerState>();
    (state.node, state.walk) = (from, Some(walk));
    (sim, walk)
}

fn loaded(map: &LandMap, sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let db = GameDatabase::load(map).expect("database");
    Simulation::load(db, MapDef::load(map).expect("map"), &sim.save())
}

#[test]
fn a_player_on_a_bare_tile_is_on_the_road() {
    let map = LandMap::new(&[]);
    let mut sim = map.build();
    let home = player_place(sim.context()).unwrap();
    let on = tiles(&sim).node_key[home.tile as usize].as_deref();
    assert_eq!(on.map(|key| node(&sim, key)), Some(home.node));
    assert!(!home.on_the_road);
    let walk;
    (sim, walk) = walker(&map);
    let place = player_place(sim.context()).unwrap();
    assert_eq!((place.node, place.tile), (node(&sim, WEST), walk.tile));
    assert_eq!(place.region, walk.region);
    assert!(place.on_the_road && player(&sim).is_travelling());
    for wait in [false, true] {
        if wait {
            sim.queue(PlayerCommand::WaitOnRoad.into_command());
        }
        sim.step().unwrap();
        let now = player(&sim);
        assert_eq!((now.node, now.walk), (node(&sim, WEST), Some(walk)));
        assert_eq!((now.travel_destination, now.arrival_turn), (-1, -1));
    }
}

#[test]
fn tile_and_last_region_are_saved() {
    let map = LandMap::new(&[]);
    let (sim, walk) = walker(&map);
    let back = loaded(&map, &sim).unwrap();
    assert_eq!(player(&back).walk, Some(walk));
    assert_eq!(back.world_hash(), sim.world_hash());
    let home = map.build();
    assert_ne!(home.world_hash(), sim.world_hash());
    assert_eq!(player(&loaded(&map, &home).unwrap()).walk, None);
}

#[test]
fn left_goods_are_lost_like_goods_taken_on_the_road() {
    let (mut sim, walk) = walker(&LandMap::new(&[]));
    let ctx = sim.context_mut();
    let db = &ctx.services.database;
    let coin_metal = db.try_get_good("solith", QualityGrade::High).unwrap().0;
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, coin_metal, 10);
    ctx.world.get_mut::<MetalFlows>().start[SOLITH] += 18_000;
    assert_physical_balance(&sim, "before");
    let coins = player(&sim).coins.clone();
    let out = sim.world().get::<MetalFlows>().other_out[SOLITH];
    let leave = LeaveGoods {
        good: coin_metal,
        quantity: 4,
    };
    assert_eq!(leave.validate(sim.context()).reject(), None);
    leave.apply(sim.context_mut());
    let world = sim.world();
    let cart = world.get::<CargoTable>();
    assert_eq!(cart.quantity_of(PLAYER_CART, coin_metal), 6);
    assert_eq!(world.get::<MetalFlows>().other_out[SOLITH] - out, 7_200);
    assert_physical_balance(&sim, "after");
    assert_eq!(player(&sim).coins, coins);
    let losses = &sim.world().inventory_write_offs().current;
    let booked: i64 = losses
        .values()
        .map(|loss| loss.known_units + loss.unknown_units)
        .sum();
    assert_eq!(booked, 4);
    let left = GoodsLeft {
        tile: walk.tile,
        good: coin_metal,
        quantity: 6,
        turn: sim.turn(),
    };
    let all = PlayerCommand::LeaveGoods {
        good: coin_metal,
        quantity: 6,
    };
    sim.queue(all.into_command());
    let events = sim.step().unwrap().events;
    assert!(events.contains(&E::GoodsLeft(left)), "{events:?}");
}

#[test]
fn goods_are_left_on_a_bare_tile_only_and_no_more_than_there_are() {
    let map = LandMap::new(&[]);
    let refusal = |sim: &Simulation, quantity: i32| {
        let result = LeaveGoods { good: 0, quantity }.validate(sim.context());
        result.reject().map(|reason| reason.code)
    };
    let load = |sim: &mut Simulation| {
        let cart = sim.context_mut().world.get_mut::<CargoTable>();
        cart.clear(PLAYER_CART);
        cart.change(PLAYER_CART, 0, 3);
    };
    let mut home = map.build();
    load(&mut home);
    assert_eq!(refusal(&home, 1), Some(RejectCode::NotTravelling));
    let (mut sim, _) = walker(&map);
    load(&mut sim);
    assert_eq!(refusal(&sim, 0), Some(RejectCode::InvalidQuantity));
    assert_eq!(refusal(&sim, 4), Some(RejectCode::NoStock));
    assert_eq!(refusal(&sim, 3), None);
}
