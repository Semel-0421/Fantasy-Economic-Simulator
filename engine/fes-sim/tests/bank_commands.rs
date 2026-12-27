//! The command cases of C# `BankTests`: deposits, purchases from the deposit, exchange, loans,
//! the auction guard and the bank state surviving save and load. Merchants are idle, as in C#.
use crate::common;

use common::banks::{assert_full_reserve, found_player_company};
use common::sample_with_config;
use fes_core::Fx;
use fes_sim::agents::asset_prices::{facility_value, Refs};
use fes_sim::agents::balance_sheet::{collateral_value, credit_limit};
use fes_sim::agents::facilities::{FacilityTable, OWNER_BANK, OWNER_PLAYER};
use fes_sim::agents::{AuctionTable, BankState, LoanTable, MerchantSystem, PlayerState};
use fes_sim::commands::bank::{BankTransfer, Exchange, RepayLoan, TakeLoan};
use fes_sim::commands::bonds::SellBond;
use fes_sim::commands::trade::BuyGoods;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{
    Command, CommandResult, SimContext, SimEventRecord, Simulation, SimulationBuilder, TurnReport,
};
use std::sync::{Arc, Mutex};

const CITY: &str = "aur_n1_r1_c1";
const VILLAGE: &str = "aur_n1_r1_c1_v1";

const QUIET: &str = "key,value\nroad.upkeep,0\nbank.npc_max_reserve_share_permille,0\nfinance.event_chance_permille,0\npolicy.npc_lobby_share_permille,0\nbank.state_spending_permille,0\nfacility.dividend_permille,0\nstate.defense_permille,0\nstate.project_share_permille,0\nnoble.royal_share_permille,0\nnoble.city_share_permille,0\nnoble.village_share_permille,0\nhouseholds.luxury_tax_permille,0\nmarket.credit_share_permille,0\nmarket.momentum_permille,0\n";

fn quiet(seed: u64) -> Simulation {
    let source = sample_with_config(QUIET);
    SimulationBuilder::from_data(&source, seed)
        .expect("builder")
        .replace_system(Box::new(MerchantSystem::idle()))
        .build()
        .expect("build")
}

fn node(sim: &Simulation, key: &str) -> i32 {
    sim.context()
        .services
        .get::<NodeTable>()
        .try_find(key)
        .expect(key)
        .0
}

fn continent_of(sim: &Simulation, n: i32) -> usize {
    sim.context().services.get::<NodeTable>().continent[n as usize] as usize
}

fn nation_of(sim: &Simulation, key: &str) -> usize {
    let ctx = sim.context();
    ctx.services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node(sim, key)) as usize
}

fn place_at(sim: &mut Simulation, key: &str, coins: i64) {
    let at = node(sim, key);
    let continent = continent_of(sim, at);
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.coins.fill(0);
    player.node = at;
    player.coins[continent] = coins;
}

fn local_coins(sim: &Simulation) -> i64 {
    let p = sim.world().get::<PlayerState>();
    p.coins[continent_of(sim, p.node)]
}

fn deposit_of(sim: &Simulation, nation: usize) -> i64 {
    sim.world().get::<BankState>().player_deposit[nation]
}

fn named(report: &TurnReport, name: &str) -> usize {
    report.events.iter().filter(|e| e.name() == name).count()
}

fn rejected(report: &TurnReport) -> usize {
    named(report, "CommandRejected")
}

fn turn(sim: &mut Simulation, cmds: Vec<Box<dyn Command>>) -> TurnReport {
    for c in cmds {
        sim.queue(c);
    }
    sim.step().expect("step")
}

#[derive(Debug)]
struct ObserveReserve {
    nation: usize,
    observations: Arc<Mutex<Vec<i64>>>,
}

impl Command for ObserveReserve {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let reserve = ctx.world.get::<BankState>().reserve[self.nation];
        self.observations.lock().unwrap().push(reserve);
    }
}

