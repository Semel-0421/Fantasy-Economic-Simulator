use crate::common;

use fes_core::testing::free_data_dir;
use fes_core::{Fx, GoodId, QualityGrade, WorldLevel};
use fes_data::defs::RecipeLine;
use fes_data::FileDataSource;
use fes_sim::agents::demand_forecast::DemandForecastSystem;
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::production::lines::{find_nearest_market, Lines};
use fes_sim::agents::production::lines_of;
use fes_sim::agents::{DemandForecast, FacilityTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder, System};
use std::sync::Arc;

fn build() -> Simulation {
    SimulationBuilder::from_data(&FileDataSource::new(free_data_dir()), 1)
        .unwrap()
        .build()
        .unwrap()
}

fn village_maker(sim: &Simulation, lines: &Lines) -> (usize, usize) {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = sim.world().get::<FacilityTable>();
    let markets = sim.world().get::<MarketStore>();
    (0..facilities.count())
        .filter(|&f| facilities.owner[f] != OWNER_PLAYER)
        .find_map(|f| {
            let node = facilities.node[f];
            if nodes.level_of(node) != WorldLevel::Village {
                return None;
            }
            (lines.start[f]..lines.start[f + 1])
                .find(|&k| {
                    lines.is_input[k] == 0
                        && lines.cell[k] >= 0
                        && markets
                            .try_find_cell(nodes.parent[node as usize] as usize, lines.good[k])
                            == Some(lines.cell[k] as usize)
                })
                .map(|k| (f, k))
        })
        .expect("a village maker selling at its parent city")
}

fn step_quarter(sim: &mut Simulation) {
    for _ in 0..13 {
        sim.step().unwrap();
    }
}

#[test]
fn village_raw_makers_are_planned_at_the_town_they_sell_to() {
    let mut sim = build();
    let lines = lines_of(sim.context());
    let (facility, k) = village_maker(&sim, &lines);
    let cell = lines.cell[k] as usize;
    let minimum = sim
        .context()
        .services
        .database
        .config
        .forecast_min_plan
        .raw();
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, Account::Facility(facility as i32), 1_000_000));
    step_quarter(&mut sim);
    assert_eq!(sim.world().get::<DemandForecast>().plan[cell], minimum);
}

#[test]
fn player_facilities_are_not_planned() {
    let mut sim = build();
    let lines = lines_of(sim.context());
    let f = (0..sim.world().get::<FacilityTable>().count())
        .find(|&f| {
            let outputs: Vec<_> = (lines.start[f]..lines.start[f + 1])
                .filter(|&k| lines.is_input[k] == 0 && lines.cell[k] >= 0)
                .collect();
            !outputs.is_empty()
                && outputs.iter().all(|&k| {
                    (0..lines.cell.len())
                        .filter(|&j| lines.is_input[j] == 0 && lines.cell[j] == lines.cell[k])
                        .count()
                        == 1
                })
        })
        .expect("a maker with no other producer at its output cells");
    let cells: Vec<_> = (lines.start[f]..lines.start[f + 1])
        .filter(|&k| lines.is_input[k] == 0 && lines.cell[k] >= 0)
        .map(|k| lines.cell[k] as usize)
        .collect();
    sim.context_mut().world.get_mut::<FacilityTable>().owner[f] = OWNER_PLAYER;
    for &cell in &cells {
        common::set_market_offer(&mut sim, cell, 1_000_000);
        sim.context_mut().world.get_mut::<DemandForecast>().plan[cell] = Fx::ONE_RAW;
    }
    step_quarter(&mut sim);
    for cell in cells {
        assert_eq!(sim.world().get::<DemandForecast>().plan[cell], Fx::ONE_RAW);
    }
}

#[test]
fn facility_without_output_market_is_skipped() {
    let mut sim = build();
    // Remove every market's carried range, preserving valid good ids and state vector shapes.
    sim.context_mut()
        .world
        .get_mut::<MarketStore>()
        .market_cell_count
        .fill(0);
    let lines = lines_of(sim.context());
    assert!(!lines.cell.is_empty());
    assert!(lines.cell.iter().all(|&c| c == -1));
    sim.context_mut()
        .world
        .get_mut::<DemandForecast>()
        .plan
        .fill(Fx::ONE_RAW);
    sim.context_mut().clock_mut().turn = 13;
    DemandForecastSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    assert!(sim
        .world()
        .get::<DemandForecast>()
        .plan
        .iter()
        .all(|&p| p == Fx::ONE_RAW));
}

