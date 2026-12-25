//! Upkeep and decay by stretch, and the player's road on tiles (tile territory, section 9, "Works").
use super::*;
use crate::agents::production::seed::tests::coins;
use crate::agents::road_works::{samples::*, validate};
use crate::commands::places::BuildRoad;
use crate::commands::{Command, CommandResult};
use crate::economy::HouseholdCash;
use crate::world::{TileGround, TileRoads, TileWorks, Way, Work, WorkHolder, WorkKind};
use crate::Simulation;
use fes_data::RoadGrade;

/// A small map whose only works are these stretches, one tile each, kept by nation 0.
fn with_stretches(kinds: &[WorkKind], from: &[i32]) -> Simulation {
    let mut sim = tile_sim(1);
    let ctx = sim.context_mut();
    let roads = ctx.world.get_mut::<TileRoads>();
    let size = roads.now().len();
    let paved: Vec<usize> = (0..size)
        .filter(|&t| roads.grade(t) >= RoadGrade::Paved)
        .collect();
    paved
        .into_iter()
        .for_each(|t| roads.set_grade(t, RoadGrade::Road));
    let roads = (0..size as u32).filter(|&t| roads.grade(t as usize) == RoadGrade::Road);
    let mut works = TileWorks::new(size);
    let ground = TileGround::of(&ctx.services).unwrap();
    for ((tile, &kind), &from) in roads.zip(kinds).zip(from) {
        works.begin(ground.work(kind, vec![tile], WorkHolder::Nation(0), (from, from), 0));
    }
    let roads = ctx.world.get_mut::<TileRoads>();
    (0..works.count()).for_each(|at| works.finish(at, roads));
    *ctx.world.get_mut::<TileWorks>() = works;
    ctx.world.get_mut::<BankState>().player_deposit.fill(0);
    ctx.world.get_mut::<PlayerState>().coins.fill(0);
    sim
}

fn at(sim: &mut Simulation, turn: i32) {
    sim.context_mut().world.get_mut::<crate::SimClock>().turn = turn;
}

fn keep(sim: &mut Simulation, turn: i32) {
    at(sim, turn);
    let before = coins(sim.context());
    RoadSystem.execute(sim.context_mut()).unwrap();
    assert_eq!(coins(sim.context()), before);
    validate(sim.context()).unwrap();
}

fn reserve(sim: &mut Simulation, coins: i64) {
    sim.context_mut().world.get_mut::<BankState>().reserve[0] = coins;
}

fn cash(sim: &Simulation, node: i32) -> i64 {
    sim.world().get::<HouseholdCash>().cash[node as usize]
}

fn works(sim: &Simulation) -> &TileWorks {
    sim.world().get()
}

fn upkeep(sim: &Simulation) -> i64 {
    sim.context().services.database.config.road_upkeep
}

fn places(sim: &Simulation, seat: bool) -> Vec<i32> {
    let nodes = sim.context().services.get::<NodeTable>();
    let settled = |&node: &i32| nodes.level_of(node) >= WorldLevel::City;
    let all = (0..nodes.count() as i32).filter(settled);
    all.filter(|&node| nodes.is_seat(node) == seat).collect()
}

#[test]
fn the_holder_pays_a_stretch_once_and_an_unpaved_road_costs_nothing() {
    let place = places(&tile_sim(1), true)[0];
    let mut sim = with_stretches(&[WorkKind::Paving, WorkKind::Road], &[place, place]);
    reserve(&mut sim, 100_000_000);
    let (before, start) = (cash(&sim, place), works(&sim).clone());
    keep(&mut sim, 1);
    let due = upkeep(&sim);
    assert_eq!(cash(&sim, place), before + due);
    assert_eq!(sim.world().get::<BankState>().reserve[0], 100_000_000 - due);
    assert_eq!(works(&sim), &start);
}

#[test]
fn paving_nobody_keeps_falls_in_four_steps_and_leaves_the_road() {
    let place = places(&tile_sim(1), true)[0];
    let kinds = [WorkKind::Paving, WorkKind::Highway, WorkKind::Road];
    let mut sim = with_stretches(&kinds, &[place; 3]);
    reserve(&mut sim, 0);
    let tiles: Vec<usize> = works(&sim).iter().map(|w| w.tiles[0] as usize).collect();
    let mut steps = vec![4];
    let mut lost = 0;
    for turn in 1..=1000 {
        keep(&mut sim, turn);
        let road = sim.world().get::<TileRoads>().road(tiles[0]);
        if steps.last() != Some(&road.paving) {
            steps.push(road.paving);
        }
        lost = turn;
        if works(&sim).count() == 1 {
            break;
        }
    }
    let decay = sim.context().services.database.config.road_decay_permille;
    assert_eq!(steps, [4, 3, 2, 1, 0]);
    assert_eq!(lost, (MAX_CONDITION + decay - 1) / decay);
    let roads = sim.world().get::<TileRoads>();
    let grades = tiles.iter().map(|&tile| roads.grade(tile));
    let left = [RoadGrade::Road, RoadGrade::Highway, RoadGrade::Road];
    assert!(grades.eq(left));
    let lost = sim.context().events.pending_since::<RoadLost>(0);
    assert_eq!(lost.count(), 2, "the paving and the highway");
}

#[test]
fn the_roads_of_the_core_towns_are_kept_first() {
    let seat = places(&tile_sim(1), true)[0];
    let other = places(&tile_sim(1), false)[0];
    let mut sim = with_stretches(&[WorkKind::Paving; 2], &[other, seat]);
    let due = upkeep(&sim);
    reserve(&mut sim, 0);
    let bank = sim.world().get::<BankState>();
    let short = due - bank.spendable(0);
    reserve(&mut sim, short);
    keep(&mut sim, 1);
    let conditions: Vec<i32> = works(&sim).iter().map(|w| w.condition).collect();
    assert!(conditions[0] < MAX_CONDITION && conditions[1] == MAX_CONDITION);
}

