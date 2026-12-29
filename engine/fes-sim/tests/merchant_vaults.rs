//! What merchants leave at the trade bank of their nation, or send ahead by post, before a trip
//! (regional guilds design 8.7, MH2 and MH4).
use crate::common;
use crate::price_risk::{Road, PRICE, UNITS};
use crate::private_banks_founding::refused;

use common::bank_kit as kit;
use common::banks::assert_full_reserve;
use common::{assert_conserved, assert_saved_and_loaded, build_sample, coin_gap};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx};
use fes_sim::agents::bank_npc::merchant_borrower;
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::contract_system::{ContractRoute, NewContract};
use fes_sim::agents::credit::SecuredBill;
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::groups::KIND_TRADING_COMPANY;
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::labor_market::levy_surplus;
use fes_sim::agents::merchants::coins_at_bank::{
    leave_before_trip, own_coins, take_back, Leave, TripCoins,
};
use fes_sim::agents::merchants::traits::{AGGRESSIVE, CAUTIOUS};
use fes_sim::agents::private_banks::deposits::{deposit, withdraw, CustodyTable};
use fes_sim::agents::private_banks::postal::send_order;
use fes_sim::agents::{
    AgentTable, BillRoom, CargoTable, ContractTable, DevelopmentState, GroupTable, IncomeTaxState,
    LaborState, MoneyOrders, NpcLoanTable, PrivateBanks, PurseState,
};
use fes_sim::clock::WEEKS_PER_YEAR;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::national_credibility::{
    count_entrusted, update_national_credibility, GroupDeposits,
};
use fes_sim::economy::{HouseholdState, MarketStore};
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable, RouteHazards, RouteTable, WorldState};
use fes_sim::{SimClock, Simulation, System};

/// Two towns with a branch of the same bank, four weeks from each other, and a village between
/// them without one.
const AWAY: i32 = 10;
const TOWN: i32 = 8;
const VILLAGE: i32 = 16;
const WEEKS: i32 = 4;
/// A town with a branch in the other nation.
const ABROAD: i32 = 13;
const NATION: i32 = 0;
const LOAD: i64 = UNITS * PRICE as i64;
/// What the gate on the way takes of the load.
const TOLL: i64 = 800;

/// Robbers find every coin the group carries, and leave the goods.
const HIGHWAYMEN: [&str; 8] = [
    "merchants.vehicle0.danger_permille,1000",
    "merchants.vehicle1.danger_permille,1000",
    "merchants.vehicle2.danger_permille,1000",
    "encounter.cash_loss_permille,1000",
    "encounter.cargo_loss_permille,0",
    "guard.base_cost,1000000000",
    "insurance.premium_permille,1000",
    "merchants.hedge_fee_permille,0",
];
/// A group without anything to buy goes on to the next market.
const WANDERER: [&str; 6] = [
    "merchants.cautious.range_level,Continent",
    "merchants.vehicle0.danger_permille,1000",
    "merchants.vehicle1.danger_permille,1000",
    "merchants.vehicle2.danger_permille,1000",
    "merchants.must_act,1",
    "guard.base_cost,1000000000",
];

/// A merchant about to leave for the town: it can pay no other road.
struct Trip {
    road: Road,
    to: i32,
}

impl Trip {
    fn new(from: i32, coins: i64, personality: i32, rows: &[&str]) -> Self {
        let road = Road::from_place(Some(from), personality, 0, rows);
        assert_eq!(road.town, TOWN);
        let mut trip = Self { road, to: TOWN };
        trip.open_roads(from, &[TOWN, ABROAD]);
        trip.put(|world, a| world.get_mut::<AgentTable>().cash[a] = coins);
        trip
    }

    /// Only these roads can be paid.
    fn open_roads(&mut self, from: i32, to: &[i32]) {
        let services = &mut self.road.sim.context_mut().services;
        let routes = services.get_mut::<RouteTable>();
        for route in 0..routes.count() {
            let own = routes.from[route] == from && to.contains(&routes.to[route]);
            routes.base_fee[route] = if own { 0 } else { i32::MAX };
            routes.cost_per_unit[route] = 0;
        }
    }

