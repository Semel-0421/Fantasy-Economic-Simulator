//! What the demand forecast's plan of a cell lets an investor build.
use super::aid_tests::open_markets;
use super::cap_tests::with_investor;
use super::*;
use crate::agents::demand_forecast::DemandForecastSystem;
use crate::agents::production::{lines::output_cells, lines_of};
use crate::{Simulation, System};

#[test]
fn a_cell_whose_only_maker_closed_is_wanted_again() {
    let mut sim = crate::stats::journal_tests::fixture();
    let db = (*sim.context().services.database).clone();
    let lines = lines_of(sim.context());
    let facilities = sim.world().get::<FacilityTable>();
    let sells_at = |f: usize| output_cells(&lines, f).next().filter(|&cell| cell >= 0);
    let def_of = |f: usize| &db.facilities[facilities.def_index[f] as usize];
    let nodes = sim.context().services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    let (f, cell) = (0..facilities.count())
        .filter(|&f| facilities.level[f] > 0 && facilities.owner[f] == OWNER_NPC)
        .filter(|&f| (lines.start[f]..lines.start[f + 1]).all(|k| lines.cell[k] >= 0))
        .find_map(|f| {
            let cell = sells_at(f)?;
            let alone = (0..facilities.count()).all(|g| g == f || sells_at(g) != Some(cell));
            let good = db.recipes[def_of(f).recipe].outputs[0].good.0;
            let (_, asked) = find_nearest_market(nodes, markets, facilities.node[f], good)?;
            (alone && asked == cell as usize).then_some((f, asked))
        })
        .expect("the only maker of the cell an investor asks");
    let (node, def) = (facilities.node[f], def_of(f).clone());
    sim.context_mut().clock_mut().turn = 13;
    open_markets(&mut sim, node, &def, 4);
    let wanted = |sim: &mut Simulation| with_investor(sim, &db, |i| i.wanted(node, &def, Fx::ONE));
    assert!(wanted(&mut sim), "at the full plan");
    let world = &mut sim.context_mut().world;
    world.get_mut::<DemandForecast>().plan[cell] = db.config.forecast_min_plan.raw();
    assert!(!wanted(&mut sim), "at the minimum plan");

    sim.context_mut().world.get_mut::<FacilityTable>().level[f] = 0;
    DemandForecastSystem::default()
        .execute(sim.context_mut())
        .unwrap();
    assert!(wanted(&mut sim), "its maker is closed");
}