fn turn_with_reserve_delta(
    sim: &mut Simulation,
    nation: usize,
    mut cmds: Vec<Box<dyn Command>>,
) -> (TurnReport, i64) {
    let observations = Arc::new(Mutex::new(Vec::new()));
    let observe = || {
        Box::new(ObserveReserve {
            nation,
            observations: observations.clone(),
        })
    };
    cmds.insert(0, observe());
    cmds.push(observe());
    let report = turn(sim, cmds);
    let observations = observations.lock().unwrap();
    let [before, after] = observations.as_slice() else {
        panic!("expected bank reserve observations before and after commands");
    };
    (report, after - before)
}

fn own_city_facility(sim: &mut Simulation) -> usize {
    let city = node(sim, CITY);
    let t = sim.context_mut().world.get_mut::<FacilityTable>();
    let f = (0..t.count())
        .find(|&i| t.node[i] == city)
        .expect("facility");
    t.owner[f] = OWNER_PLAYER;
    f
}

#[test]
fn deposits_are_made_at_branches_into_custody() {
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 200_000);
    found_player_company(&mut sim);
    let nation = nation_of(&sim, CITY);
    let (report, reserve_delta) = turn_with_reserve_delta(
        &mut sim,
        nation,
        vec![
            Box::new(BankTransfer { amount: 100_000 }),
            Box::new(BankTransfer { amount: -200_000 }), // more than the account holds
        ],
    );
    assert_eq!(1, rejected(&report));
    assert_eq!(100_000, local_coins(&sim));
    assert_eq!(100_000, deposit_of(&sim, nation));
    assert_full_reserve(&sim, "after the deposit");
    assert_eq!(reserve_delta, 0, "the state's own coins stay");

    turn(&mut sim, vec![Box::new(BankTransfer { amount: -40_000 })]);
    assert_eq!(140_000, local_coins(&sim));

    place_at(&mut sim, VILLAGE, 100);
    let report = turn(&mut sim, vec![Box::new(BankTransfer { amount: 50 })]);
    assert_eq!(1, rejected(&report), "villages have no branch");
}

#[test]
fn purchases_at_a_branch_can_be_paid_from_the_deposit() {
    let mut sim = quiet(42);
    for _ in 0..3 {
        sim.step().expect("step");
    }
    place_at(&mut sim, CITY, 500_000);
    found_player_company(&mut sim);
    let nation = nation_of(&sim, CITY);
    turn(&mut sim, vec![Box::new(BankTransfer { amount: 500_000 })]);
    let city = node(&sim, CITY) as usize;
    let (good, cell) = {
        let markets = sim.world().get::<MarketStore>();
        let cell = markets.market_cell_start[city] as usize;
        (markets.cell_good[cell], cell)
    };
    let seller = sim
        .context_mut()
        .world
        .get_mut::<fes_sim::agents::GroupTable>()
        .add_wholesaler(city as i32);
    assert!(sim
        .context_mut()
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, fes_sim::stats::Account::Group(seller), 100));
    let deposit = deposit_of(&sim, nation);
    let report = turn(
        &mut sim,
        vec![Box::new(BuyGoods {
            good,
            quantity: 2,
            pay_from_deposit: true,
        })],
    );
    let trades: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::GoodsTraded(t) => Some(*t),
            _ => None,
        })
        .collect();
    assert_eq!(1, trades.len());
    assert_eq!(2, trades[0].filled);
    assert_eq!(0, local_coins(&sim));
    let left = deposit - 2 * i64::from(trades[0].price);
    assert_eq!(left, deposit_of(&sim, nation));
}

#[test]
fn exchange_happens_at_the_international_bank_with_a_fee() {
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 10_000);
    let home = continent_of(&sim, node(&sim, CITY));
    let away = 1 - home;
    let gross = sim
        .world()
        .get::<CurrencyState>()
        .convert(1_000, home, away);
    let fee = sim
        .context()
        .services
        .database
        .config
        .exchange_fee
        .mul_int(gross);
    let exchange = |amount| {
        Box::new(Exchange {
            from_continent: home as i32,
            to_continent: away as i32,
            amount,
        }) as Box<dyn Command>
    };
    let report = turn(&mut sim, vec![exchange(1_000)]);
    let done: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::CoinsExchanged(c) => Some(*c),
            _ => None,
        })
        .collect();
    assert_eq!(1, done.len());
    assert_eq!(gross - fee, done[0].received);
    let player = sim.world().get::<PlayerState>();
    assert_eq!(9_000, player.coins[home]);
    assert_eq!(gross - fee, player.coins[away]);

    place_at(&mut sim, "aur_n1_r1_c2", 1_000); // a branch, but not the international bank
    let report = turn(&mut sim, vec![exchange(100)]);
    assert_eq!(1, rejected(&report));
}