    /// It stands in the town, no market has anything to sell, and the only road leads to the village.
    fn to_village(coins: i64, personality: i32, rows: &[&str]) -> Self {
        let mut trip = Self::new(VILLAGE, coins, personality, rows).without_goods(100);
        trip.to = VILLAGE;
        trip.open_roads(TOWN, &[VILLAGE]);
        let a = trip.road.merchant;
        let agents = trip.agents();
        (agents.home[a], agents.node[a]) = (TOWN, TOWN);
        trip
    }

    /// Goods of its own are aboard, and nobody but the village pays for them.
    fn with_a_load(mut self) -> Self {
        let good = self.road.good;
        self.put(|world, a| {
            let load = merchant_holder(a as i32);
            world
                .get_mut::<CargoTable>()
                .change(load, good, UNITS as i32);
            let markets = world.get_mut::<MarketStore>();
            let [town, village] =
                [TOWN, VILLAGE].map(|node| markets.try_find_cell(node as usize, good).unwrap());
            (markets.price[town], markets.price[village]) = (1, PRICE);
            let people = Account::Households(Account::Households(VILLAGE).node(world));
            let coins = 100_000_000;
            transfer(
                world,
                Account::Genesis,
                people,
                coins,
                TransferKind::Seeding,
            );
        });
        self
    }

    fn laden(coins: i64) -> Self {
        Self::new(AWAY, LOAD + TOLL + coins, AGGRESSIVE, &HIGHWAYMEN)
    }

    /// No market has anything to sell.
    fn empty(coins: i64, personality: i32, danger: i64) -> Self {
        Self::new(AWAY, coins, personality, &WANDERER).without_goods(danger)
    }

    fn without_goods(mut self, danger: i64) -> Self {
        let (good, a) = (self.road.good, self.road.merchant);
        let node = self.agents().node[a];
        let markets = self.road.world().get_mut::<MarketStore>();
        let cell = markets.try_find_cell(node as usize, good).unwrap();
        for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
        self.endanger(danger);
        self
    }

    fn put(&mut self, change: impl FnOnce(&mut WorldState, usize)) {
        let a = self.road.merchant;
        change(self.road.world(), a);
        self.road.gap = coin_gap(&self.road.sim);
    }

    fn agents(&mut self) -> &mut AgentTable {
        self.road.world().get_mut()
    }

    fn owes_the_bank(&mut self, weekly: i64, overdue: i32) {
        let borrower = merchant_borrower(self.road.merchant as i32);
        let loans = self.road.world().get_mut::<NpcLoanTable>();
        loans.add(borrower, NATION, 1_000_000, weekly);
        *loans.overdue_weeks.last_mut().unwrap() = overdue;
    }

    fn drew_a_bill(&mut self, balance: i64, weeks: i32) {
        let bill = SecuredBill {
            id: 1,
            borrower: self.account(),
            lender: Account::BankReserve(NATION),
            cell: 0,
            face: balance,
            advance: balance,
            balance,
            due: self.road.sim.turn() + weeks,
            recourse: true,
            guarantor: -1,
            payable_at: -1,
        };
        let room = self.road.world().get_mut::<BillRoom>();
        room.secured.push(bill);
    }

    /// A year of deliveries from where it stands to the town.
    fn signs_supply(&mut self, seller: i32, buyer: i32) {
        let (good, end_turn) = (self.road.good, self.road.sim.turn() + WEEKS_PER_YEAR);
        let world = self.road.world();
        let markets = world.get::<MarketStore>();
        let [from_cell, to_cell] = [AWAY, TOWN].map(|node| {
            let cell = markets.try_find_cell(node as usize, good);
            cell.unwrap() as i32
        });
        world.get_mut::<ContractTable>().add(NewContract {
            seller,
            buyer,
            route: ContractRoute {
                from_cell,
                to_cell,
                from_node: AWAY,
                to_node: TOWN,
            },
            quantity: 1,
            unit_price: 1,
            end_turn,
            prepaid: 0,
        });
    }

    fn endanger(&mut self, permille: i64) {
        let ctx = self.road.sim.context_mut();
        ctx.world.get_mut::<DevelopmentState>().security.fill(0);
        let hazards = ctx.services.get_mut::<RouteHazards>();
        hazards.base_danger.fill(Fx::from_permille(permille).raw());
    }

