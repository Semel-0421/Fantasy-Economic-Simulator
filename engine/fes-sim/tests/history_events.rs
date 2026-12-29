//! Prehistory effects use the live economy and leave a saved chronicle.
use crate::common;
use fes_core::{Fx, IndustryTier};
use fes_sim::agents::requests::{NewRequest, Poster};
use fes_sim::agents::start::demand::regions;
use fes_sim::agents::start::history::{apply_due, plan, HistoryEvent, HistoryKind, HistoryLog};
use fes_sim::agents::{production::lines_of, FacilityTable, GroupTable, RequestBoard};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::testing::requests::post_funded;
use fes_sim::world::{NodeTable, RoadDistances, RouteTable};
use fes_sim::Simulation;
use std::sync::Arc;

const BASE: [&str; 2] = ["world.prehistory_weeks,0", "world.sized_start,1"];

fn base() -> Simulation {
    common::build(&common::sample_config(&BASE), 1)
}

fn stage(sim: &mut Simulation, kind: HistoryKind, region: usize) {
    let city = regions(sim.context().services.get::<NodeTable>())[region].city;
    let turn = sim.turn();
    Arc::make_mut(&mut sim.context_mut().services.database)
        .config
        .world_prehistory_weeks = 104;
    sim.context_mut()
        .world
        .add(HistoryLog::new(vec![HistoryEvent {
            kind,
            region,
            node: city,
            turn,
        }]))
        .unwrap();
}
fn apply(sim: &mut Simulation) {
    apply_due(sim.context_mut()).unwrap();
}

#[test]
fn crop_failure_cuts_yield_for_26_weeks() {
    let mut sim = base();
    let before = lines_of(sim.context());
    stage(&mut sim, HistoryKind::CropFailure, 0);
    apply(&mut sim);
    let region = regions(sim.context().services.get::<NodeTable>())[0].clone();
    let facilities = sim.world().get::<FacilityTable>();
    let db = &sim.context().services.database;
    let after = lines_of(sim.context());
    let mut cut = 0;
    for f in 0..facilities.count() {
        for k in before.start[f]..before.start[f + 1] {
            let good = &db.goods[before.good[k] as usize];
            let affected = region.nodes.contains(&facilities.node[f])
                && before.is_input[k] == 0
                && db.categories[good.category_index as usize].key == "crops";
            if affected {
                assert_eq!(
                    after.output_mul[k],
                    Fx::round_shift(before.output_mul[k] * Fx::from_permille(400).raw())
                );
                cut += 1;
            } else {
                assert_eq!(after.output_mul[k], before.output_mul[k]);
            }
        }
    }
    assert!(cut > 0);
    for _ in 0..25 {
        sim.step().unwrap();
    }
    assert!(
        sim.world()
            .get::<HistoryLog>()
            .crop_multiplier(region.city, sim.turn())
            < Fx::ONE
    );
    sim.step().unwrap();
    assert_eq!(
        sim.world()
            .get::<HistoryLog>()
            .crop_multiplier(region.city, sim.turn()),
        Fx::ONE
    );
}