/// The player's collateral value and credit limit on the continent where the player stands.
fn limits(sim: &Simulation) -> (i64, i64) {
    let ctx = sim.context();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let c = r.nodes.continent[ctx.world.get::<PlayerState>().node as usize];
    (
        collateral_value(&ctx.world, r, c),
        credit_limit(&ctx.world, r, c),
    )
}

/// C1b: what the week's debt service needs is paid before the state lends (rule A5).
#[test]
fn a_loan_cannot_take_the_weeks_debt_service() {
    use common::fiscal::{drain_wallet, fiscal, pay_wallet, push_player_state_bond, service_due};
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 0);
    found_player_company(&mut sim);
    own_city_facility(&mut sim);
    let nation = nation_of(&sim, CITY);
    let world = &mut sim.context_mut().world;
    world.get_mut::<Coinage>().path_target.fill(0);
    push_player_state_bond(&mut sim, nation, 50_000_000);
    let due = service_due(&sim, nation, &[]) / 52;
    drain_wallet(&mut sim, nation);
    // Half of the excess may be lent; the service needs more than the other half.
    pay_wallet(&mut sim, nation, due * 3 / 2, TransferKind::InternalFunding);
    let (lender, amount) = (nation as i32, due * 7 / 10);
    assert!(limits(&sim).1 >= amount, "the collateral is enough");
    let loan = TakeLoan { lender, amount };
    assert_eq!(loan.validate(sim.context()), CommandResult::Ok);
    let report = turn(&mut sim, vec![Box::new(loan)]);
    assert_eq!(rejected(&report), 1);
    assert_eq!(fiscal(&sim).arrears[nation], 0);
}

#[test]
fn loans_are_limited_by_collateral_and_the_reserve() {
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 0);
    common::banks::fund_national_bank(&mut sim, 100_000_000);
    found_player_company(&mut sim);
    let nation = nation_of(&sim, CITY);
    assert_eq!(0, limits(&sim).1);
    let lender = nation as i32;
    let borrow = |amount| Box::new(TakeLoan { lender, amount });
    let report = turn(&mut sim, vec![borrow(10_000)]);
    assert_eq!(1, rejected(&report), "nothing to pledge");

    let f = own_city_facility(&mut sim);
    let value = facility_value(
        &sim.context().services.database,
        sim.world().get::<FacilityTable>(),
        f,
    );
    let (collateral, limit) = limits(&sim);
    assert_eq!(value, collateral);
    let ltv = sim.context().services.database.config.loan_to_value;
    assert_eq!(ltv.mul_int(value), limit);

    let (report, reserve_delta) = turn_with_reserve_delta(
        &mut sim,
        nation,
        vec![
            borrow(limit + 1),
            borrow(200_000),
            borrow(10_000), // one loan per bank
        ],
    );
    assert_eq!(2, rejected(&report));
    let taken: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::LoanTaken(l) => Some(*l),
            _ => None,
        })
        .collect();
    assert_eq!(1, taken.len());
    let weekly = taken[0].weekly_payment;
    let owed = 200_000 + Fx::from_permille(100).mul_int(200_000); // 10% a year over a 52-week term
    assert_eq!(owed, taken[0].balance);
    assert_eq!((owed + 51) / 52, weekly);
    // The first instalment is collected in the same turn, from the coins just borrowed.
    assert_eq!(200_000 - weekly, local_coins(&sim));
    assert_eq!(reserve_delta, -200_000);
    let player = Account::Player(continent_of(&sim, node(&sim, CITY)) as i32);
    let repayment: i64 = sim
        .world()
        .journal
        .records()
        .iter()
        .filter(|entry| {
            entry.turn == report.turn
                && entry.payer == player
                && matches!(
                    (entry.kind, entry.payee),
                    (TransferKind::Repay, Account::BankReserve(n))
                        | (TransferKind::Interest, Account::CrownPurse(n))
                        if n == nation as i32
                )
        })
        .map(|entry| entry.amount)
        .sum();
    assert_eq!(repayment, weekly);
    let loans = sim.world().get::<LoanTable>();
    assert_eq!(1, loans.count());
    assert_eq!(owed - weekly, loans.balance[0]);
    assert_eq!(0, loans.overdue_weeks[0]);
    let balance = loans.balance[0];

    repay_and_run_dry(&mut sim, nation, balance);
}