    /// Robbers wait on every road, and this week they take coins.
    fn meet_robbers(&mut self) {
        self.endanger(4_000);
        let (seed, a) = (self.road.sim.context().seed(), self.road.merchant as i32);
        let stream = det_hash::of("agents.encounters");
        let takes_coins = |turn: &i32| {
            let mut dice = DetRandom::for_key(seed, *turn, stream, a, 1);
            dice.next_fx01();
            dice.next_int(2) == 0
        };
        let now = self.road.sim.turn();
        let turn = (now..).find(takes_coins).unwrap();
        self.set_turn(turn);
    }

    fn set_turn(&mut self, turn: i32) {
        self.road.world().get_mut::<SimClock>().turn = turn;
    }

    fn go(&mut self) {
        let from = self.world().get::<AgentTable>().node[self.road.merchant];
        self.road.go();
        let agents = self.world().get::<AgentTable>();
        let a = self.road.merchant;
        assert_eq!(agents.destination[a], self.to, "on the road");
        if from == AWAY {
            assert_eq!(agents.arrival_turn[a] - self.road.sim.turn(), WEEKS);
        }
        assert_full_reserve(&self.road.sim, "on the road");
    }

    fn world(&self) -> &WorldState {
        self.road.sim.world()
    }

    fn account(&self) -> Account {
        Account::Merchant(self.road.merchant as i32)
    }

    fn bank(&self) -> i32 {
        self.world().get::<PrivateBanks>().trade[NATION as usize]
    }

    fn cash(&self) -> i64 {
        self.world().get::<AgentTable>().cash[self.road.merchant]
    }

    fn claim(&self) -> i64 {
        let custody = self.world().get::<CustodyTable>();
        custody.claim(self.account(), self.bank())
    }

    /// Where its money orders go, and what they bring.
    fn orders(&self) -> Vec<(i32, i64)> {
        let orders = self.world().get::<MoneyOrders>();
        let all = orders.from.iter().zip(&orders.to_node).zip(&orders.amount);
        let own = all.filter(|((&from, _), _)| from == self.account());
        own.map(|((_, &to), &amount)| (to, amount)).collect()
    }

    fn paid(&self, kind: TransferKind) -> i64 {
        let from = self.account();
        let records = self.world().journal.records().iter();
        let own = records.filter(|r: &&Record| r.kind == kind && r.payer == from);
        own.map(|r| r.amount).sum()
    }

    fn stand_at(&mut self, node: i32) {
        let a = self.road.merchant;
        self.agents().node[a] = node;
    }

    /// Keeps coins at the bank as if it had left them there.
    fn leave(&mut self, coins: i64) {
        let (account, bank) = (self.account(), self.bank());
        assert_eq!(deposit(self.road.world(), account, bank, coins), coins);
    }

    /// The week it reaches the end of its road.
    fn arrive(&mut self) {
        let a = self.road.merchant;
        let turn = self.agents().arrival_turn[a];
        self.set_turn(turn);
    }

    /// Cash and claim, once it has taken back what it can.
    fn after_taking_back(&mut self) -> (i64, i64) {
        take_back(self.road.sim.context_mut());
        assert_full_reserve(&self.road.sim, "taken back");
        assert_eq!(coin_gap(&self.road.sim), self.road.gap, "coins stay");
        (self.cash(), self.claim())
    }
}

#[test]
fn a_laden_group_leaves_what_the_road_does_not_need() {
    let mut trip = Trip::laden(5_000);
    trip.owes_the_bank(100, 0);
    trip.meet_robbers();
    trip.go();
    assert_eq!(trip.paid(TransferKind::Seizure), 400, "the robbers' share");
    assert_eq!((trip.cash(), trip.claim()), (0, 4_600));
    let a = trip.road.merchant;
    assert_eq!(own_coins(trip.world(), a), 4_600);
    assert_eq!(trip.orders(), []);
}

#[test]
fn the_road_needs_upkeep_and_bills_too() {
    let upkeep = [
        "merchants.continent.upkeep,10000",
        "merchants.nation.upkeep,10000",
        "merchants.region.upkeep,10000",
        "merchants.city.upkeep,10000",
        "merchants.village.upkeep,10000",
    ];
    let rows = [&HIGHWAYMEN[..], &upkeep].concat();
    let mut trip = Trip::new(AWAY, LOAD + TOLL + 5_000, AGGRESSIVE, &rows);
    trip.drew_a_bill(700, WEEKS - 1);
    trip.drew_a_bill(900, WEEKS);
    trip.go();
    let week = trip.paid(TransferKind::Wage);
    assert!(week > 0);
    assert_eq!(trip.claim(), 5_000 - 2 * week * i64::from(WEEKS) - 700);
}

