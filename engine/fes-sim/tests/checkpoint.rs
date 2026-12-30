//! A checkpoint watches the back ways into its territory (building race design BK4; plan K-r and
//! K-s). The ways of the merchants round it are tested beside their search.
use crate::buildings::{finish, level_on};
use crate::common::land::{node, tiles, EAST, MIDDLE, WEST};
use crate::common::on_tiles;
use crate::walk::{fees, tolls, Traveller};
use fes_core::testing::free_data_dir;
use fes_core::{Fx, WorldLevel};
use fes_sim::agents::buildings::checkpoint::{gain_at, watched};
use fes_sim::agents::buildings::{may_stand, BuildingState};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::tile_works::TileWorksSystem;
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::travel::Travel;
use fes_sim::commands::Command;
use fes_sim::economy::MarketStore;
use fes_sim::views::journey_quote;
use fes_sim::world::{
    Criterion, LandEntry, NodeTable, NodeTolls, RouteTable, TileCosts, TileHolders, TileWorks, Way,
    WorkHolder, WorkKind,
};
use fes_sim::{CommandResult, RejectCode, Simulation, System};
use std::collections::BTreeMap;

const NORTH: i32 = 0;
const ROAD: i32 = 1;
const SOUTH: i32 = 2;

/// A checkpoint of the king on a tile, for the town of its region; the tables follow.
fn guard(sim: &mut Simulation, town: i32, tile: i32) {
    let post = (town, tile as u32);
    let work = level_on(sim, WorkKind::Checkpoint, WorkHolder::Nation(0), post);
    finish(sim, work);
    TileWorksSystem.execute(sim.context_mut()).expect("works");
}

/// Where the territory of a town may have one more.
fn room(sim: &Simulation, town: i32) -> Option<u32> {
    let ctx = sim.context();
    may_stand(&ctx.world, &ctx.services, town, WorkKind::Checkpoint)
}

fn missed(sim: &Simulation) -> &BTreeMap<u32, i64> {
    &sim.world().get::<BuildingState>().untolled_year
}

impl Traveller {
    fn guarded(mut self, town: &str, row: i32, column: i32) -> Self {
        let (town, tile) = (node(&self.sim, town), self.tile(row, column));
        guard(&mut self.sim, town, tile);
        self
    }

    /// Steps east into `column` from the tile before it, coming from `region`.
    fn enter(&mut self, row: i32, column: i32, region: &str) -> Vec<(i32, i64)> {
        self.stand(self.tile(row, column - 1), region);
        let events = self.go(&[self.tile(row, column)]);
        assert_eq!(fees(&events)[0].1, 0, "the fee of the road is for roads");
        tolls(&events)
    }
}

fn loaded() -> Traveller {
    Traveller::loaded(&["road.base_fee,0"])
}

#[test]
fn a_watched_back_way_pays_what_the_road_pays() {
    let by_road = loaded().enter(ROAD, 7, "x_n1_r1");
    assert_eq!(by_road.len(), 1);
    assert!(by_road[0].1 > 0);
    assert_eq!(loaded().enter(NORTH, 7, "x_n1_r1"), []);
    let mut walk = loaded().guarded(MIDDLE, NORTH, 7);
    assert_eq!(walk.enter(NORTH, 7, "x_n1_r1"), by_road);
    assert_eq!(walk.player().walk.unwrap().region, by_road[0].0);
}

#[test]
fn beside_it_nothing() {
    let mut walk = loaded().guarded(MIDDLE, NORTH, 7);
    assert_eq!(walk.enter(SOUTH, 7, "x_n1_r1"), []);
    // It looks after its own border alone: the way out is free.
    walk.stand(walk.tile(NORTH, 7), "x_n1_r2");
    let way = walk.row(NORTH, [6, 5, 4]);
    assert_eq!(tolls(&walk.go(&way)), []);
}

#[test]
fn two_watched_tiles_one_toll() {
    let mut walk = loaded().guarded(MIDDLE, NORTH, 7).guarded(MIDDLE, NORTH, 9);
    walk.stand(walk.tile(NORTH, 6), "x_n1_r1");
    let way = walk.row(NORTH, [7, 8, 9]);
    assert_eq!(tolls(&walk.go(&way)).len(), 1);
    // Out on the waste and back in: the last territory is still this one.
    walk.close();
    let way = walk.row(NORTH, [8, 7, 6, 7]);
    assert_eq!(tolls(&walk.go(&way)), []);
}