#[test]
fn each_output_line_keeps_its_production_cell() {
    let mut sim = build();
    let lines = lines_of(sim.context());
    let (f, k) = village_maker(&sim, &lines);
    let ri = {
        let db = &sim.context().services.database;
        let def = sim.world().get::<FacilityTable>().def_index[f] as usize;
        db.facilities[def].method(db.era()).recipe
    };
    let good = sim
        .context()
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid)
        .unwrap();
    let first = GoodId(lines.good[k]);
    Arc::make_mut(&mut sim.context_mut().services.database).recipes[ri].outputs = vec![
        RecipeLine {
            good: first,
            quantity: 1,
        },
        RecipeLine { good, quantity: 1 },
    ];
    let lines = lines_of(sim.context());
    let outputs: Vec<_> = (lines.start[f]..lines.start[f + 1])
        .filter(|&j| lines.is_input[j] == 0)
        .map(|j| lines.cell[j])
        .collect();
    let node = sim.world().get::<FacilityTable>().node[f];
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(outputs.len(), 2);
    assert_eq!(
        outputs[1],
        markets.try_find_cell(node as usize, good.0).unwrap() as i32
    );
    assert_ne!(
        outputs[0],
        find_nearest_market(
            sim.context().services.get::<NodeTable>(),
            markets,
            node,
            first.0
        )
        .unwrap()
        .1 as i32
    );
    // Only the second output is scarce: its local demand must raise the maker's plan.
    for &cell in &outputs {
        common::set_market_offer(&mut sim, cell as usize, 1_000_000);
    }
    sim.context_mut().clock_mut().turn = 13;
    DemandForecastSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    let cell = outputs[0] as usize;
    let low = sim.world().get::<DemandForecast>().plan[cell];
    common::set_market_offer(&mut sim, outputs[1] as usize, 0);
    DemandForecastSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    assert!(
        sim.world().get::<DemandForecast>().plan[cell] > low,
        "local second output affects the town-keyed maker"
    );
}

fn first_output(lines: &Lines, f: usize) -> Option<i32> {
    (lines.start[f]..lines.start[f + 1])
        .find(|&k| lines.is_input[k] == 0)
        .map(|k| lines.cell[k])
}

/// Facility `a` (with inputs) and its neighbour `b`, rebuilt on a copy of `a`'s recipe without
/// inputs at `a`'s node; every other facility is the player's. Returns `(a, recipe a, recipe b)`.
fn share_a_cell(sim: &mut Simulation, input_maker_first: bool) -> (usize, usize, usize) {
    let lines = lines_of(sim.context());
    let db = sim.context().services.database.clone();
    let facilities = sim.world().get::<FacilityTable>();
    let count = facilities.count();
    let recipe_of = |f: usize| {
        db.facilities[facilities.def_index[f] as usize]
            .method(db.era())
            .recipe
    };
    let a = (1..count - 1)
        .find(|&f| {
            facilities.owner[f] != OWNER_PLAYER
                && !db.recipes[recipe_of(f)].inputs.is_empty()
                && first_output(&lines, f).is_some_and(|c| c >= 0)
        })
        .expect("a maker with inputs and an output market");
    let b = if input_maker_first { a + 1 } else { a - 1 };
    let (ra, def_a, node, level) = (
        recipe_of(a),
        facilities.def_index[a] as usize,
        facilities.node[a],
        facilities.level[a],
    );
    let owner = facilities.owner[a];
    // A second recipe making the same outputs from nothing, on its own facility kind.
    let database = Arc::make_mut(&mut sim.context_mut().services.database);
    database.config.forecast_primary = true;
    let mut recipe = database.recipes[ra].clone();
    recipe.inputs.clear();
    recipe.aids.clear();
    recipe.index = database.recipes.len() as i32;
    let rb = database.recipes.len();
    database.recipes.push(recipe);
    let mut def = database.facilities[def_a].clone();
    def.methods[0].recipe = rb;
    def.index = database.facilities.len() as i32;
    let def_b = database.facilities.len() as i32;
    database.facilities.push(def);
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    for f in 0..count {
        if f != a && f != b {
            table.owner[f] = OWNER_PLAYER;
        }
    }
    table.def_index[b] = def_b;
    table.node[b] = node;
    table.owner[b] = owner;
    table.level[b] = level;
    let lines = lines_of(sim.context());
    assert_eq!(
        first_output(&lines, b),
        first_output(&lines, a),
        "both makers sell their first output at one cell"
    );
    (a, ra, rb)
}