#[test]
fn an_empty_one_sends_an_order_when_it_fears_the_road() {
    let leave = |risk: i64, caution: i64| {
        leave_before_trip(&TripCoins {
            cash: 1_110,
            road: 100,
            laden: false,
            branch_here: true,
            inside: true,
            post: true,
            risk: Fx::from_permille(risk),
            caution,
            fee_permille: 10,
            loss_permille: 300,
        })
    };
    assert_eq!(leave(30, 3), Leave::Order(1_000), "and 10 for the post");
    assert_eq!(leave(30, 2), Leave::Hand);
    assert_eq!(leave(70, 1), Leave::Order(1_000));
    assert_eq!(leave(60, 1), Leave::Hand);

    let mut trip = Trip::empty(1_010, CAUTIOUS, 100);
    trip.go();
    assert_eq!((trip.cash(), trip.claim()), (0, 0));
    assert_eq!(trip.orders(), [(TOWN, 1_000)]);
    let a = trip.road.merchant;
    assert_eq!(own_coins(trip.world(), a), 1_000);

    let mut bold = Trip::empty(1_010, AGGRESSIVE, 10);
    bold.go();
    assert_eq!((bold.cash(), bold.orders()), (1_010, vec![]));
}

/// A branch where it goes to is not asked for: the coins wait until it stands at one again.
#[test]
fn it_leaves_its_coins_before_a_laden_trip_to_a_village() {
    let mut trip = Trip::to_village(5_000, AGGRESSIVE, &HIGHWAYMEN).with_a_load();
    trip.go();
    let left = 5_000 - trip.paid(TransferKind::RoadToll);
    assert_eq!((trip.cash(), trip.claim()), (0, left));
    assert_eq!(trip.orders(), []);
    trip.arrive();
    assert_eq!(trip.after_taking_back(), (0, left), "no branch there");
}

#[test]
fn what_it_left_comes_back_over_a_branch() {
    let load = LOAD + 2 * TOLL;
    let mut trip = Trip::new(VILLAGE, load + 5_700, AGGRESSIVE, &HIGHWAYMEN);
    trip.leave(700);
    trip.go();
    let cash = trip.cash();
    assert!(cash >= 5_000, "no branch where it stands");
    assert_eq!((trip.claim(), trip.orders()), (700, vec![]));
    trip.arrive();
    assert_eq!(trip.after_taking_back(), (cash + 700, 0));
}

/// Without goods it needs its coins there: by post where the player could be paid, else in hand.
#[test]
fn an_order_goes_to_any_place_with_a_post_office() {
    let mut trip = Trip::to_village(1_010, CAUTIOUS, &WANDERER);
    trip.go();
    assert_eq!((trip.cash(), trip.claim()), (0, 0));
    assert_eq!(trip.orders(), [(VILLAGE, 1_000)]);
    trip.arrive();
    assert_eq!(trip.after_taking_back(), (1_000, 0));

    let mut trip = Trip::to_village(1_010, CAUTIOUS, &WANDERER);
    let people = trip.road.world().get_mut::<HouseholdState>();
    people.population[VILLAGE as usize] = 0;
    trip.go();
    assert_eq!((trip.cash(), trip.claim()), (1_010, 0), "in hand");
    assert_eq!(trip.orders(), []);
}

#[test]
fn each_way_asks_for_its_own_places() {
    let leave = |laden: bool, [branch_here, inside, post]: [bool; 3]| {
        leave_before_trip(&TripCoins {
            cash: 1_010,
            road: 0,
            laden,
            branch_here,
            inside,
            post,
            risk: Fx::ONE,
            caution: 3,
            fee_permille: 10,
            loss_permille: 300,
        })
    };
    assert_eq!(leave(true, [true, true, false]), Leave::Vault(1_010));
    assert_eq!(leave(true, [false, true, true]), Leave::Hand);
    assert_eq!(leave(true, [true, false, false]), Leave::Hand);
    assert_eq!(leave(false, [true, true, true]), Leave::Order(1_000));
    assert_eq!(leave(false, [true, true, false]), Leave::Hand);
    assert_eq!(leave(false, [false, true, true]), Leave::Hand);
}

