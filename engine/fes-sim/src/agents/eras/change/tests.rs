//! What a change leaves in the books, and a workshop that is about to close.
use super::*;
use crate::agents::{FacilityTable, GroupTable};
use crate::seasons::crops::{Closing, StandingCrops};
use crate::testing::eras::toolsmith;
use crate::Simulation;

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

/// The coins of a workshop that pays for itself are in its building: they are no loss of its year.
#[test]
fn a_workshop_that_pays_keeps_its_profit() {
    let profit = |pays: bool| {
        let (mut sim, f) = toolsmith();
        let change = quote(&sim, f).expect("a change");
        let world = &mut sim.context_mut().world;
        let table = world.get_mut::<FacilityTable>();
        let group = table.group[f];
        table.cash[f] = change.total() + 700;
        world.get_mut::<GroupTable>().cash[group as usize] = change.total();
        let books = world.get_mut::<IncomeTaxState>();
        books.facility_start = vec![change.total(); f + 1];
        books.facility_dividends = vec![30; f + 1];
        let row = Account::Facility(f as i32);
        let payer = if pays { row } else { Account::Group(group) };
        change.carry_out(&mut EraCtx::of(sim.context_mut()), payer);
        let world = sim.world();
        let (cash, books) = (
            world.get::<FacilityTable>().cash[f],
            world.get::<IncomeTaxState>(),
        );
        let start = books.facility_start[f] - change.total();
        (books.facility_profit(f, cash), start, change.total())
    };
    let (own, start, paid) = profit(true);
    assert_eq!((own, start), (730, -paid));
    let (own, start, _) = profit(false);
    assert_eq!(
        (own, start),
        (730, 0),
        "a group's coins are not in its books"
    );
}

#[test]
fn a_workshop_that_closes_takes_up_nothing() {
    let (mut sim, f) = toolsmith();
    assert!(quote(&sim, f).is_ok());
    for closing in [Closing::AtYearEnd, Closing::WhenFree] {
        sim.context_mut()
            .world
            .get_mut::<StandingCrops>()
            .set_closing(f, closing);
        assert_eq!(quote(&sim, f), Err(NoChange::Busy));
    }
}
