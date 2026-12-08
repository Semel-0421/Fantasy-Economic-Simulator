use crate::agents::money_ledger::{group_payment_capacity, pay_from_group};
use crate::agents::{GroupTable, PlayerShip, PlayerState, PurseState};
use crate::commands::{licenses::SellShip, Command, CommandResult};
use crate::economy::HouseholdCash;
use crate::stats::{Account, TransferKind};
use crate::world::{NodePorts, NodeTable};
use crate::{Simulation, SimulationBuilder, WorldState};
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};
use std::collections::BTreeMap;

fn fixture() -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let db = GameDatabase::load(&source).unwrap();
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

fn balances(world: &WorldState) -> BTreeMap<Account, i128> {
    let mut balances = BTreeMap::new();
    for (account, amount) in Account::balances(world) {
        *balances.entry(account).or_default() += i128::from(amount);
    }
    balances
}

#[test]
fn seeded_opening_balances_reconcile_from_zero() {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    let map = MapDef::load(&source).unwrap();
    for seed in [1, 42, 623546] {
        let sim = SimulationBuilder::new(db.clone(), map.clone(), seed)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let mut opening = BTreeMap::new();
        reconcile(&mut opening, sim.world(), 0);
        assert!(opening.values().any(|&amount| amount > 0));
    }
}

#[test]
fn balances_match_journal_every_turn() {
    let mut sim = fixture();
    let mut opening = balances(sim.world());
    for _ in 0..104 {
        sim.context_mut().world.journal.clear();
        let closing_week = sim.ctx.clock().is_quarter_end();
        let mut reconciled = false;
        sim.pipeline
            .advance_observed(&mut sim.ctx, &mut |label, ctx| {
                // Cleanup is the default pipeline's final phase. The journal still contains
                // the week's transfers when its events have been dispatched.
                if label == "dispatch:Cleanup" {
                    reconcile(&mut opening, &ctx.world, ctx.turn());
                    reconciled = true;
                }
                Ok(())
            })
            .unwrap();
        assert!(reconciled, "week {} was not reconciled", sim.turn() - 1);
        if closing_week {
            assert!(sim.world().journal.records().is_empty());
        }
    }
}

fn reconcile(opening: &mut BTreeMap<Account, i128>, world: &WorldState, turn: i32) {
    let closing = balances(world);
    for record in world.journal.records() {
        assert!(record.amount > 0);
        if record.payer == Account::Genesis {
            assert!(matches!(
                record.kind,
                TransferKind::Seeding | TransferKind::Mint
            ));
        } else {
            *opening.entry(record.payer).or_default() -= i128::from(record.amount);
        }
        if record.payee == Account::Genesis {
            assert_eq!(record.kind, TransferKind::WriteOff);
        } else {
            *opening.entry(record.payee).or_default() += i128::from(record.amount);
        }
    }
    for account in opening.keys().chain(closing.keys()) {
        assert_eq!(
            opening.get(account).copied().unwrap_or(0),
            closing.get(account).copied().unwrap_or(0),
            "week {turn}, account {account:?}",
        );
    }
    *opening = closing;
}

#[test]
fn sell_ship_never_drives_households_negative() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let ports = ctx.services.get::<NodePorts>();
    let node = (0..nodes.count() as i32)
        .find(|&node| ports.contains(node))
        .unwrap();
    let household = Account::Households(node).node(&ctx.world);
    let continent = nodes.continent[node as usize];
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    let coins = player.coins[continent as usize];
    let ship = ctx.world.get_mut::<PlayerShip>();
    ship.owned = true;
    ship.docked_at = node;
    ctx.world.get_mut::<HouseholdCash>().cash[household as usize] = 0;
    assert!(matches!(SellShip.validate(ctx), CommandResult::Error(_)));
    assert!(ctx.world.get::<PlayerShip>().owned);
    assert_eq!(
        ctx.world.get::<PlayerState>().coins[continent as usize],
        coins
    );
    assert_eq!(ctx.world.get::<HouseholdCash>().cash[household as usize], 0);
}

#[test]
fn pay_from_group_caps_household_part() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let purses = ctx.world.get::<PurseState>();
    let node = purses
        .node_float
        .iter()
        .position(|&purse| purse as usize >= purses.nation_count)
        .unwrap() as i32;
    let household = Account::Households(node).node(&ctx.world) as usize;
    ctx.world.get_mut::<GroupTable>().cash[0] = 3;
    ctx.world.get_mut::<HouseholdCash>().cash[household] = 5;
    ctx.world.journal.clear();
    assert_eq!(group_payment_capacity(&ctx.world, 0, node), 8);
    let payee = Account::Group(1);
    let before = ctx.world.get::<GroupTable>().cash[1];
    let actual = pay_from_group(&mut ctx.world, 0, node, payee, 10, TransferKind::Claim);
    assert_eq!(actual, 8);
    assert_eq!(ctx.world.get::<HouseholdCash>().cash[household], 0);
    assert_eq!(ctx.world.get::<GroupTable>().cash[0], 0);
    assert_eq!(ctx.world.get::<GroupTable>().cash[1], before + 8);
    let records = ctx.world.journal.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        (records[0].payer, records[0].amount),
        (Account::Group(0), 3)
    );
    assert_eq!(
        (records[1].payer, records[1].amount),
        (Account::Households(household as i32), 5)
    );
}

#[test]
fn payment_records_the_absorbed_household_account() {
    let mut sim = fixture();
    let world = &mut sim.context_mut().world;
    let count = world.get::<HouseholdCash>().cash.len() as i32;
    let Some(node) = (0..count).find(|&node| world.household_account_node(node) != node) else {
        panic!("the fixture should contain an absorbed household");
    };
    let core = world.household_account_node(node);
    let opening = world.get::<HouseholdCash>().cash[core as usize];
    world.get_mut::<GroupTable>().cash[0] = 7;
    world.journal.clear();
    assert_eq!(
        super::transfer(
            world,
            Account::Group(0),
            Account::Households(node),
            7,
            TransferKind::Wage
        ),
        7,
    );
    assert_eq!(
        world.get::<HouseholdCash>().cash[core as usize],
        opening + 7
    );
    assert_eq!(world.journal.records()[0].payee, Account::Households(core));
}