/// Robbed of all it had aboard, it goes on: the bank pays the road, and at a branch it has its
/// coins again.
#[test]
fn with_empty_hands_it_goes_to_its_coins() {
    let mut trip = Trip::new(VILLAGE, 1_000, CAUTIOUS, &WANDERER).without_goods(0);
    trip.open_roads(VILLAGE, &[TOWN]);
    let services = &mut trip.road.sim.context_mut().services;
    let routes = services.get_mut::<RouteTable>();
    let fees = routes.base_fee.iter_mut();
    fees.filter(|fee| **fee == 0).for_each(|fee| *fee = 100_000);
    trip.leave(1_000);
    trip.go();
    let fee = trip.paid(TransferKind::RouteFee) + trip.paid(TransferKind::Fee);
    let left = trip.claim();
    assert!(fee > 0 && left == 1_000 - fee, "the bank paid {fee}");
    trip.arrive();
    assert_eq!(trip.after_taking_back(), (left, 0));
}

#[test]
fn an_order_waits_until_the_group_is_there() {
    let mut trip = Trip::empty(1_010, CAUTIOUS, 100);
    trip.go();
    let start = trip.road.sim.turn();
    trip.road.sim.step().expect("a week on the road");
    trip.road.sim.step().expect("the week the post pays");
    assert_eq!(trip.orders(), [(TOWN, 1_000)]);
    trip.road.gap = coin_gap(&trip.road.sim);
    let cash = trip.cash();
    trip.set_turn(start + WEEKS - 1);
    assert_eq!(trip.after_taking_back(), (cash, 0));
    trip.set_turn(start + WEEKS);
    assert_eq!(trip.after_taking_back(), (cash + 1_000, 0));
    assert_eq!(trip.orders(), []);
}

#[test]
fn it_takes_all_back_at_any_branch_of_the_nation() {
    for (node, taken) in [(AWAY, 700), (TOWN, 700), (VILLAGE, 0), (ABROAD, 0)] {
        let mut trip = Trip::laden(1_000);
        trip.leave(700);
        let cash = trip.cash();
        trip.stand_at(node);
        let (hand, claim) = trip.after_taking_back();
        assert_eq!((hand - cash, claim), (taken, 700 - taken), "at {node}");
    }
}

/// Gives the group to the player, or makes it a hand of a trading company.
fn change_hands(trip: &mut Trip, hired: bool) {
    trip.put(|world, a| {
        let home = world.get::<AgentTable>().home[a];
        if hired {
            let groups = world.get_mut::<GroupTable>();
            let company = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
            world.get_mut::<AgentTable>().group[a] = company;
        } else {
            world.get_mut::<AgentTable>().owner[a] = OWNER_PLAYER;
        }
    });
}

#[test]
fn a_group_bought_or_hired_in_between_gets_its_coins() {
    for hired in [false, true] {
        let mut trip = Trip::laden(1_000);
        trip.leave(700);
        change_hands(&mut trip, hired);
        assert_full_reserve(&trip.road.sim, "in other hands");
        let cash = trip.cash();
        assert_eq!(trip.after_taking_back(), (cash + 700, 0));
        trip.road.go();
        assert_eq!((trip.claim(), trip.orders()), (0, vec![]), "hired: {hired}");
        assert_full_reserve(&trip.road.sim, "a week in other hands");
    }
}

#[test]
fn abroad_away_from_a_branch_or_with_an_overdue_loan_it_carries_its_coins() {
    let carries = |mut trip: Trip, why: &str| {
        trip.road.go();
        let agents = trip.world().get::<AgentTable>();
        assert!(
            agents.destination[trip.road.merchant] >= 0,
            "{why}: on the road"
        );
        assert_eq!((trip.claim(), trip.orders()), (0, vec![]), "{why}");
        assert!(trip.cash() >= 5_000, "{why}");
    };
    let mut stranger = Trip::laden(5_000);
    stranger.put(|world, a| world.get_mut::<AgentTable>().home[a] = ABROAD);
    carries(stranger, "abroad");
    let village = Trip::new(VILLAGE, LOAD + 2 * TOLL + 5_000, AGGRESSIVE, &HIGHWAYMEN);
    carries(village, "no branch");
    let mut late = Trip::laden(5_000);
    late.owes_the_bank(100, 1);
    carries(late, "an overdue loan");
    let mut late = Trip::laden(5_000);
    late.drew_a_bill(100, -1);
    carries(late, "an overdue bill");
}