/// The player at one end of a way that `fits`, with coins; the other end.
fn player_beside(
    sim: &mut Simulation,
    fits: impl Fn(&[RoadGrade]) -> bool,
) -> (i32, i32, Vec<u32>) {
    let routes = sim.context().services.get::<RouteTable>();
    let roads = sim.world().get::<TileRoads>();
    let way = (0..routes.count()).find_map(|r| {
        let tiles = &routes.entry(r)?.tiles;
        let grades: Vec<RoadGrade> = tiles.iter().map(|&t| roads.grade(t as usize)).collect();
        fits(&grades).then(|| (routes.from[r], routes.to[r], tiles.clone()))
    });
    let (from, to, tiles) = way.expect("a way that fits");
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = from;
    player.coins.fill(10_000_000);
    (from, to, tiles)
}

fn refusal(sim: &Simulation, to: i32) -> Option<String> {
    match (BuildRoad { destination: to }).validate(sim.context()) {
        CommandResult::Ok => None,
        CommandResult::Error(text) => Some(text),
        CommandResult::Rejected(r) => Some(r.text),
    }
}

/// Commissions the road, waits until it stands and builds the tables; the work.
fn build(sim: &mut Simulation, (from, to): (i32, i32), turn: i32) -> Work {
    at(sim, turn);
    assert_eq!(refusal(sim, to), None);
    let (before, paid) = (coins(sim.context()), cash(sim, from));
    BuildRoad { destination: to }.apply(sim.context_mut());
    assert_eq!(coins(sim.context()), before);
    let work = works(sim).iter().last().unwrap().clone();
    let config = sim.context().services.database.config.clone();
    let price = i64::from(config.road_build_cost_per_tile) * work.tiles.len() as i64;
    assert_eq!(cash(sim, from), paid + price);
    assert_eq!((work.holder, work.finished), (WorkHolder::Player, false));
    let again = refusal(sim, to);
    assert_eq!(
        again.as_deref(),
        Some("A road is already being built there.")
    );
    keep(sim, turn + config.road_build_weeks - 1);
    assert!(!works(sim).iter().last().unwrap().finished);
    keep(sim, turn + config.road_build_weeks);
    let work = works(sim).iter().last().unwrap().clone();
    assert!(work.finished);
    crate::agents::tile_works::TileWorksSystem
        .execute(sim.context_mut())
        .unwrap();
    work
}

#[test]
fn the_player_lays_a_road_then_paves_it_and_the_way_gets_better() {
    let mut sim = tile_sim(2);
    open_the_roads(&mut sim);
    let mut tables = crate::agents::tile_works::TileWorksSystem;
    tables.execute(sim.context_mut()).unwrap();
    let open = |grades: &[RoadGrade]| grades.contains(&RoadGrade::None);
    let (from, to, way) = player_beside(&mut sim, open);
    let numbers = |sim: &Simulation| {
        let routes = sim.context().services.get::<RouteTable>();
        let r = routes.between(from, to, Way::Land).unwrap();
        (routes.travel_turns[r], routes.cost_per_unit[r])
    };
    let start = sim.world().get::<TileRoads>().clone();
    let before = numbers(&sim);
    let road = build(&mut sim, (from, to), 10);
    assert_eq!(road.kind, WorkKind::Road);
    let bare = |&t: &u32| start.grade(t as usize) == RoadGrade::None;
    assert!(road
        .tiles
        .iter()
        .copied()
        .eq(way.iter().copied().filter(|t| bare(t))));
    let laid = numbers(&sim);
    assert!(
        laid.0 <= before.0 && laid.1 < before.1,
        "{laid:?} after {before:?}"
    );

    let paving = build(&mut sim, (from, to), 100);
    assert_eq!(paving.kind, WorkKind::Paving);
    let paved = numbers(&sim);
    assert!(
        paved.0 == laid.0 && paved.1 < laid.1,
        "{paved:?} after {laid:?}"
    );
    let done = refusal(&sim, to);
    assert_eq!(done.as_deref(), Some("The road is already paved."));
    let data = &sim.context().services;
    let (db, map) = ((*data.database).clone(), (*data.map).clone());
    let loaded = Simulation::load(db, map, &sim.save()).unwrap();
    assert_eq!(loaded.world_hash(), sim.world_hash());
}

/// Weeks of the whole engine with a road under way: two runs and a loaded one stay equal.
#[test]
fn a_loaded_world_with_a_road_under_way_goes_on_as_the_first() {
    let run = |weeks: i32| {
        let mut sim = tile_sim(2);
        open_the_roads(&mut sim);
        sim.step().unwrap();
        let open = |grades: &[RoadGrade]| grades.contains(&RoadGrade::None);
        let (_, to, _) = player_beside(&mut sim, open);
        sim.queue(Box::new(BuildRoad { destination: to }));
        (0..weeks).for_each(|_| drop(sim.step().unwrap()));
        sim
    };
    let mut first = run(2);
    let begun = |work: &Work| work.holder == WorkHolder::Player && !work.finished;
    assert!(works(&first).iter().any(begun));
    assert_eq!(first.world_hash(), run(2).world_hash());
    let data = &first.context().services;
    let (db, map) = ((*data.database).clone(), (*data.map).clone());
    let mut loaded = Simulation::load(db, map, &first.save()).unwrap();
    let weeks = first.context().services.database.config.road_build_weeks;
    for _ in 0..weeks {
        first.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(first.world_hash(), loaded.world_hash());
    }
    assert!(!works(&first).iter().any(begun));
}
