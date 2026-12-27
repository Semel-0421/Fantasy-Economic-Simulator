//! A market more than 8 weeks away is no market (tile map design 7.9): a facility neither buys nor
//! sells there, and a good that nobody trades in reach has no market.
use crate::common;

use common::{assert_conserved, build_sample};
use fes_core::WorldLevel;
use fes_sim::agents::demand_forecast::DemandForecastSystem;
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::production::lines::Lines;
use fes_sim::agents::production::lines_of;
use fes_sim::agents::FacilityTable;
use fes_sim::economy::MarketStore;
use fes_sim::seasons::{crops::StandingCrops, offer::KeptShelf};
use fes_sim::world::{NodeTable, RoadDistances, RouteTable};
use fes_sim::{Simulation, System};

/// The sample world with every road that ends in a village `weeks` long.
fn villages_at(weeks: i32) -> Simulation {
    let mut sim = build_sample(&[]);
    let services = &mut sim.context_mut().services;
    let nodes = services.get::<NodeTable>().clone();
    let is_village = |n: i32| nodes.level_of(n) == WorldLevel::Village;
    let routes = services.get_mut::<RouteTable>();
    for r in 0..routes.count() {
        if is_village(routes.from[r]) || is_village(routes.to[r]) {
            routes.travel_turns[r] = weeks;
        }
    }
    let table = routes.clone();
    let roads = services.get_mut::<RoadDistances>();
    *roads = RoadDistances::build(&nodes, &table, roads.max_turns());
    sim
}

/// `villages_at` with every facility of a city moved to a village of that city, so that some buy
/// what their village does not trade.
fn crafts_in_villages_at(weeks: i32) -> Simulation {
    let mut sim = villages_at(weeks);
    let nodes = sim.context().services.get::<NodeTable>().clone();
    let village_of = |city: i32| {
        (0..nodes.count() as i32)
            .find(|&n| nodes.parent[n as usize] == city && nodes.level_of(n) == WorldLevel::Village)
    };
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    for node in &mut facilities.node {
        *node = village_of(*node).unwrap_or(*node);
    }
    sim
}

/// A place a line of a facility trades at: the facility's node, the market, and the road charge.
struct Stop {
    good: i32,
    node: i32,
    market: i32,
    haul: i32,
}

fn market_of(markets: &MarketStore, cell: usize) -> i32 {
    let holds = |&n: &usize| {
        let start = markets.market_cell_start[n] as usize;
        (start..start + markets.market_cell_count[n] as usize).contains(&cell)
    };
    (0..markets.market_cell_start.len()).find(holds).unwrap() as i32
}

/// Every place the lines of the villages' facilities buy at, and every place they sell at.
fn stops(sim: &Simulation, lines: &Lines) -> (Vec<Stop>, Vec<Stop>) {
    let nodes = sim.context().services.get::<NodeTable>();
    let (markets, facilities) = (
        sim.world().get::<MarketStore>(),
        sim.world().get::<FacilityTable>(),
    );
    let (mut buys, mut sells) = (Vec::new(), Vec::new());
    for f in 0..facilities.count() {
        let node = facilities.node[f];
        if nodes.level_of(node) != WorldLevel::Village {
            continue;
        }
        let stop = |good, cell: i32, haul| {
            (cell >= 0).then(|| Stop {
                good,
                node,
                market: market_of(markets, cell as usize),
                haul,
            })
        };
        for k in lines.start[f]..lines.start[f + 1] {
            if lines.is_input[k] != 0 {
                buys.extend(stop(lines.good[k], lines.cell[k], 0));
                buys.extend(lines.inputs(k).filter_map(|(g, c, h)| stop(g, c as i32, h)));
                continue;
            }
            sells.extend(stop(lines.good[k], lines.cell[k], lines.haul[k]));
            sells.extend(stop(lines.up_good[k], lines.up_cell[k], lines.up_haul[k]));
            let grades = lines.output_grades[k].iter();
            sells.extend(grades.filter_map(|&(g, c, _, h)| stop(g, c, h)));
        }
    }
    (buys, sells)
}

fn away(stops: &[Stop]) -> usize {
    stops.iter().filter(|s| s.market != s.node).count()
}

#[test]
fn a_facility_nine_weeks_from_its_city_neither_buys_nor_sells_there() {
    let near = crafts_in_villages_at(1);
    let (buys, sells) = stops(&near, &lines_of(near.context()));
    assert!(away(&buys) > 0 && away(&sells) > 0, "villages use the city");

    let far = crafts_in_villages_at(9);
    let (buys, sells) = stops(&far, &lines_of(far.context()));
    assert_eq!((away(&buys), away(&sells)), (0, 0));
}