/// Its deliveries are paid from its hands.
#[test]
fn a_party_of_a_supply_contract_carries_its_coins() {
    let after = |sides: fn(i32) -> Option<(i32, i32)>| {
        let mut trip = Trip::laden(5_000);
        if let Some((seller, buyer)) = sides(!(trip.road.merchant as i32)) {
            trip.signs_supply(seller, buyer);
        }
        trip.go();
        assert_eq!(trip.orders(), []);
        (trip.cash(), trip.claim())
    };
    const OTHER: i32 = 0;
    assert_eq!(after(|_| None), (0, 5_000));
    assert_eq!(after(|own| Some((OTHER, own))), (5_000, 0), "the buyer");
    assert_eq!(after(|own| Some((own, OTHER))), (5_000, 0), "the seller");
}

/// Merchants of the nation of the bank kit's banks.
fn merchants(sim: &Simulation, count: usize) -> Vec<Account> {
    let nations = &sim.world().get::<PurseState>().node_float;
    let homes = &sim.world().get::<AgentTable>().home;
    let rows = (0..).zip(homes);
    let own = rows.filter(|&(_, &home)| nations[home as usize] == kit::NATION as i32);
    let found: Vec<_> = own
        .map(|(row, _)| Account::Merchant(row))
        .take(count)
        .collect();
    assert_eq!(found.len(), count, "merchants of the nation");
    found
}

fn give(sim: &mut Simulation, merchant: Account, coins: i64) {
    let Account::Merchant(row) = merchant else {
        panic!("a merchant")
    };
    let agents = sim.context_mut().world.get_mut::<AgentTable>();
    let had = std::mem::replace(&mut agents.cash[row as usize], coins);
    kit::issue(sim, coins - had);
}

#[test]
fn the_vault_holds_what_all_may_claim() {
    let mut sim = build_sample(&[]);
    let [_, trade] = kit::banks(&sim);
    let purse = Account::Player(kit::continent(&sim) as i32);
    kit::give_coins(&mut sim, 500);
    kit::with(&mut sim, |w, _| {
        assert_eq!(deposit(w, purse, trade, 500), 500)
    });
    let merchants = merchants(&sim, 60);
    for (coins, &merchant) in (1..).zip(&merchants) {
        give(&mut sim, merchant, coins);
        kit::with(&mut sim, |w, _| deposit(w, merchant, trade, coins));
    }
    let vault = |sim: &Simulation| sim.world().get::<CustodyTable>().vault[trade as usize];
    assert_eq!(vault(&sim), 500 + 1_830);
    assert_full_reserve(&sim, "all paid in");
    assert_conserved(&sim, "all paid in");
    assert_saved_and_loaded(&sim);
    for (coins, &merchant) in (1..).zip(&merchants) {
        let paid = kit::with(&mut sim, |w, _| withdraw(w, merchant, trade, i64::MAX));
        assert_eq!(paid, coins);
    }
    assert_eq!(vault(&sim), 500);
    assert_full_reserve(&sim, "all paid out");
    assert_saved_and_loaded(&sim);
}

#[test]
fn a_save_in_between_keeps_claims_and_orders() {
    let mut sim = build_sample(&[]);
    let [_, trade] = kit::banks(&sim);
    let merchant = merchants(&sim, 1)[0];
    let Account::Merchant(row) = merchant else {
        panic!("a merchant")
    };
    give(&mut sim, merchant, 1_010);
    let services = &sim.context().services;
    let (nodes, seats) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let is_branch = |&node: &i32| seats.branch_nation(nodes, node) == kit::NATION as i32;
    let branches: Vec<_> = (0..nodes.count() as i32).filter(is_branch).collect();
    let agents = sim.context_mut().world.get_mut::<AgentTable>();
    (agents.node[row as usize], agents.destination[row as usize]) = (branches[0], -1);
    kit::with(&mut sim, |w, _| deposit(w, merchant, trade, 300));
    let sent = send_order(sim.context_mut(), merchant, branches[0], branches[1], 200);
    sent.expect("an order");
    let left = own_coins(sim.world(), row as usize);
    assert_eq!(left, 1_010 - 2);
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut loaded = Simulation::load(db, map, &sim.save()).expect("load");
    assert_eq!(own_coins(loaded.world(), row as usize), left);
    assert_full_reserve(&loaded, "loaded");
    let take_all = |sim: &mut Simulation| {
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn += 1;
        ctx.world.get_mut::<AgentTable>().node[row as usize] = branches[1];
        take_back(ctx);
        (
            sim.world().get::<AgentTable>().cash[row as usize],
            sim.world_hash(),
        )
    };
    let taken = take_all(&mut loaded);
    assert_eq!(taken.0, left);
    assert_eq!(taken, take_all(&mut sim));
}

