use super::super as relocation;
use super::{balance, seed, Fixture, DESTINATION, ORIGIN, TRAVEL};
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::credit::SecuredBill;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::CarriageMode;
use crate::agents::intermediation::expected_profit::ExpectedProfit;
use crate::agents::intermediation::tax::NationalTaxRate;
use crate::agents::order_system::{fund_legacy_order, reserved_balances};
use crate::agents::{
    AgentTable, BillRoom, ContractTable, GroupTable, LodState, NpcLoanTable, OrderTable,
};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, RouteHazards};
use fes_core::{Fx, QualityGrade, RouteTerrain, SimDetail};
use fes_data::{map::RouteDef, MapDef};

const DECISION: i32 = WEEKS_PER_QUARTER;
const SOURCE_MARKET: &str = "aur_n1_r2_c1_v1";
const DESTINATION_MARKET: &str = "bor_n1_r1_c2_v1";
const COST: i64 = 50;
const CASH: i64 = 500;
const HIGH_RATE: i32 = 800;
const LOW_RATE: i32 = 200;
const REVIEW: i32 = 2 * WEEKS_PER_QUARTER;

fn road_pair(map: &mut MapDef, a: &str, b: &str, weeks: i32) {
    for (from, to) in [(a, b), (b, a)] {
        map.routes
            .retain(|route| route.from_key != from || route.to_key != to);
        map.routes.push(RouteDef {
            from_key: from.into(),
            to_key: to.into(),
            travel_turns: weeks,
            cost_per_unit: 0,
            base_fee: 0,
            terrain: RouteTerrain::Road,
            paved: false,
        });
    }
}

fn decision_fixture(
    mode: i32,
    cost: i64,
    minimum_weeks: i32,
    configure_map: impl FnOnce(&mut MapDef),
) -> Fixture {
    let mut fixture = Fixture::configured(mode, 100_000, Fx::ZERO, |database, map| {
        let config = &mut database.config;
        config.relocation_fixed_cost = cost;
        config.relocation_minimum_weeks = minimum_weeks;
        config.relocation_weekly_caps.fill(1_000_000);
        config.international_bank_reserve_share = Fx::from_permille(10);
        config.licensed_merchant_permille = 0;
        map.routes.clear();
        road_pair(map, ORIGIN, DESTINATION, TRAVEL);
        road_pair(map, ORIGIN, SOURCE_MARKET, 1);
        road_pair(map, DESTINATION, DESTINATION_MARKET, 1);
        configure_map(map);
    });
    let ctx = fixture.sim.context_mut();
    let detail = if mode == 1 {
        SimDetail::Detailed
    } else {
        SimDetail::Aggregate
    };
    ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
    ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
    ctx.world.get_mut::<AgentTable>().mode.fill(0);
    fixture
}

fn add_member(fixture: &mut Fixture, company: i32, home: i32, cash: i64) -> i32 {
    let ctx = fixture.sim.context_mut();
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
    agents.group[row] = company;
    let row = row as i32;
    seed(&mut ctx.world, Account::Merchant(row), cash);
    row
}

fn add_company(fixture: &mut Fixture, mode: i32, cash: i64, row_cash: i64) -> (i32, i32) {
    let origin = fixture.origin;
    let world = &mut fixture.sim.context_mut().world;
    let company = world
        .get_mut::<GroupTable>()
        .add(KIND_TRADING_COMPANY, origin, -1, 0, false);
    seed(world, Account::Group(company), cash);
    let row = add_member(fixture, company, origin, row_cash);
    let expected = if mode == 1 {
        CarriageMode::Detailed
    } else {
        CarriageMode::Aggregate
    };
    assert_eq!(
        CarriageMode::for_row(fixture.sim.context(), row),
        Some(expected)
    );
    (company, row)
}

fn node(fixture: &Fixture, key: &str) -> i32 {
    fixture
        .sim
        .context()
        .services
        .get::<NodeTable>()
        .try_find(key)
        .unwrap()
        .0
}

fn announce(fixture: &mut Fixture, place: i32, announced: i32, effective: i32, rate: i32) {
    let ctx = fixture.sim.context_mut();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), place);
    assert!(ctx
        .world
        .get_mut::<ContractTable>()
        .company_tax
        .announce_rate(
            nation,
            NationalTaxRate {
                announced_turn: announced,
                effective_turn: effective,
                rate_permille: rate,
            },
        ));
}

