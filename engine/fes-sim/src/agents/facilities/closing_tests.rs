use super::*;
use crate::agents::cargo::merchant_holder;
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::{GroupTable, IncomeTaxState, RequestBoard};
use crate::economy::HouseholdCash;
use crate::stats::macro_accounts::lines::{boundary_line, BoundaryLine};
use crate::{Simulation, SimulationBuilder};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};

/// A world and an NPC facility with unsold goods that is free to close.
fn scene(storage_permille: i32) -> (Simulation, usize) {
    let source = FileDataSource::new(fes_core::testing::free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_storage_permille_per_week = storage_permille;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    for _ in 0..3 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let f = (0..ctx.world.get::<FacilityTable>().count())
        .find(|&f| {
            ctx.world.get::<FacilityTable>().group[f] >= 0
                && can_close(&ctx.world, nodes, f)
                && ctx
                    .world
                    .get::<MarketStore>()
                    .has_title(Account::Facility(f as i32))
        })
        .unwrap();
    (sim, f)
}

fn close(sim: &mut Simulation, f: usize) {
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let nodes = ctx.services.get::<NodeTable>();
    close_facility(&mut ctx.world, &mut ctx.events, nodes, turn, f);
}

fn is_free(sim: &Simulation, f: usize) -> bool {
    let ctx = sim.context();
    can_close(&ctx.world, ctx.services.get::<NodeTable>(), f)
}

#[test]
fn storage_fees_follow_the_goods_to_the_owner() {
    let (mut sim, f) = scene(100);
    let (row, heir) = (Account::Facility(f as i32), heir_of(sim.world(), f));
    let owed = |sim: &Simulation, payer| {
        let markets = sim.world().get::<MarketStore>();
        let claims = markets.storage_claims();
        claims.filter(|c| c.1 == payer).map(|c| c.3).sum::<i64>()
    };
    let (own, inherited) = (owed(&sim, row), owed(&sim, heir));
    assert!(own > 0);

    close(&mut sim, f);

    assert_eq!(owed(&sim, row), 0);
    assert_eq!(owed(&sim, heir), own + inherited);
}

#[test]
fn a_pledged_lot_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let (cell, lot) = markets.lots_owned_by(row, None).next().unwrap();
    assert!(markets.pledge(cell, row, lot.units, u64::MAX));
    assert!(!is_free(&sim, f));
}

#[test]
fn goods_in_its_own_warehouse_go_on_sale_for_the_owner() {
    let (mut sim, f) = scene(0);
    let (row, heir) = (Account::Facility(f as i32), heir_of(sim.world(), f));
    let world = &mut sim.context_mut().world;
    let cell = world
        .get::<MarketStore>()
        .lots_owned_by(row, None)
        .next()
        .unwrap()
        .0;
    let good = world.get::<MarketStore>().cell_good[cell];
    let holder = warehouse_holder(f as i32);
    world.get_mut::<CargoTable>().change(holder, good, 4);
    assert!(is_free(&sim, f));

    close(&mut sim, f);

    let world = sim.world();
    assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 0);
    let mut listed = world.get::<MarketStore>().lots_owned_by(heir, None);
    assert!(listed.any(|(_, lot)| lot.units == 4));
}

#[test]
fn the_books_see_one_payout_to_the_owner_and_no_loss() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().cash[f] = 500;
    let profit = |world: &WorldState| {
        let money =
            world.get::<FacilityTable>().cash[f] + world.get::<RequestBoard>().escrow_of(f as i32);
        world.get::<IncomeTaxState>().facility_profit(f, money)
    };
    let (before, since) = (profit(world), world.journal.records().len());

    close(&mut sim, f);

    let world = sim.world();
    assert_eq!(profit(world), before, "a payout is no loss of the tax year");
    let lines: Vec<_> = world.journal.records()[since..]
        .iter()
        .filter(|r| r.payer == row)
        .map(boundary_line)
        .collect();
    assert_eq!(lines, [Some(BoundaryLine::CompanyDividends)]);
}

