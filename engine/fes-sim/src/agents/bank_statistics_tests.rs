use super::*;
use crate::agents::bond_desk::take_from_households;
use crate::agents::facilities::OWNER_BANK;
use crate::agents::shorts::{buy_back, short_bank};
use crate::agents::{PlayerShip, PurseState, ShortTable};
use crate::economy::HouseholdCash;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn fixture() -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.international_balance = false;
    db.config.npc_loan_max_reserve_share = Fx::from_permille(0);
    db.config.deposit_interest_per_year = Fx::from_permille(500);
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn ship_seizure_caps_float() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let turn = ctx.turn();
    let world = &mut ctx.world;
    let ship = world.get_mut::<PlayerShip>();
    ship.owned = true;
    ship.bought_continent = nation_continent(r, 0);
    world.get_mut::<PurseState>().float[0] = 3;
    let reserve = world.get::<BankState>().reserve[0];
    let loans = world.get_mut::<LoanTable>();
    loans.nation.push(0);
    loans.balance.push(7);
    loans.weekly_payment.push(1);
    loans.due.push(5);
    loans.overdue_weeks.push(0);
    world.journal.clear();

    Bank {
        world,
        events: &mut ctx.events,
        offers: &mut BondOffers::default(),
        r,
        turn,
        spent_loans: 0,
    }
    .seize(0);

    assert_eq!(world.get::<PurseState>().float[0], 0);
    assert_eq!(world.get::<BankState>().reserve[0], reserve + 3);
    assert_eq!(world.get::<LoanTable>().balance[0], 4);
    assert_eq!(world.get::<LoanTable>().due[0], 2);
    assert!(!world.get::<PlayerShip>().owned);
    let records = world.journal.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].payer, Account::Float(0));
    assert_eq!(records[0].payee, Account::BankReserve(0));
    assert_eq!(records[0].amount, 3);
    assert_eq!(records[0].kind, TransferKind::Seizure);
}

#[test]
fn deposit_interest_accrues_without_moving_cash() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let continent = nation_continent(
        Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        },
        0,
    );
    let week = ctx.turn();
    let reserve = ctx.world.get::<BankState>().reserve.clone();
    let coins = ctx.world.get::<PlayerState>().coins.clone();
    ctx.world.get_mut::<BankState>().player_deposit[0] = 5200;
    ctx.world.journal.clear();

    BankSystem.execute(ctx).unwrap();

    let bank = ctx.world.get::<BankState>();
    assert_eq!(bank.player_deposit[0], 5250);
    assert_eq!(bank.reserve, reserve);
    assert_eq!(ctx.world.get::<PlayerState>().coins, coins);
    assert!(ctx.world.journal.records().is_empty());
    assert_eq!(
        ctx.world.journal.accruals(),
        &[Accrual {
            week,
            payer: Account::BankReserve(0),
            payee: Account::Player(continent),
            amount: 50,
            kind: TransferKind::Interest,
        }]
    );
}

#[test]
fn underfunded_auction_refuses_atomically() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let turn = ctx.turn();
    let world = &mut ctx.world;
    world.get_mut::<HouseholdCash>().cash.fill(0);
    world.get_mut::<GroupTable>().cash.fill(0);
    let facilities = world.get_mut::<FacilityTable>();
    let f = facilities
        .node
        .iter()
        .position(|&node| r.banks.nation_of(r.nodes, node) == 0)
        .unwrap();
    facilities.owner[f] = OWNER_BANK;
    let auctions = world.get_mut::<AuctionTable>();
    auctions.facility.push(f as i32);
    auctions.nation.push(0);
    auctions.closes_turn.push(turn);
    auctions.reserve_price.push(5);
    auctions.player_bid.push(0);
    auctions.for_player_loan.push(1);
    world.journal.clear();
    let opening = world.hash();
    let pending = ctx.events.pending_len();

    Bank {
        world,
        events: &mut ctx.events,
        offers: &mut BondOffers::default(),
        r,
        turn,
        spent_loans: 0,
    }
    .close(0);

    assert_eq!(world.hash(), opening);
    assert_eq!(ctx.events.pending_len(), pending);
    assert!(world.journal.records().is_empty());
}

#[test]
fn subscription_charges_only_whole_units_to_a_cash_short_seller() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let world = &mut ctx.world;
    let node = world.get::<PurseState>().nation_nodes[0]
        .iter()
        .copied()
        .find(|&node| world.household_account_node(node) == node)
        .unwrap() as usize;
    let mut offers = BondOffers {
        turn: 0,
        houses: vec![0; world.get::<HouseholdCash>().cash.len()],
        nations: vec![13; world.get::<PurseState>().nation_count],
        ..BondOffers::default()
    };
    offers.houses[node] = 13;
    world.get_mut::<HouseholdCash>().cash[node] = 13;
    world.get_mut::<GroupTable>().cash[0] = -100;
    world.journal.clear();

    let paid = take_from_households(
        world,
        &mut offers,
        &ctx.services.database.config,
        0,
        0,
        (Account::Group(0), 20, 10),
        TransferKind::ShareIssue,
    );

    assert_eq!(paid, 10);
    assert_eq!(world.get::<HouseholdCash>().cash[node], 3);
    assert_eq!(world.get::<GroupTable>().cash[0], -90);
    assert_eq!(offers.houses[node], 3);
    assert_eq!(world.journal.records().len(), 1);
    assert_eq!(world.journal.records()[0].amount, 10);
}

#[test]
fn forced_short_cover_leaves_unfunded_shares_open() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let world = &mut ctx.world;
    let f = (0..world.get::<FacilityTable>().count() as i32)
        .find(|&f| short_bank(world, r, false, f) == 0)
        .unwrap();
    world.get_mut::<PlayerState>().coins.fill(0);
    world.get_mut::<BankState>().reserve[0] = 0;
    world.get_mut::<ShortTable>().add(false, f, 0, 2);
    world.journal.clear();

    assert_eq!(buy_back(world, r, false, f, 2, true), (0, 0));
    assert_eq!(world.get::<ShortTable>().held(false, f), 2);
    assert_eq!(world.get::<BankState>().reserve[0], 0);
    assert!(world.journal.records().is_empty());
}