fn repay_and_run_dry(sim: &mut Simulation, nation: usize, balance: i64) {
    let continent = continent_of(sim, node(sim, CITY));
    sim.context_mut().world.get_mut::<PlayerState>().coins[continent] = 1_000_000;
    let lender = nation as i32;
    let repay = RepayLoan {
        lender,
        amount: balance,
    };
    let report = turn(sim, vec![Box::new(repay)]);
    assert_eq!(1, named(&report, "LoanRepaid"));
    sim.context_mut().world.get_mut::<BankState>().reserve[nation] = 1_000;
    let borrow = TakeLoan {
        lender,
        amount: 10_000,
    };
    let report = turn(sim, vec![Box::new(borrow)]);
    assert_eq!(1, rejected(&report), "the bank's reserve is too small");
}

#[test]
fn a_facility_held_for_auction_cannot_go_bankrupt() {
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 0);
    let f = own_city_facility(&mut sim);
    let weeks = sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    let closes = sim.turn() + 10;
    let w = &mut sim.context_mut().world;
    let t = w.get_mut::<FacilityTable>();
    t.owner[f] = OWNER_BANK;
    t.cash[f] = -100_000;
    t.negative_cash_weeks[f] = weeks;
    let a = w.get_mut::<AuctionTable>();
    a.facility.push(f as i32);
    a.lender.push(0);
    a.closes_turn.push(closes);
    a.reserve_price.push(1);
    a.player_bid.push(0);
    a.for_player_loan.push(0);
    let report = sim.step().expect("step");
    assert!(named(&report, "FacilityBankrupt") == 0);
    let t = sim.world().get::<FacilityTable>();
    assert_eq!(OWNER_BANK, t.owner[f]);
    assert_eq!(0, t.negative_cash_weeks[f]);
    assert_eq!(1, sim.world().get::<AuctionTable>().facility.len());
}

#[test]
fn bank_state_survives_save_and_load() {
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 500_000);
    common::banks::fund_national_bank(&mut sim, 100_000_000);
    found_player_company(&mut sim);
    own_city_facility(&mut sim);
    let lender = nation_of(&sim, CITY) as i32;
    turn(
        &mut sim,
        vec![
            Box::new(BankTransfer { amount: 100_000 }),
            Box::new(TakeLoan {
                lender,
                amount: 100_000,
            }),
        ],
    );
    let services = &sim.context().services;
    let copy = Simulation::load_with(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
        |b| b.replace_system(Box::new(MerchantSystem::idle())),
    )
    .expect("load");
    assert_eq!(sim.world_hash(), copy.world_hash());
    assert_eq!(1, copy.world().get::<LoanTable>().count());
}

#[test]
fn preview_answers_like_the_commands_phase_without_applying() {
    let mut sim = quiet(42);
    place_at(&mut sim, CITY, 1_000);
    found_player_company(&mut sim);
    let hash = sim.world_hash();
    assert_eq!(
        CommandResult::Ok,
        sim.preview(&BankTransfer { amount: 1_000 })
    );
    assert!(matches!(
        sim.preview(&BankTransfer { amount: 2_000 }),
        CommandResult::Rejected(_)
    ));
    assert!(matches!(
        sim.preview(&SellBond {
            issuer: 0,
            amount: 1
        }),
        CommandResult::Error(_)
    ));
    assert_eq!(hash, sim.world_hash(), "preview applies nothing");
    assert_eq!(1_000, local_coins(&sim));
}