#[test]
fn an_owners_payment_into_the_closing_is_no_profit() {
    let (mut sim, f) = scene(0);
    let world = &mut sim.context_mut().world;
    let group = world.get::<FacilityTable>().group[f] as usize;
    let escrow = world.get::<RequestBoard>().escrow_of(f as i32);
    world.get_mut::<FacilityTable>().cash[f] = -300 - escrow;
    world.get_mut::<GroupTable>().cash[group] = 300;
    let books = |world: &WorldState, money| world.get::<IncomeTaxState>().facility_profit(f, money);
    let before = books(world, -300);

    close(&mut sim, f);

    assert_eq!(books(sim.world(), 0), before);
}

#[test]
fn the_households_of_its_node_are_the_heirs_of_a_facility_of_nobody() {
    let (mut sim, f) = scene(0);
    let world = &mut sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[f] = -1;
    let escrow = world.get::<RequestBoard>().escrow_of(f as i32);
    world.get_mut::<FacilityTable>().cash[f] = 500 - escrow;
    let node = world.get::<FacilityTable>().node[f];
    let home = world.household_account_node(node) as usize;
    let before = world.get::<HouseholdCash>().cash.clone();

    close(&mut sim, f);

    let mut after = sim.world().get::<HouseholdCash>().cash.clone();
    after[home] -= 500;
    assert_eq!(after, before);
}

#[test]
fn an_owner_seated_on_another_continent_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    let (group, node) = (facilities.group[f] as usize, facilities.node[f] as usize);
    let abroad = (0..nodes.count())
        .find(|&n| nodes.continent[n] != nodes.continent[node])
        .unwrap();
    ctx.world.get_mut::<GroupTable>().node[group] = abroad as i32;
    assert!(!is_free(&sim, f));
}

fn debt(debtor: Account, creditor: Account, kind: DebtKind) -> Debt {
    Debt {
        debtor,
        creditor,
        currency: 0,
        kind,
        accrual_turn: 0,
        row: Some(0),
        outstanding: 5,
    }
}

#[test]
fn a_claim_that_outlives_its_agreement_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let row = Account::Facility(f as i32);
    let contracts = sim.context_mut().world.get_mut::<ContractTable>();
    let penalty = debt(Account::Group(0), row, DebtKind::Consignor);
    contracts
        .custody
        .add_claim(0, ClaimCause::AgencyPenalty, penalty);
    assert!(!is_free(&sim, f), "it would be paid to a closed row");

    let contracts = sim.context_mut().world.get_mut::<ContractTable>();
    contracts.custody.claims[0].paid = 5;
    assert!(is_free(&sim, f));
}

#[test]
fn an_unpaid_toll_holds_the_closing_back() {
    let (mut sim, f) = scene(0);
    let toll = debt(
        Account::Facility(f as i32),
        Account::BankReserve(0),
        DebtKind::Toll,
    );
    let contracts = sim.context_mut().world.get_mut::<ContractTable>();
    contracts.intermediation.debts.push(toll);
    assert!(!is_free(&sim, f));
}

#[test]
fn anothers_goods_in_its_warehouse_hold_the_closing_back() {
    let (mut sim, f) = scene(0);
    let (holder, good, guest) = (warehouse_holder(f as i32), 0, Account::Merchant(0));
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    let source = merchant_holder(1);
    cargo.change(source, good, 3);
    let lot = cargo.take_with_basis(source, good, 3)[0];
    cargo.add_titled_lot(holder, good, guest, None, lot);
    assert!(!is_free(&sim, f));

    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.take_for_owner(holder, good, guest, 3);
    assert!(is_free(&sim, f));
}

#[test]
fn an_emptied_warehouse_row_is_nothing_to_sell() {
    let (mut sim, f) = scene(0);
    let holder = warehouse_holder(f as i32);
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(holder, 0, 3);
    cargo.change(holder, 0, -3);
    assert_eq!(warehouse_goods(sim.world(), f), BTreeMap::new());
    assert!(is_free(&sim, f));
    close(&mut sim, f);
}