fn set_rates(fixture: &mut Fixture, destination_rate: i32) {
    let (origin, destination) = (fixture.origin, fixture.destination);
    announce(fixture, origin, DECISION - 1, DECISION, HIGH_RATE);
    announce(
        fixture,
        destination,
        DECISION - 1,
        DECISION,
        destination_rate,
    );
}

fn offer_trade(fixture: &mut Fixture, source_node: i32, buyer_node: i32, retail: i32) {
    let ctx = fixture.sim.context_mut();
    let good = ctx
        .services
        .database
        .try_get_good("bread", QualityGrade::Low)
        .unwrap()
        .0;
    let world = &mut ctx.world;
    let vendor =
        world
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, source_node, -1, 0, false);
    let markets = world.get_mut::<MarketStore>();
    let supply = markets.try_find_cell(source_node as usize, good).unwrap();
    let demand = markets.try_find_cell(buyer_node as usize, good).unwrap();
    assert!(markets.consign_owned(supply, Account::Group(vendor), 32));
    markets.price[supply] = 1;
    markets.price[demand] = retail;
    markets.weekly_demand[demand] = 100;
    world.get_mut::<HouseholdCash>().pending_units[demand] = 100;
    seed(world, Account::Households(buyer_node), 100_000);
}

fn week(fixture: &mut Fixture, turn: i32) {
    fixture.opening(turn);
    relocation::dispatch(fixture.sim.context_mut());
}

fn destination_trade(fixture: &mut Fixture, company: i32) {
    let destination = fixture.destination;
    let consumer = node(fixture, DESTINATION_MARKET);
    add_member(fixture, company, destination, 0);
    offer_trade(fixture, destination, consumer, 100);
}

fn movement(fixture: &Fixture, company: i32) -> Option<&super::Move> {
    fixture
        .sim
        .world()
        .get::<ContractTable>()
        .relocations
        .moves
        .get(&company)
}

#[test]
fn starts_only_with_a_lower_rate_announced_by_the_decision() {
    for mode in [1, 2] {
        for (effective_rate, future_cut) in
            [(LOW_RATE, false), (HIGH_RATE, false), (HIGH_RATE, true)]
        {
            let mut fixture = decision_fixture(mode, COST, TRAVEL + 1, |_| {});
            let (company, _) = add_company(&mut fixture, mode, COST + CASH, 0);
            let destination = fixture.destination;
            destination_trade(&mut fixture, company);
            set_rates(&mut fixture, effective_rate);
            if future_cut {
                announce(
                    &mut fixture,
                    destination,
                    DECISION + 1,
                    2 * DECISION,
                    LOW_RATE,
                );
            }
            let households = Account::Households(fixture.origin);
            let before = balance(fixture.sim.world(), households);
            let totals = fixture.currencies();
            week(&mut fixture, DECISION);
            let world = &mut fixture.sim.context_mut().world;
            let ledger = &world.get::<ContractTable>().relocations;
            let movement = ledger.moves.get(&company);
            assert_eq!(
                movement.is_some(),
                effective_rate == LOW_RATE,
                "mode {mode}, current rate {effective_rate}, future cut {future_cut}"
            );
            if let Some(movement) = movement {
                assert_eq!(movement.destination, destination);
                assert_eq!(movement.decided, DECISION);
                assert_eq!(movement.cash_remaining(), i128::from(CASH));
                let wallet = Account::RelocationCash(movement.wallet);
                assert_eq!(ledger.account_cash(movement.wallet), Some(CASH));
                assert_eq!(wallet.spendable(world), None);
                assert_eq!(balance(world, households) - before, COST);
                assert_eq!(balance(world, Account::Group(company)), 0);
                assert_eq!(
                    transfer(world, wallet, households, 1, TransferKind::Transfer),
                    0
                );
            } else {
                assert_eq!(balance(world, households), before);
                assert_eq!(balance(world, Account::Group(company)), COST + CASH);
            }
            assert_eq!(fixture.currencies(), totals);
        }
    }
}