#[test]
fn at_a_border_the_licence_is_checked() {
    let mut walk = loaded().guarded(EAST, NORTH, 10);
    walk.stand(walk.tile(NORTH, 9), "x_n1_r2");
    let over = [walk.tile(NORTH, 10)];
    assert_eq!(walk.refusal(&over), RejectCode::NoLicence);
    walk.licence("x_n1");
    let paid = tolls(&walk.go(&over));
    assert_eq!(paid[0].0, node(&walk.sim, "x_n2_r1"));
}

#[test]
fn it_watches_only_its_own_land() {
    let seen = |walk: &Traveller| {
        let (world, services) = (walk.sim.world(), &walk.sim.context().services);
        let holders = services.get::<TileHolders>();
        let seen = watched(world.get(), tiles(&walk.sim), holders);
        assert_eq!(services.get::<TileCosts>().watched(), seen);
        let on = |&tile: &usize| seen[tile];
        (0..seen.len()).filter(on).collect::<Vec<_>>()
    };
    let mut walk = loaded();
    assert!(seen(&walk).is_empty());
    // A site watches nothing yet.
    let (town, tile) = (node(&walk.sim, MIDDLE), walk.tile(SOUTH, 7));
    let post = (town, tile as u32);
    let work = level_on(&walk.sim, WorkKind::Checkpoint, WorkHolder::Nation(0), post);
    let works = walk.sim.context_mut().world.get_mut::<TileWorks>();
    works.begin(work);
    TileWorksSystem.execute(walk.sim.context_mut()).unwrap();
    assert!(seen(&walk).is_empty());
    // The waste west of it stays out; row 2 is even, so its neighbours above are one column back.
    let walk = loaded().guarded(MIDDLE, SOUTH, 7);
    let own = [(ROAD, 7), (SOUTH, 7), (SOUTH, 8), (SOUTH + 1, 7)];
    assert_eq!(seen(&walk), own.map(|(r, c)| walk.tile(r, c) as usize));
}

#[test]
fn the_danger_is_a_quarter_lower_on_and_off_the_road() {
    let config = [
        "terrain.trail.danger_permille,200",
        "terrain.road.danger_permille,50",
    ];
    let danger = |walk: &Traveller, row: i32| {
        let costs = walk.sim.context().services.get::<TileCosts>();
        let cost = costs.tile(walk.tile(row, 7) as usize).unwrap();
        Fx::from_raw(cost.danger)
    };
    let walk = Traveller::loaded(&config);
    let quarter = |fx: Fx| Fx::from_raw(fx.raw() * 750 / 1000);
    let before = [NORTH, SOUTH].map(|row| danger(&walk, row));
    let road = danger(&walk, ROAD);
    assert_eq!(before, [Fx::from_permille(200); 2]);
    // Column 7 of the road is paved, which makes it safer already.
    assert!(road > Fx::ZERO && road <= Fx::from_permille(50));
    let walk = walk.guarded(MIDDLE, NORTH, 7);
    assert_eq!(danger(&walk, NORTH), Fx::from_permille(150));
    assert_eq!(danger(&walk, ROAD), quarter(road));
    assert_eq!(danger(&walk, SOUTH), before[1], "not watched");
}

/// Open ground is hardly dearer than the road, so that a way round a gate pays.
const CHEAP_GROUND: &[&str] = &["road.charge.plains,1", "trail.charge.plains,2"];

/// The cheapest way to the middle city, and the tile where it enters that region.
fn cheapest(walk: &Traveller) -> (PlannedJourney, i32, Vec<(i32, i64)>) {
    let (sim, order) = (&walk.sim, Criterion::ALL);
    let destination = node(sim, MIDDLE);
    let seen = journey_quote(sim.context(), destination, order, false, false).unwrap();
    let [cheap, ..] = seen.ways;
    let holders = sim.context().services.get::<TileHolders>();
    let region = node(sim, "x_n1_r2");
    let mut way = cheap.tiles.iter();
    let entry = way.find(|&&tile| holders.region(tile as usize) == region);
    let journey = PlannedJourney {
        destination,
        way: cheap.by,
        order,
        guards: false,
        insurance: false,
    };
    (journey, *entry.unwrap(), cheap.tolls)
}