#[test]
fn a_save_with_a_false_claim_of_a_merchant_is_refused() {
    let nations = |world: &WorldState, row: usize| {
        let home = world.get::<AgentTable>().home[row];
        world.get::<PurseState>().node_float[home as usize]
    };
    let claims = |holders: fn(i32) -> Vec<Account>, amount: i64, vault: i64| {
        move |world: &mut WorldState| {
            let rows = world.get::<AgentTable>().count();
            let own = (0..rows).find(|&row| nations(world, row) == NATION);
            let holders = holders(own.unwrap() as i32);
            let bank = world.get::<PrivateBanks>().trade[NATION as usize];
            let custody = world.get_mut::<CustodyTable>();
            custody.bank = vec![bank; holders.len()];
            custody.amount = vec![amount; holders.len()];
            custody.holder = holders;
            custody.vault[bank as usize] = vault;
        }
    };
    let one = |row| vec![Account::Merchant(row)];
    let two = |row| vec![Account::Merchant(row), Account::Merchant(row)];
    let both = |row| vec![Account::Player(0), Account::Merchant(row)];
    assert!(!refused(claims(one, 5, 5)));
    assert!(!refused(claims(both, 5, 10)));
    assert!(refused(claims(both, 5, 5)), "a coin is claimed once");
    assert!(refused(claims(two, 5, 10)), "one row a customer");
    assert!(refused(claims(one, -5, -5)), "a claim is no debt");
    assert!(refused(claims(both, i64::MAX, -2)), "too many coins");
    assert!(refused(claims(|_| vec![Account::Merchant(-1)], 5, 5)));
    let nobody = |_| vec![Account::Merchant(i32::MAX)];
    assert!(refused(claims(nobody, 5, 5)), "no such group");
    let stranger = move |world: &mut WorldState| {
        claims(one, 5, 5)(world);
        let rows = world.get::<AgentTable>().count();
        let foreign = (0..rows)
            .find(|&row| nations(world, row) != NATION)
            .unwrap();
        world.get_mut::<CustodyTable>().holder = vec![Account::Merchant(foreign as i32)];
    };
    assert!(refused(stranger), "a bank keeps the coins of its nation");
}

/// A group in a village with an old debt of `debt`, 3,000 at the bank and 500 on the way by post.
fn indebted(debt: i64) -> Trip {
    let mut trip = Trip::laden(0);
    trip.put(|world, a| world.get_mut::<AgentTable>().cash[a] = 3_505);
    let account = trip.account();
    let sent = send_order(trip.road.sim.context_mut(), account, AWAY, TOWN, 500);
    sent.expect("an order");
    trip.leave(3_000);
    trip.stand_at(VILLAGE);
    let a = trip.road.merchant;
    common::owe_upkeep(&mut trip.road.sim, a, 60, debt);
    trip.road.go();
    assert_full_reserve(&trip.road.sim, "after the week");
    trip
}

#[test]
fn coins_at_the_bank_keep_a_group_from_bankruptcy() {
    let trip = indebted(2_000);
    assert_eq!(trip.paid(TransferKind::Wage), 2_000);
    assert_eq!(trip.claim(), 1_000, "the rest still waits");
    assert_eq!(trip.orders(), [(TOWN, 500)]);
}

/// All it has at the bank and on the way pays the creditors, and nothing is left there.
#[test]
fn a_bankrupt_merchants_coins_join_the_estate() {
    let trip = indebted(4_000);
    assert_eq!(trip.paid(TransferKind::Wage), 3_500);
    assert_eq!((trip.claim(), trip.orders()), (0, vec![]));
}

