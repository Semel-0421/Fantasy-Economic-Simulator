//! What a change leaves in the books, and a workshop that is about to close.
use super::*;
use crate::agents::{FacilityTable, GroupTable};
use crate::seasons::crops::{Closing, StandingCrops};
use crate::testing::eras::{finish, four_eras};
use crate::Simulation;

/// A toolsmith, which needs no machines, where its second method is open.
fn toolsmith() -> (Simulation, usize) {
    let mut sim = four_eras();
    let db = sim.context().services.database.clone();
    let world = &mut sim.context_mut().world;
    let nations = world.get::<crate::agents::PurseState>().nation_nodes.len();
    let techs = db.techs().iter().enumerate();
    for (tech, _) in techs.filter(|(_, tech)| tech.era == 2) {
        (0..nations as i32).for_each(|nation| finish(world, nation, tech as u8));
    }
    let table = world.get::<FacilityTable>();
    let smith = |&f: &usize| {
        db.facilities[table.def_index[f] as usize].key == "toolsmith" && table.level[f] > 0
    };
    let f = (0..table.count()).find(smith).expect("a toolsmith");
    (sim, f)
}

fn quote(sim: &Simulation, f: usize) -> Result<MethodChange, NoChange> {
    let ctx = sim.context();
    MethodChange::quote(&ctx.world, &ctx.services, f, 2)
}

#[test]
fn a_change_adds_to_the_cost_of_the_building() {
    let (mut sim, f) = toolsmith();
    let change = quote(&sim, f).expect("a change");
    let turn = sim.turn();
    let world = &mut sim.context_mut().world;
    world.facility_basis.found(f, turn, 1_000);
    let group = world.get::<FacilityTable>().group[f];
    world.get_mut::<GroupTable>().cash[group as usize] = change.total();
    let paid = change.carry_out(&mut EraCtx::of(sim.context_mut()), Account::Group(group));
    assert_eq!(paid, change.works);
    let basis = &sim.context().world.facility_basis;
    assert_eq!(basis.value(f, turn, 20), Some(1_000 + paid));
}

#[test]
fn a_workshop_that_closes_takes_up_nothing() {
    let (mut sim, f) = toolsmith();
    assert!(quote(&sim, f).is_ok());
    let crops = sim.context_mut().world.get_mut::<StandingCrops>();
    crops.set_closing(f, Closing::AtYearEnd);
    assert_eq!(quote(&sim, f), Err(NoChange::Busy));
}