#[test]
fn the_player_walks_round_it() {
    let mut walk = Traveller::loaded(CHEAP_GROUND);
    let gate = node(&walk.sim, "x_n1_r2");
    let is_free = |tolls: &[(i32, i64)]| tolls.iter().all(|toll| toll.0 != gate);
    let (_, entry, paid) = cheapest(&walk);
    assert!(is_free(&paid));
    let town = node(&walk.sim, MIDDLE);
    guard(&mut walk.sim, town, entry);
    let (_, other, paid) = cheapest(&walk);
    assert!(is_free(&paid) && other != entry);
    let costs = walk.sim.context().services.get::<TileCosts>();
    assert!(costs.watched()[entry as usize] && !costs.watched()[other as usize]);
}

#[test]
fn no_toll_for_a_border_already_crossed() {
    // The player stands on the tile when the checkpoint opens.
    let mut walk = loaded();
    walk.stand(walk.tile(NORTH, 7), "x_n1_r2");
    let mut walk = walk.guarded(MIDDLE, NORTH, 7);
    let way = walk.row(NORTH, [8, 7]);
    assert_eq!(tolls(&walk.go(&way)), []);
    // A journey under way has paid all it owes.
    let mut walk = Traveller::loaded(CHEAP_GROUND);
    let (journey, entry, _) = cheapest(&walk);
    assert_eq!(journey.validate(walk.sim.context()), CommandResult::Ok);
    journey.apply(walk.sim.context_mut());
    walk.events();
    let counted: Vec<u32> = missed(&walk.sim).keys().copied().collect();
    assert_eq!(counted, [entry as u32]);
    let (town, coins) = (journey.destination, walk.coins());
    guard(&mut walk.sim, town, entry);
    for _ in 0..8 {
        assert_eq!(tolls(&walk.close()), []);
    }
    assert_eq!((walk.player().node, walk.coins()), (town, coins));
}

#[test]
fn untolled_cargo_is_counted_where_it_entered() {
    let due = loaded().enter(ROAD, 7, "x_n1_r1")[0].1;
    let mut walk = loaded();
    let entry = walk.tile(NORTH, 7) as u32;
    walk.enter(NORTH, 7, "x_n1_r1");
    assert_eq!(missed(&walk.sim), &BTreeMap::from([(entry, due)]));
    // A toll that was paid is not counted as missed.
    let mut paid = loaded().guarded(MIDDLE, NORTH, 7);
    for row in [NORTH, ROAD] {
        assert_eq!(paid.enter(row, 7, "x_n1_r1").len(), 1);
    }
    assert!(missed(&paid.sim).is_empty());
    // An empty cart has nothing to count.
    walk.sim
        .context_mut()
        .world
        .get_mut::<CargoTable>()
        .clear(PLAYER_CART);
    walk.enter(NORTH, 7, "x_n1_r1");
    assert_eq!(missed(&walk.sim).values().sum::<i64>(), due);

    // What one here or beside it would take of last year's; a tile already watched counts no more.
    let state = walk.sim.context_mut().world.get_mut::<BuildingState>();
    state.untolled_last = std::mem::take(&mut state.untolled_year);
    let gain = |walk: &Traveller, row: i32, column: i32| {
        let services = &walk.sim.context().services;
        let (holders, costs) = (services.get::<TileHolders>(), services.get::<TileCosts>());
        let state = walk.sim.world().get::<BuildingState>();
        let tile = walk.tile(row, column) as usize;
        gain_at(state, tiles(&walk.sim), holders, costs.watched(), tile)
    };
    let gains = |walk: &Traveller| {
        let places = [(NORTH, 7), (NORTH, 8), (ROAD, 7), (SOUTH, 7), (NORTH, 6)];
        places.map(|(row, column)| gain(walk, row, column))
    };
    assert_eq!(gains(&walk), [due, due, due, 0, 0]);
    let walk = walk.guarded(MIDDLE, NORTH, 8);
    assert_eq!(gains(&walk), [0; 5]);
}

