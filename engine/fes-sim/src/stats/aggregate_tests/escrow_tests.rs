use super::{set_facility_group, transfer, Account, FacilityTable, GroupTable, NodeTable};
use crate::agents::intermediation::partnership::rig::{without_house_coins, without_members};
use crate::agents::requests::{request_id, settle, NewRequest, Poster, Request};
use crate::agents::{AgentTable, NobleState, RequestBoard};
use crate::clock::WEEKS_PER_QUARTER;
use crate::stats::aggregate::{current_quarter, Scope};
use crate::stats::TransferKind::{Deposit, Fee, Purchase, Tax, Wage, Withdraw};
use crate::stats::{transfer_to_buffer, Record, Sector};
use crate::SimClock;
use fes_core::GoodId;
use std::collections::BTreeMap;

fn assert_escrow_quarter(
    stats: &crate::stats::aggregate::QuarterStats,
    world: &crate::world::WorldState,
    node: i32,
    continent: i32,
) {
    let old = &stats.by_group[0].by_node[&node];
    assert_eq!(
        old.cash_paid,
        BTreeMap::from([(Purchase, 17), (Fee, 6), (Wage, 3), (Tax, 2), (Deposit, 2)])
    );
    assert_eq!(
        old.cash_received,
        BTreeMap::from([(Purchase, 9), (Withdraw, 2)])
    );
    let new = &stats.by_group[1].by_node[&node];
    assert!(new.cash_paid.is_empty());
    assert_eq!(new.cash_received, BTreeMap::from([(Purchase, 17)]));
    assert_eq!(stats.by_group[2].by_node[&node].cash_received[&Fee], 6);
    assert_eq!(world.get::<FacilityTable>().cash[0], 90);
    assert_eq!(world.get::<AgentTable>().cash[0], 2);
    let sector_cash = &stats.by_scope[&Scope::Continent(continent)].cash;
    assert_eq!(sector_cash[&(Sector::S11, Sector::S11, Deposit)], 152);
    assert_eq!(sector_cash[&(Sector::S11, Sector::S11, Withdraw)], 42);
}

fn fund_request(
    world: &mut crate::world::WorldState,
    (node, good, closing_turn): (i32, i32, i32),
    (poster, payer): (Poster, Account),
    (quantity, reward): (i64, i64),
) -> (usize, Account) {
    let request = Request::new(NewRequest {
        poster,
        node,
        good,
        min_grade: GoodId(good).grade(),
        quantity,
        reward,
        posted: closing_turn,
        deadline: closing_turn + 2,
    });
    let escrow = Account::RequestEscrow(request_id(poster, good));
    let board = world.get_mut::<RequestBoard>();
    let row = board.push(Request {
        escrow: 0,
        ..request
    });
    assert_eq!(
        transfer(world, payer, escrow, request.escrow, Deposit),
        request.escrow
    );
    (row, escrow)
}

#[test]
fn facility_request_escrow_folds_at_transaction_ownership() {
    let mut sim = without_house_coins(without_members(crate::stats::journal_tests::fixture()));
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let closing_turn = WEEKS_PER_QUARTER - 1;
    world.get_mut::<SimClock>().turn = closing_turn;
    let node = world.get::<FacilityTable>().node[0];
    let continent = ctx.services.get::<NodeTable>().continent[node as usize];
    let facility = Account::Facility(0);
    let old_group = Account::Group(0);
    let new_group = Account::Group(1);
    let merchant = Account::Merchant(0);
    let noble = Account::Noble(node);
    let households = Account::Households(world.household_account_node(node));
    let good = 0;
    for seat in &mut world.get_mut::<GroupTable>().node[..3] {
        *seat = node;
    }
    let agents = world.get_mut::<AgentTable>();
    agents.home[0] = node;
    agents.group[0] = 0;
    agents.cash[0] = 2;
    world.get_mut::<FacilityTable>().cash[0] = 200;
    world.get_mut::<NobleState>().cash[node as usize] = 9;
    set_facility_group(world, 0, 0);
    world.journal.clear();

    let fund = |world: &mut crate::world::WorldState, poster, payer, quantity, reward| {
        fund_request(
            world,
            (node, good, closing_turn),
            (poster, payer),
            (quantity, reward),
        )
    };
    let (row, escrow) = fund(world, Poster::Facility(0), facility, 5, 20);
    assert_eq!(world.get_mut::<RequestBoard>().deliver(row, 3), 60);
    for (payee, amount, kind) in [
        (old_group, 32, Purchase),
        (new_group, 17, Purchase),
        (Account::Group(2), 6, Fee),
        (households, 3, Wage),
        (noble, 2, Tax),
    ] {
        settle::pay_detached(world, escrow, payee, amount, kind);
    }
    settle::withdraw_facility(world, &mut ctx.events, closing_turn, 0);
    set_facility_group(world, 0, 1);
    let (row, _) = fund(world, Poster::Facility(0), facility, 1, 50);
    let amount = world.get_mut::<RequestBoard>().deliver(row, 1);
    settle::pay_detached(world, escrow, new_group, amount, Purchase);

    let (row, town_escrow) = fund(world, Poster::Town(node), noble, 1, 9);
    let amount = world.get_mut::<RequestBoard>().deliver(row, 1);
    settle::pay_detached(world, town_escrow, old_group, amount, Purchase);
    let pending = Account::request_pending(node);
    let mut bond = 0;
    transfer_to_buffer(
        world,
        Record {
            payer: merchant,
            payee: pending,
            amount: 2,
            kind: Deposit,
            turn: closing_turn,
        },
        &mut bond,
    );
    settle::pay_detached(world, pending, merchant, bond, Withdraw);

    let raw = world.journal.records().to_vec();
    let stats = current_quarter(world, ctx.services.get::<NodeTable>());
    assert_escrow_quarter(&stats, world, node, continent);

    crate::pipeline::finish_turn(ctx).unwrap();
    let world = sim.world();
    let period = world
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(period.journal.records(), raw);
    assert_eq!(world.stats_history.quarters.back(), Some(&stats));
}