fn add_second_destination_nation(map: &mut MapDef) {
    let mut nation = map
        .nodes
        .iter()
        .find(|node| node.key == "bor_n1")
        .unwrap()
        .clone();
    nation.key = "bor_n2".into();
    nation.name = "Borealis Test Nation".into();
    nation.core_key = "bor_n1_r2_c1".into();
    map.nodes.push(nation);
    map.nodes
        .iter_mut()
        .find(|node| node.key == "bor_n1_r2")
        .unwrap()
        .parent_key = "bor_n2".into();
    // Neither nation has member homes. Give both literal fallback nodes the same trip.
    road_pair(map, ORIGIN, "bor_n1", TRAVEL);
    road_pair(map, ORIGIN, "bor_n2", TRAVEL);
}

#[test]
fn chooses_the_highest_positive_gain_then_the_lowest_destination_id() {
    for mode in [1, 2] {
        for tie in [false, true] {
            let mut fixture =
                decision_fixture(mode, COST, TRAVEL + 1, add_second_destination_nation);
            let (company, row) = add_company(&mut fixture, mode, COST + CASH, 1_000);
            let origin = fixture.origin;
            let consumer = node(&fixture, SOURCE_MARKET);
            // The member keeps earning from the same home market in either alternative.
            offer_trade(&mut fixture, origin, consumer, 100);
            let mut destinations = [node(&fixture, "bor_n1"), node(&fixture, "bor_n2")];
            destinations.sort_unstable();
            announce(&mut fixture, origin, DECISION - 1, DECISION, HIGH_RATE);
            let lower_id_rate = if tie { LOW_RATE } else { 400 };
            for (destination, rate) in destinations.into_iter().zip([lower_id_rate, LOW_RATE]) {
                announce(&mut fixture, destination, DECISION - 1, DECISION, rate);
            }
            fixture.opening(DECISION);
            let ctx = fixture.sim.context();
            let cap = ctx.services.database.config.relocation_weekly_cap(1);
            let [lower, higher] = destinations.map(|destination| {
                let quote = relocation::quote(ctx, company, origin, destination, cap, &[row])
                    .expect("both fallback nations are quotable");
                assert!(quote.movement.moving_home.is_empty());
                relocation::initial_gain(ctx, company, &[row], &quote, &[row])
            });
            assert!(
                lower > ExpectedProfit::ZERO,
                "mode {mode}, tie {tie}: {lower:?}"
            );
            if tie {
                assert_eq!(lower, higher, "mode {mode}: the gains must tie exactly");
            } else {
                assert!(
                    higher > lower,
                    "mode {mode}: expected {higher:?} > {lower:?}"
                );
            }
            relocation::dispatch(fixture.sim.context_mut());
            assert_eq!(
                movement(&fixture, company).map(|movement| movement.destination),
                Some(if tie {
                    destinations[0]
                } else {
                    destinations[1]
                }),
                "mode {mode}, tie {tie}"
            );
        }
    }
}

#[test]
fn twice_the_reserve_target_is_inclusive_at_decision_and_review() {
    for mode in [1, 2] {
        for (excess_at_decision, receipt_before_review) in [(1, 0), (0, 0), (0, 1)] {
            let mut fixture = decision_fixture(mode, COST, DECISION + 1, |_| {});
            let source = fixture.source_currency as usize;
            fixture
                .sim
                .context_mut()
                .world
                .get_mut::<CurrencyState>()
                .exchange_rate[source] = Fx::from_permille(500);
            let ctx = fixture.sim.context();
            let supply =
                ctx.world.get::<CurrencyState>().coin_supply[fixture.destination_currency as usize];
            let target = ctx
                .services
                .database
                .config
                .international_bank_reserve_share
                .mul_int(supply);
            let limit = 2 * target;
            // Two source coins buy one destination coin, the unit of the threshold.
            let principal = 2 * limit;
            assert!(
                (32..1_000_000).contains(&principal),
                "fixture principal {principal}"
            );
            let (company, _) = add_company(
                &mut fixture,
                mode,
                COST + principal + 2 * excess_at_decision,
                0,
            );
            destination_trade(&mut fixture, company);
            set_rates(&mut fixture, LOW_RATE);
            week(&mut fixture, DECISION);
            assert_eq!(
                movement(&fixture, company).map(|movement| movement.cash_remaining()),
                (excess_at_decision == 0).then_some(i128::from(principal)),
                "mode {mode}, reserve target {target}, attempted conversion {}",
                limit + excess_at_decision
            );
            if excess_at_decision > 0 {
                continue;
            }
            for turn in DECISION + 1..REVIEW {
                week(&mut fixture, turn);
            }
            assert!(!movement(&fixture, company).unwrap().returning);
            seed(
                &mut fixture.sim.context_mut().world,
                Account::Group(company),
                2 * receipt_before_review,
            );
            week(&mut fixture, REVIEW);
            assert_eq!(
                movement(&fixture, company).map(|movement| movement.returning),
                Some(receipt_before_review > 0),
                "mode {mode}, review conversion {} against limit {limit}",
                limit + receipt_before_review
            );
        }
    }
}