#[test]
fn out_of_reach_a_good_sells_at_its_own_place_or_has_no_market() {
    let sim = crafts_in_villages_at(9);
    let lines = lines_of(sim.context());
    let nodes = sim.context().services.get::<NodeTable>();
    let (markets, facilities) = (
        sim.world().get::<MarketStore>(),
        sim.world().get::<FacilityTable>(),
    );
    let (mut own, mut none) = (0, 0);
    for f in 0..facilities.count() {
        let node = facilities.node[f];
        if nodes.level_of(node) != WorldLevel::Village {
            continue;
        }
        for k in lines.start[f]..lines.start[f + 1] {
            let here = markets.try_find_cell(node as usize, lines.good[k]);
            assert_eq!(lines.cell[k], here.map_or(-1, |c| c as i32));
            assert_eq!(lines.haul[k], 0);
            if here.is_some() {
                own += 1;
            } else {
                none += 1;
            }
        }
    }
    assert!(
        own > 0 && none > 0,
        "{own} lines at home, {none} without a market"
    );
}

#[test]
fn within_eight_weeks_only_the_own_nearest_market_is_free() {
    let sim = crafts_in_villages_at(8);
    let (buys, sells) = stops(&sim, &lines_of(sim.context()));
    let ctx = sim.context();
    let (nodes, roads) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<RoadDistances>(),
    );
    let markets = ctx.world.get::<MarketStore>();
    let mut free = 0;
    for stop in &buys {
        let nearest = std::iter::successors(Some(stop.node), |&n| Some(nodes.parent[n as usize]))
            .find(|&n| markets.try_find_cell(n as usize, stop.good).is_some());
        let turns = roads.turns(stop.node, stop.market);
        assert!(turns.is_some_and(|weeks| weeks <= 8));
        if stop.haul == 0 && stop.market != stop.node {
            assert_eq!(nearest, Some(stop.market));
            free += 1;
        }
    }
    assert!(free > 0, "a village buys at its city without haulage");
    assert!(away(&sells) > 0);
    for stop in &sells {
        assert_eq!(Some(stop.haul), roads.cost(stop.node, stop.market));
    }
}

#[test]
fn the_forecast_leaves_out_a_market_that_no_line_reaches() {
    let mut sim = crafts_in_villages_at(9);
    let lines = lines_of(sim.context());
    let bought: Vec<i64> = (0..lines.cell.len())
        .filter(|&k| lines.is_input[k] != 0)
        .map(|k| i64::from(lines.cell[k]))
        .collect();
    sim.context_mut().clock_mut().turn = 13;
    let mut forecast = DemandForecastSystem::default();
    forecast.execute(sim.context_mut()).unwrap();
    let fed = forecast.live_values().into_iter();
    let fed = fed.filter(|v| v.name.ends_with("fed_cells"));
    let fed: Vec<i64> = fed.flat_map(|v| v.values).collect();
    assert!(!fed.is_empty());
    assert!(fed.iter().all(|cell| bought.contains(cell)));
}

#[test]
fn a_world_with_villages_out_of_reach_runs_and_keeps_its_coins() {
    let mut sim = villages_at(9);
    for _ in 0..14 {
        sim.step().unwrap();
    }
    assert_conserved(&sim, "villages out of reach");
}

/// Per kept cell what the shelf counts on, and what the farms' lines bring there.
fn due_and_delivered(sim: &mut Simulation) -> (Vec<i64>, Vec<i64>) {
    let lines = lines_of(sim.context());
    let world = &mut sim.context_mut().world;
    *world.get_mut::<StandingCrops>() = StandingCrops::default();
    let mut delivered = vec![0; world.get::<MarketStore>().cell_count()];
    let (facilities, crops) = world.get2_mut::<FacilityTable, StandingCrops>();
    for f in 0..facilities.count() {
        facilities.owner[f] = OWNER_NPC;
        for k in (lines.start[f]..lines.start[f + 1]).filter(|&k| lines.is_input[k] == 0) {
            crops.grow(f, lines.good[k], 100, None);
            if let Ok(cell) = usize::try_from(lines.cell[k]) {
                delivered[cell] += 100;
            }
        }
        crops.begin(f, 0, 1000);
    }
    let ctx = sim.context();
    let shelves = KeptShelf::of(ctx, ctx.world.get(), ctx.turn());
    let kept = shelves.iter().zip(delivered);
    kept.filter_map(|(shelf, units)| Some((shelf.as_ref()?.due, units)))
        .unzip()
}

#[test]
fn a_kept_shelf_counts_only_the_harvest_its_lines_bring() {
    for weeks in [1, 9] {
        let (due, delivered) = due_and_delivered(&mut crafts_in_villages_at(weeks));
        assert!(delivered.iter().any(|&units| units > 0));
        assert_eq!(due, delivered, "villages {weeks} weeks away");
    }
}