/// Two makers with different recipes sell their first output at one cell: each recipe's inputs
/// enter the forecast weighted by its own runs, whichever facility comes first.
fn makers_sharing_a_cell(input_maker_first: bool) {
    let mut sim = build();
    let (a, ra, rb) = share_a_cell(&mut sim, input_maker_first);
    let cell = first_output(&lines_of(sim.context()), a).unwrap();
    let node = sim.world().get::<FacilityTable>().node[a];
    sim.context_mut().clock_mut().turn = 13;
    let mut system = DemandForecastSystem::default();
    system.execute(sim.context_mut()).unwrap();
    let values = system.live_values();
    let value = |name: &str| &values.iter().find(|v| v.name == name).unwrap().values;
    let makers: Vec<_> = value("DemandForecastSystem.makers")
        .chunks(5)
        .filter(|m| m[0] == i64::from(cell))
        .map(|m| (m[1] as usize, m[2], m[4]))
        .collect();
    let recipes: Vec<_> = makers.iter().map(|m| m.0).collect();
    let mut sorted = recipes.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, [ra, rb], "one maker per recipe at the cell");
    let (_, runs_a, plan_a) = makers.iter().find(|m| m.0 == ra).copied().unwrap();
    let (_, runs_b, _) = makers.iter().find(|m| m.0 == rb).copied().unwrap();
    assert_eq!(
        runs_a, runs_b,
        "the same level runs the same; none borrowed"
    );
    // Only maker a has inputs and no other maker is listed, so its inputs are the whole industry.
    let planned = (Fx::from_raw(plan_a) * Fx::from_raw(runs_a)).raw();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    let mut expected = std::collections::BTreeMap::<usize, i64>::new();
    let recipe = &ctx.services.database.recipes[ra];
    for line in recipe.inputs.iter().chain(&recipe.aids) {
        if let Some((_, c)) = find_nearest_market(nodes, markets, node, line.good.0) {
            *expected.entry(c).or_default() += Fx::mul_int_raw(i64::from(line.quantity), planned);
        }
    }
    assert!(expected.values().any(|&v| v > 0), "the inputs are wanted");
    let industry = value("DemandForecastSystem.industry");
    for (&c, &units) in &expected {
        assert_eq!(industry[c], units, "input cell {c}");
    }
}

#[test]
fn a_second_recipe_at_a_cell_brings_its_own_inputs() {
    makers_sharing_a_cell(true);
}

#[test]
fn a_first_recipe_without_inputs_does_not_hide_the_next_ones() {
    makers_sharing_a_cell(false);
}

/// A closed facility keeps its row: it makes nothing, so it is no maker of its cell.
#[test]
fn a_closed_facility_does_not_plan_its_cell() {
    let mut sim = build();
    let (living, ..) = share_a_cell(&mut sim, true);
    let cell = first_output(&lines_of(sim.context()), living).unwrap() as usize;
    sim.context_mut().world.get_mut::<FacilityTable>().level[living + 1] = 0;
    sim.context_mut().clock_mut().turn = 13;
    let mut system = DemandForecastSystem::default();
    system.execute(sim.context_mut()).unwrap();
    let values = system.live_values();
    let makers = values
        .iter()
        .find(|v| v.name == "DemandForecastSystem.makers");
    let plans: Vec<_> = makers.unwrap().values.chunks(5).map(|m| m[4]).collect();
    let minimum = sim.context().services.database.config.forecast_min_plan;
    assert!(plans[0] > minimum.raw(), "the living maker has buyers");
    assert_eq!(plans.len(), 1, "one maker is left");
    assert_eq!(sim.world().get::<DemandForecast>().plan[cell], plans[0]);
}

/// The forecast's stock counts a noble's lot, which the request fill buys (Plan 4m Task 3A).
#[test]
fn forecast_stock_counts_a_nobles_lot() {
    use fes_sim::agents::NobleState;
    use fes_sim::economy::markets::consign_sovereign;
    use fes_sim::SimClock;
    let mut sim = build();
    let cell = 0;
    let price = sim.world().get::<MarketStore>().price[cell];
    let houses = sim.world().get::<NobleState>().cash.len() as i32;
    assert!((0..houses).any(|id| consign_sovereign(
        sim.context_mut(),
        cell,
        Account::Noble(id),
        500,
        price
    )));
    let ctx = sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = 13;
    DemandForecastSystem::default().execute(ctx).unwrap();
    let closed = i64::from(sim.world().get::<MarketStore>().owned_units(cell));
    assert_eq!(
        sim.world().get::<DemandForecast>().stock_at_start[cell],
        closed + 500
    );
}