#[test]
fn a_failed_bank_pays_merchants_like_the_player() {
    let mut sim = build_sample(&[]);
    let [_, trade] = kit::banks(&sim);
    let purse = Account::Player(kit::continent(&sim) as i32);
    let merchant = merchants(&sim, 1)[0];
    kit::give_coins(&mut sim, 1_000);
    give(&mut sim, merchant, 1_000);
    for holder in [purse, merchant] {
        kit::with(&mut sim, |w, _| deposit(w, holder, trade, 1_000));
    }
    let capital = sim.world().get::<PrivateBanks>().start_capital[trade as usize];
    kit::fill_funds(&mut sim, 10 * capital);
    kit::set_capital(&mut sim, trade, capital / 20);
    kit::desk(&mut sim, |d| d.recapitalise(trade));
    assert_full_reserve(&sim, "after the failure");
    assert_eq!(
        kit::with(&mut sim, |w, _| withdraw(w, purse, trade, i64::MAX)),
        1_000
    );
    let Account::Merchant(row) = merchant else {
        panic!("a merchant")
    };
    // The group was away: its coins wait until it comes by a branch.
    let services = &sim.context().services;
    let (nodes, seats) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let home = sim.world().get::<AgentTable>().home[row as usize];
    let nation = seats.nation_of(nodes, home);
    let mut places = 0..nodes.count() as i32;
    let branch = places.find(|&node| seats.branch_nation(nodes, node) == nation);
    for (node, coins) in [(VILLAGE, 0), (branch.unwrap(), 1_000)] {
        let ctx = sim.context_mut();
        let agents = ctx.world.get_mut::<AgentTable>();
        (agents.node[row as usize], agents.destination[row as usize]) = (node, -1);
        take_back(ctx);
        assert_eq!(sim.world().get::<AgentTable>().cash[row as usize], coins);
    }
    assert_conserved(&sim, "after the failure");
}

/// What `take` asks of a merchant, and the coins that leaves it, whether its coins are in its hands
/// or at the bank.
fn asked_of_both(take: impl Fn(&mut Trip), kind: TransferKind) -> i64 {
    let [in_hand, banked] = [false, true].map(|banked| {
        let mut trip = Trip::laden(2_000_000);
        let (a, coins) = (trip.road.merchant, trip.cash());
        let world = trip.road.world();
        let (agents, books) = world.get2_mut::<AgentTable, IncomeTaxState>();
        books.merchant_start = vec![0; agents.count()];
        books.opened = true;
        if banked {
            trip.leave(coins);
        }
        take(&mut trip);
        assert_full_reserve(&trip.road.sim, "paid");
        assert_eq!(coin_gap(&trip.road.sim), trip.road.gap, "coins stay");
        let left = own_coins(trip.world(), a);
        (trip.paid(kind), left - coins)
    });
    assert_eq!(in_hand, banked);
    assert_eq!(banked.0, -banked.1);
    banked.0
}

#[test]
fn coins_in_the_vault_are_taxed_and_valued() {
    let new_year = |trip: &mut Trip| {
        trip.set_turn(WEEKS_PER_YEAR);
        let taxed = IncomeTaxSystem.execute(trip.road.sim.context_mut());
        taxed.expect("the tax of the year");
    };
    assert!(asked_of_both(new_year, TransferKind::Tax) > 0);
    let week = |trip: &mut Trip| {
        let labor = trip.road.world().get_mut::<LaborState>();
        labor.employment.fill(Fx::ONE_RAW);
        levy_surplus(trip.road.sim.context_mut());
    };
    assert!(asked_of_both(week, TransferKind::SurplusLevy) > 0);
}

/// Every group of the nation, with its coins in hand or at the bank.
#[test]
fn national_credibility_does_not_move() {
    let after = |banked: bool| {
        let mut sim = build_sample(&[]);
        let [_, trade] = kit::banks(&sim);
        if banked {
            for merchant in merchants(&sim, 60) {
                kit::with(&mut sim, |w, _| deposit(w, merchant, trade, i64::MAX));
            }
            assert!(sim.world().get::<CustodyTable>().vault[trade as usize] > 0);
        }
        kit::with(&mut sim, |world, config| {
            let deposits = GroupDeposits::of(world);
            count_entrusted(world, config, &deposits);
            update_national_credibility(world, config);
        });
        format!("{:?}", sim.world().get::<Credibility>())
    };
    assert_eq!(after(true), after(false));
}

#[test]
fn one_and_eight_workers_book_the_same() {
    let hash = |workers: usize| {
        let mut trip = Trip::laden(5_000);
        trip.road.sim.set_workers(workers);
        trip.go();
        assert_eq!(trip.claim(), 5_000);
        trip.road.sim.world_hash()
    };
    assert_eq!(hash(1), hash(8));
}