fn block_currency_changes(fixture: &mut Fixture, rows: [i32; 4]) {
    let [loan, bill, order, titled] = rows;
    let ctx = fixture.sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let source_nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(nodes, fixture.origin);
    let good = ctx
        .services
        .database
        .try_get_good("bread", QualityGrade::Low)
        .unwrap()
        .0;
    let other_market = nodes.try_find(SOURCE_MARKET).unwrap().0;
    let world = &mut ctx.world;
    world
        .get_mut::<NpcLoanTable>()
        .add(merchant_borrower(loan), source_nation, 1, 0);
    let markets = world.get_mut::<MarketStore>();
    let cell = markets
        .try_find_cell(fixture.origin as usize, good)
        .unwrap();
    let lot_cell = markets.try_find_cell(other_market as usize, good).unwrap();
    assert!(markets.consign_owned(lot_cell, Account::Merchant(titled), 1));
    markets.price[cell] = 1;
    // Issuing a real bill would also create a titled pledge. Exercise the bill check alone.
    world.get_mut::<BillRoom>().secured.push(SecuredBill {
        id: 1,
        borrower: Account::Merchant(bill),
        lender: Account::BankReserve(source_nation),
        cell,
        face: 1,
        advance: 1,
        balance: 1,
        due: REVIEW,
        recourse: true,
    });
    seed(world, Account::Merchant(order), 1);
    let orders = world.get_mut::<OrderTable>();
    let index = orders.count();
    orders.add(order, fixture.origin, cell as i32, 1, DECISION, 0);
    assert!(fund_legacy_order(
        world,
        nodes,
        index,
        DECISION,
        WEEKS_PER_QUARTER
    ));
    assert!(reserved_balances(world)
        .any(|(owner, coins)| owner == Account::Merchant(order) && coins == 1));
}

#[test]
fn each_encumbrance_keeps_its_row_home_in_the_old_currency() {
    for mode in [1, 2] {
        for encumbered in [false, true] {
            let mut fixture = decision_fixture(mode, COST, TRAVEL + 1, |_| {});
            let (company, control) = add_company(&mut fixture, mode, COST + CASH, 5);
            let origin = fixture.origin;
            let destination = fixture.destination;
            let rows = std::array::from_fn(|_| add_member(&mut fixture, company, origin, 5));
            destination_trade(&mut fixture, company);
            set_rates(&mut fixture, LOW_RATE);
            if encumbered {
                block_currency_changes(&mut fixture, rows);
            }
            week(&mut fixture, DECISION);
            let expected_moving = if encumbered {
                vec![control]
            } else {
                [control].into_iter().chain(rows).collect()
            };
            assert_eq!(
                movement(&fixture, company).map(|movement| movement.moving_home.as_slice()),
                Some(expected_moving.as_slice()),
                "mode {mode}, encumbered {encumbered}: rows ordered as control, loan, bill, order, lot"
            );
            for turn in DECISION + 1..DECISION + TRAVEL + 6 {
                week(&mut fixture, turn);
            }
            let world = fixture.sim.world();
            assert_eq!(Account::Group(company).node(world), destination);
            assert_eq!(Account::Merchant(control).node(world), destination);
            for row in rows {
                assert_eq!(
                    Account::Merchant(row).node(world),
                    if encumbered { origin } else { destination },
                    "mode {mode}, encumbered {encumbered}, row {row}"
                );
                assert_eq!(balance(world, Account::Merchant(row)), 5);
            }
        }
    }
}