/// It stands on a free tile at the edge of its territory and nowhere else.
#[test]
fn a_checkpoint_stands_at_the_edge() {
    let mut walk = Traveller::loaded(&["checkpoint.max,20"]);
    let (town, west) = (node(&walk.sim, MIDDLE), node(&walk.sim, WEST));
    let mut taken = Vec::new();
    while let Some(tile) = room(&walk.sim, town) {
        assert!(!taken.contains(&tile));
        taken.push(tile);
        guard(&mut walk.sim, town, tile as i32);
    }
    taken.sort_unstable();
    let row = |row: i32| [7, 9].map(|column| walk.tile(row, column) as u32);
    let inside = [NORTH, ROAD, SOUTH, SOUTH + 1].map(|row| walk.tile(row, 8) as u32);
    assert!(taken.starts_with(&row(NORTH)) && taken.ends_with(&row(SOUTH + 1)));
    assert!(!inside.iter().any(|tile| taken.contains(tile)));
    let other = room(&walk.sim, west);
    assert!(other.is_some_and(|tile| tile as i32 % tiles(&walk.sim).cols == 4));
}

/// A way of the sample world that enters one region, where nobody looks.
fn free_way(sim: &Simulation) -> LandEntry {
    let routes = sim.context().services.get::<RouteTable>();
    let mut ways = (0..routes.count()).filter_map(|r| routes.entry(r));
    let found = ways.find(|way| way.untolled.len() == 1 && way.gates.is_empty());
    found.expect("a free way").clone()
}

#[test]
fn a_trip_of_the_player_is_counted_too() {
    let mut sim = on_tiles::build(free_data_dir());
    let way = free_way(&sim);
    let (tile, levy) = way.untolled[0];
    let ctx = sim.context_mut();
    let markets = ctx.world.get::<MarketStore>();
    let cell = markets.market_cell_start[levy.market as usize] as usize;
    let (good, price) = (markets.cell_good[cell], i64::from(markets.price[cell]));
    let rates = ctx.services.get::<NodeTolls>();
    let due = Fx::from_raw(rates.tariff[levy.toll.unwrap() as usize]).mul_int(2 * price);
    let player = ctx.world.get_mut::<PlayerState>();
    (player.node, player.travel_destination) = (way.from, -1);
    player.coins.fill(1_000_000_000);
    let cart = ctx.world.get_mut::<CargoTable>();
    cart.clear(PLAYER_CART);
    cart.change(PLAYER_CART, good, 2);
    let trip = Travel {
        destination: way.to,
        way: Some(Way::Land),
        guards: false,
        insurance: false,
    };
    assert_eq!(trip.validate(ctx), CommandResult::Ok);
    trip.apply(ctx);
    assert!(due > 0);
    assert_eq!(missed(&sim), &BTreeMap::from([(tile, due)]));
}

/// The tables of a loaded world know the checkpoints of the save.
#[test]
fn loading_gives_the_same_ways() {
    let mut sim = on_tiles::build(free_data_dir());
    let routes = |sim: &Simulation| sim.context().services.get::<RouteTable>().clone();
    let before = routes(&sim);
    // At the edge of each territory as many as it may have.
    let nodes = sim.context().services.get::<NodeTable>();
    let regions = (0..nodes.count() as i32)
        .filter(|&node| nodes.level_of(node) == WorldLevel::Region)
        .map(|region| nodes.core[region as usize]);
    for town in regions.collect::<Vec<_>>() {
        while let Some(tile) = room(&sim, town) {
            guard(&mut sim, town, tile as i32);
        }
    }
    let now = routes(&sim);
    assert_ne!(now, before);
    assert_eq!((&now.from, &now.to), (&before.from, &before.to));

    let (db, map) = on_tiles::load(free_data_dir());
    let again = Simulation::load(db, map, &sim.save()).expect("load");
    assert_eq!(routes(&again), now);
    let watched = |sim: &Simulation| {
        let costs = sim.context().services.get::<TileCosts>();
        costs.watched().to_vec()
    };
    assert_eq!(watched(&again), watched(&sim));
    assert_eq!(again.world_hash(), sim.world_hash());
}

/// Tolls so high that merchants leave the roads.
#[test]
fn one_and_eight_workers_count_the_same() {
    let run = |workers: usize| {
        let mut sim = on_tiles::build(free_data_dir());
        sim.set_workers(workers);
        let rates = sim.context_mut().services.get_mut::<NodeTolls>();
        rates.tariff.fill(Fx::from_permille(400).raw());
        let mut weeks = 0;
        while missed(&sim).is_empty() && weeks < 60 {
            sim.step().expect("a week");
            weeks += 1;
        }
        (weeks, missed(&sim).clone(), sim.world_hash())
    };
    let one = run(1);
    assert!(
        !one.1.is_empty(),
        "nobody left the roads in {} weeks",
        one.0
    );
    assert_eq!(one, run(8));
}