fn source(sim: &Simulation) -> (usize, usize) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    for (r, region) in regions(sim.context().services.get::<NodeTable>())
        .iter()
        .enumerate()
    {
        for f in 0..facilities.count() {
            let def = &db.facilities[facilities.def_index[f] as usize];
            if facilities.level[f] > 0
                && region.nodes.contains(&facilities.node[f])
                && def.tier == IndustryTier::Primary
                && db.recipes[def.method(db.era()).recipe]
                    .outputs
                    .iter()
                    .any(|l| matches!(db.good(l.good).base_key.as_str(), "ore" | "salt"))
            {
                return (r, f);
            }
        }
    }
    panic!("source in the test world");
}
#[test]
fn worked_out_mine_closes_the_source() {
    let mut sim = base();
    let (r, _) = source(&sim);
    let before = sim.world().get::<FacilityTable>().level.clone();
    let places = regions(sim.context().services.get::<NodeTable>());
    let candidates: Vec<_> = sim
        .world()
        .get::<FacilityTable>()
        .node
        .iter()
        .enumerate()
        .filter(|(_, node)| places[r].nodes.contains(node))
        .map(|(f, &n)| (f, n))
        .collect();
    // Every possible target has a real escrow and an input-store row before it closes.
    for (f, node) in candidates {
        let new = NewRequest {
            poster: Poster::Facility(f as i32),
            node,
            good: 0,
            min_grade: fes_core::QualityGrade::Low,
            quantity: 5,
            reward: 2,
            posted: 0,
            deadline: 10,
        };
        let world = &mut sim.context_mut().world;
        post_funded(world, new, Account::Facility(f as i32));
    }
    let stores = sim.world().get::<fes_sim::agents::InputStore>().clone();
    let markets = sim.world().get::<MarketStore>().clone();
    stage(&mut sim, HistoryKind::WorkedOutMine, r);
    let money = common::continent_money(&sim, 0);
    apply(&mut sim);
    let facilities = sim.world().get::<FacilityTable>();
    let closed: Vec<_> = (0..before.len())
        .filter(|&f| before[f] > 0 && facilities.level[f] == 0)
        .collect();
    assert_eq!(closed.len(), 1);
    assert_eq!(facilities.cash[closed[0]], 0);
    let mine = closed[0];
    let (row, owner) = (
        Account::Facility(mine as i32),
        Account::Group(facilities.group[mine]),
    );
    let listed = |markets: &MarketStore, seller: Account, good: i32| -> i64 {
        markets
            .titled_lots()
            .filter(|(cell, lot)| markets.cell_good[*cell] == good && lot.owner == seller)
            .map(|(_, lot)| i64::from(lot.units))
            .sum()
    };
    let store = sim.world().get::<fes_sim::agents::InputStore>();
    for slot in stores.slots(mine) {
        assert_eq!(store.held(mine, slot.good), 0);
        assert_eq!(
            listed(sim.world().get::<MarketStore>(), owner, slot.good),
            listed(&markets, owner, slot.good) + listed(&markets, row, slot.good) + slot.qty,
            "the owner has the mine's goods on top of its own"
        );
    }
    assert!(sim
        .world()
        .get::<RequestBoard>()
        .find(Poster::Facility(closed[0] as i32), 0)
        .is_none());
    assert!(sim
        .world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .all(
            |q| q.poster != fes_sim::agents::requests::Poster::Facility(closed[0] as i32)
                || q.closed
        ));
    assert_eq!(common::continent_money(&sim, 0), money);
    sim.step().unwrap();
    assert_eq!(sim.world().get::<FacilityTable>().level[closed[0]], 0);
}
#[test]
fn new_road_is_cheaper_and_faster() {
    let mut sim = common::build(&common::written_roads_config(&BASE), 1);
    let before = sim.context().services.get::<RouteTable>().clone();
    let old_reach = sim.context().services.get::<RoadDistances>().clone();
    stage(&mut sim, HistoryKind::NewRoad, 0);
    apply(&mut sim);
    let routes = sim.context().services.get::<RouteTable>();
    let changed: Vec<_> = (0..routes.count())
        .filter(|&r| routes.travel_turns[r] != before.travel_turns[r])
        .collect();
    assert!(!changed.is_empty());
    let reach = sim.context().services.get::<RoadDistances>();
    for r in changed {
        assert!(routes.cost_per_unit[r] < before.cost_per_unit[r]);
        assert!(routes.travel_turns[r] < before.travel_turns[r]);
        assert!(reach.turns(routes.from[r], routes.to[r]).unwrap() <= routes.travel_turns[r]);
        assert!(reach.cost(routes.from[r], routes.to[r]).unwrap() <= routes.cost_per_unit[r]);
        let (from, to) = (routes.from[r], routes.to[r]);
        let cap = reach.turns(from, to).unwrap();
        assert!(old_reach.turns(from, to).unwrap() > cap);
        let new = NewRequest {
            poster: Poster::Town(to),
            node: to,
            good: 0,
            min_grade: fes_core::QualityGrade::Low,
            quantity: 1,
            reward: 1,
            posted: 0,
            deadline: 10,
        };
        let mut other = common::build(&common::written_roads_config(&BASE), 1);
        let world = &mut other.context_mut().world;
        let request = post_funded(world, new, Account::Noble(to));
        let board = world.get::<RequestBoard>();
        assert_eq!(board.visible_from(from, &old_reach, cap, 1).count(), 0);
        assert_eq!(
            board.visible_from(from, reach, cap, 1).collect::<Vec<_>>(),
            vec![request]
        );
    }
    let saved = sim.save();
    let mut loaded = Simulation::load(
        (*sim.context().services.database).clone(),
        (*sim.context().services.map).clone(),
        &saved,
    )
    .unwrap();
    assert_eq!(loaded.save(), saved);
    assert_eq!(
        loaded.context().services.get::<RouteTable>().travel_turns,
        routes.travel_turns
    );
    for _ in 0..3 {
        sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(sim.save(), loaded.save());
    }
}
#[test]
fn boom_places_facilities() {
    let mut sim = base();
    let before = sim.world().get::<FacilityTable>().count();
    let money = common::continent_money(&sim, 0);
    let group_cash = sim.world().get::<GroupTable>().cash.clone();
    stage(&mut sim, HistoryKind::Boom, 0);
    apply(&mut sim);
    let facilities = sim.world().get::<FacilityTable>();
    assert!((2..=3).contains(&(facilities.count() - before)));
    assert!(facilities.def_index[before..]
        .iter()
        .all(|&d| d == facilities.def_index[before]));
    assert!(facilities.group[before..]
        .iter()
        .all(|&g| g == facilities.group[before]));
    let g = facilities.group[before] as usize;
    assert!(sim.world().get::<GroupTable>().cash[g] < group_cash[g]);
    assert!(sim.world().get::<GroupTable>().cash[g] >= 0);
    assert_eq!(common::continent_money(&sim, 0), money);
    let saved = sim.save();
    apply(&mut sim);
    assert_eq!(sim.save(), saved, "an applied boom must not run twice");
}
#[test]
fn boom_never_spends_money_the_group_does_not_have() {
    let mut sim = base();
    sim.context_mut().world.get_mut::<GroupTable>().cash.fill(0);
    stage(&mut sim, HistoryKind::Boom, 0);
    let count = sim.world().get::<FacilityTable>().count();
    let money = common::continent_money(&sim, 0);
    apply(&mut sim);
    assert_eq!(sim.world().get::<FacilityTable>().count(), count);
    assert!(sim.world().get::<HistoryLog>().applied().is_empty());
    assert_eq!(common::continent_money(&sim, 0), money);
}
fn directly_linked(routes: &RouteTable, a: &[i32], b: &[i32]) -> bool {
    // Trails do not make regions neighbours (hex trails, spec 7).
    let mut roads = (0..routes.count()).filter(|&r| !routes.is_trail(r));
    roads.any(|r| {
        (a.contains(&routes.from[r]) && b.contains(&routes.to[r]))
            || (b.contains(&routes.from[r]) && a.contains(&routes.to[r]))
    })
}
#[test]
fn events_are_seeded_and_spaced() {
    let mut sim = base();
    Arc::make_mut(&mut sim.context_mut().services.database)
        .config
        .world_prehistory_weeks = 52;
    let a = plan(sim.context()).unwrap();
    assert_eq!(a, plan(sim.context()).unwrap());
    let nodes = sim.context().services.get::<NodeTable>();
    for c in 0..nodes.continent_count() {
        let events: Vec<_> = a
            .events()
            .iter()
            .filter(|e| nodes.continent[e.node as usize] == c)
            .collect();
        // The free map has four city regions per continent in a chain: at most two are nonadjacent.
        assert_eq!(events.len(), 2);
        for (i, e) in events.iter().enumerate() {
            assert!((0..52).contains(&e.turn));
            let places = regions(nodes);
            let routes = sim.context().services.get::<RouteTable>();
            for other in &events[..i] {
                assert_ne!(other.region, e.region);
                assert!(!directly_linked(
                    routes,
                    &places[e.region].nodes,
                    &places[other.region].nodes
                ));
            }
        }
    }
    sim.context_mut()
        .world
        .get_mut::<fes_sim::clock::SimClock>()
        .seed = 2;
    assert_ne!(a, plan(sim.context()).unwrap());
    let source = common::sample_config(&["world.prehistory_weeks,52", "world.sized_start,1"]);
    let sim = common::build(&source, 1);
    let history = sim.world().get::<HistoryLog>();
    assert_eq!(history.events().len(), history.applied().len());
    assert!(history.applied().iter().all(|a| a.turn == a.event.turn));
    assert!(base().world().try_get::<HistoryLog>().is_none());
}
#[test]
fn event_regions_are_nonadjacent_across_sea_links_too() {
    let mut sim = base();
    Arc::make_mut(&mut sim.context_mut().services.database)
        .config
        .world_prehistory_weeks = 52;
    for seed in 0..32 {
        sim.context_mut()
            .world
            .get_mut::<fes_sim::clock::SimClock>()
            .seed = seed;
        let history = plan(sim.context()).unwrap();
        let places = regions(sim.context().services.get::<NodeTable>());
        let routes = sim.context().services.get::<RouteTable>();
        for (i, event) in history.events().iter().enumerate() {
            for other in &history.events()[..i] {
                assert!(
                    !directly_linked(
                        routes,
                        &places[event.region].nodes,
                        &places[other.region].nodes
                    ),
                    "seed={seed}: regions {} and {} share a direct route",
                    event.region,
                    other.region
                );
            }
        }
    }
}
#[test]
fn closing_the_only_source_keeps_the_world_running() {
    let mut sim = base();
    let (r, f) = source(&sim);
    let db = Arc::clone(&sim.context().services.database);
    let source_defs: Vec<_> = db
        .facilities
        .iter()
        .filter(|d| {
            d.tier == IndustryTier::Primary
                && db.recipes[d.method(db.era()).recipe]
                    .outputs
                    .iter()
                    .any(|l| matches!(db.good(l.good).base_key.as_str(), "ore" | "salt"))
        })
        .map(|d| d.index)
        .collect();
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    for other in 0..facilities.count() {
        if other != f && source_defs.contains(&facilities.def_index[other]) {
            facilities.level[other] = 0;
        }
    }
    stage(&mut sim, HistoryKind::WorkedOutMine, r);
    apply(&mut sim);
    let mut posted = false;
    for _ in 0..52 {
        sim.step().unwrap();
        posted |= !sim.world().get::<RequestBoard>().is_empty();
    }
    assert!(posted);
    assert_eq!(sim.world().get::<FacilityTable>().level[f], 0);
}