#[test]
fn quarter_review_cancels_when_staying_wins_and_ignores_the_paid_cost() {
    const SUNK: i64 = 1_000;
    for mode in [1, 2] {
        for staying_wins in [false, true] {
            let mut fixture = decision_fixture(mode, SUNK, DECISION + 1, |_| {});
            let (company, _) = add_company(&mut fixture, mode, SUNK + CASH, 0);
            destination_trade(&mut fixture, company);
            set_rates(&mut fixture, LOW_RATE);
            let origin = fixture.origin;
            let origin_cash = balance(fixture.sim.world(), Account::Households(origin));
            week(&mut fixture, DECISION);
            assert_eq!(
                balance(fixture.sim.world(), Account::Households(origin)) - origin_cash,
                SUNK
            );
            for turn in DECISION + 1..REVIEW {
                week(&mut fixture, turn);
            }

            // Same 32-unit, 100-coin opportunity on both sides. Finishing in one week
            // instead of returning in three cannot earn back the 1,000-coin sunk cost.
            let consumer = node(&fixture, SOURCE_MARKET);
            offer_trade(&mut fixture, origin, consumer, 100);
            let destination = fixture.destination;
            announce(&mut fixture, origin, REVIEW - 1, REVIEW, 0);
            announce(
                &mut fixture,
                destination,
                REVIEW - 1,
                REVIEW,
                if staying_wins { HIGH_RATE } else { 0 },
            );
            week(&mut fixture, REVIEW);
            assert_eq!(
                movement(&fixture, company).map(|movement| movement.returning),
                Some(staying_wins),
                "mode {mode}, expected staying to win: {staying_wins}"
            );
            assert_eq!(
                balance(fixture.sim.world(), Account::Households(origin)) - origin_cash,
                SUNK
            );
        }
    }
}

#[test]
fn decision_to_completion_matches_after_an_en_route_reload() {
    for mode in [1, 2] {
        let mut saves = Vec::new();
        for reload in [false, true] {
            let mut fixture = decision_fixture(mode, COST, TRAVEL + 1, |_| {});
            let (company, row) = add_company(&mut fixture, mode, COST + CASH, 20);
            destination_trade(&mut fixture, company);
            set_rates(&mut fixture, LOW_RATE);
            let reserves = fixture.reserves();
            let totals = fixture.currencies();
            week(&mut fixture, DECISION);
            assert_eq!(
                movement(&fixture, company).map(|movement| movement.moving_home.as_slice()),
                Some([row].as_slice()),
                "mode {mode}, reload {reload}"
            );
            week(&mut fixture, DECISION + 1);
            let en_route = movement(&fixture, company).unwrap();
            assert_eq!(en_route.trips.len(), 1);
            assert_eq!(en_route.trips[0].arrival, DECISION + TRAVEL);
            if reload {
                fixture.reload();
                assert_eq!(
                    movement(&fixture, company).unwrap().trips[0].arrival,
                    DECISION + TRAVEL
                );
            }
            for turn in DECISION + 2..=DECISION + TRAVEL {
                week(&mut fixture, turn);
            }
            assert_eq!(
                movement(&fixture, company).unwrap().manifest[0].arrived,
                CASH
            );
            assert_eq!(
                Account::Group(company).node(fixture.sim.world()),
                fixture.origin
            );
            week(&mut fixture, DECISION + TRAVEL + 1);
            let world = fixture.sim.world();
            assert!(movement(&fixture, company).is_none());
            assert_eq!(Account::Group(company).node(world), fixture.destination);
            assert_eq!(Account::Merchant(row).node(world), fixture.destination);
            assert_eq!(balance(world, Account::Group(company)), CASH);
            assert_eq!(balance(world, Account::Merchant(row)), 20);
            assert_eq!(
                fixture.reserves(),
                [reserves[0] + CASH + 20, reserves[1] - CASH - 20]
            );
            assert_eq!(fixture.currencies(), totals);
            saves.push(fixture.sim.save());
        }
        assert!(
            saves[0] == saves[1],
            "mode {mode}: reload changed the completed save"
        );
    }
}
