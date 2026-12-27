use super::*;
use crate::agents::{seeding::continent_money, GroupTable};
use crate::economy::HouseholdCash;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::{free_data_dir, written_roads_data_dir};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

pub(crate) fn fixture() -> Simulation {
    fixture_builder().build().unwrap()
}

pub(crate) fn seeded_fixture() -> Simulation {
    fixture_builder().build_seeded_fixture().unwrap()
}

/// `fixture` over the sample map with written land routes.
pub(crate) fn written_roads_fixture() -> Simulation {
    builder_of(written_roads_data_dir()).build().unwrap()
}

fn fixture_builder() -> SimulationBuilder {
    builder_of(free_data_dir())
}

fn builder_of(data: std::path::PathBuf) -> SimulationBuilder {
    let source = FileDataSource::new(data);
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
}

#[test]
fn accounts_cover_continent_money() {
    let sim = fixture();
    let ctx = sim.context();
    let world = &ctx.world;
    let nodes = ctx.services.get::<crate::world::NodeTable>();
    let mut totals = vec![0; nodes.continent_count() as usize];
    for (account, balance) in Account::balances(world) {
        totals[nodes.continent[account.node(world) as usize] as usize] += balance;
    }
    for (continent, total) in totals.into_iter().enumerate() {
        assert_eq!(total, continent_money(world, nodes, continent));
    }
}

fn payment(opening: i64, want: i64, expected: i64) {
    let mut sim = fixture();
    let world = &mut sim.context_mut().world;
    let node = Account::Households(0).node(world);
    let payer = Account::Households(node);
    let payee = Account::Group(0);
    world.get_mut::<HouseholdCash>().cash[node as usize] = opening;
    let group = world.get::<GroupTable>().cash[0];
    world.journal.clear();

    assert_eq!(
        transfer(world, payer, payee, want, TransferKind::Wage),
        expected
    );
    assert_eq!(
        world.get::<HouseholdCash>().cash[node as usize],
        opening - expected
    );
    assert_eq!(world.get::<GroupTable>().cash[0], group + expected);
    let records = world.journal.records();
    if expected == 0 {
        assert!(records.is_empty());
    } else {
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].payer, payer);
        assert_eq!(records[0].payee, payee);
        assert_eq!(records[0].amount, expected);
        assert_eq!(records[0].kind, TransferKind::Wage);
    }
}

#[test]
fn transfer_moves_and_records() {
    payment(100, 40, 40);
}

#[test]
fn partial_transfer_records_moved_amount() {
    payment(30, 50, 30);
}

#[test]
fn zero_transfer_records_nothing() {
    payment(0, 50, 0);
}
