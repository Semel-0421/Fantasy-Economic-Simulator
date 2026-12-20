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
        db.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize].recipe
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
