//! Scenario effects never make or destroy money: what a script pays comes from someone who has
//! it, and what it takes goes to someone. Also the protected opening's cap and the shipped files.
#![cfg(feature = "scenario")]
use crate::common;

use common::{assert_conserved, data_dir};
use fes_core::WorldLevel;
use fes_data::FileDataSource;
use fes_sim::agents::dispositions::{Dispositions, NO_TYPE};
use fes_sim::agents::facilities::FacilityTable;
use fes_sim::agents::groups::{GroupTable, KIND_STATE_ENTERPRISE};
use fes_sim::agents::nobles::{fief_purse, NobleState};
use fes_sim::agents::PlayerState;
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::economy::HouseholdCash;
use fes_sim::scenario::{ScenarioDef, Trigger};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{CommandResult, SimEventRecord as E, Simulation, SimulationBuilder};

const START: &str = "aur_n1_r1_c1_v1";

fn scenario_with(coins: i64, extra: &str, events: &str) -> String {
    format!(
        r#"(id: "t", title: "Test", seed: 3, start_node: "{START}", start_coins: {coins}, weeks: 8,
        {extra} objectives: [], events: [{events}])"#
    )
}

fn try_build(text: &str) -> Result<Simulation, String> {
    let def = ScenarioDef::parse(text)?;
    let source = FileDataSource::new(data_dir());
    SimulationBuilder::from_data(&source, 99)
        .map_err(|e| format!("{e:?}"))?
        .scenario(def)
        .build()
        .map_err(|e| format!("{e:?}"))
}

fn build(text: &str) -> Simulation {
    try_build(text).expect("build")
}

/// The first facility of the test world with a name of its own: its row and its key.
fn company() -> (usize, String) {
    common::named_facilities(&build(&scenario_with(500_000, "", ""))).swap_remove(0)
}

/// The households' cash where `node` keeps it (its core when classes are absorbed).
fn household_slot(sim: &Simulation, node: i32) -> usize {
    let nodes = sim.context().services.get::<NodeTable>();
    (if nodes.absorbed() {
        nodes.core[node as usize]
    } else {
        node
    }) as usize
}

fn min_household_cash(sim: &Simulation) -> i64 {
    *sim.world()
        .get::<HouseholdCash>()
        .cash
        .iter()
        .min()
        .expect("nodes")
}

#[test]
fn company_news_hands_the_lost_cash_to_the_households() {
    let (row, key) = company();
    let news = |percent: i32| {
        format!(
            r#"(id: "news", trigger: Week(1), effects: [CompanyNews(facility: {key}, percent: {percent}, text: "loss")])"#
        )
    };
    let mut sim = build(&scenario_with(500_000, "", &news(50)));
    let node = sim.world().get::<FacilityTable>().node[row];
    let slot = household_slot(&sim, node);
    let world = &mut sim.context_mut().world;
    world.get_mut::<HouseholdCash>().cash[slot] -= 100_000_000;
    world.get_mut::<FacilityTable>().cash[row] += 100_000_000;
    sim.step().expect("step");
    assert_conserved(&sim, "company news");
    assert!(
        try_build(&scenario_with(500_000, "", &news(150))).is_err(),
        "percent > 100"
    );
}

#[test]
fn company_orders_take_only_what_the_households_have() {
    let (row, key) = company();
    let events = format!(
        r#"(id: "orders", trigger: Week(1), effects: [CompanyOrders(facility: {key}, coins: 100000000000000, text: "")])"#
    );
    let mut sim = build(&scenario_with(500_000, "", &events));
    let node = sim.world().get::<FacilityTable>().node[row];
    let slot = household_slot(&sim, node);
    sim.step().expect("step");
    assert!(sim.world().get::<HouseholdCash>().cash[slot] >= 0);
    assert_conserved(&sim, "orders");
}

#[test]
fn the_start_coins_come_from_households_that_have_them() {
    let sim = build(&scenario_with(500_000, "", ""));
    assert!(min_household_cash(&sim) >= 0);
    assert!(
        try_build(&scenario_with(100_000_000_000_000_000, "", "")).is_err(),
        "no continent holds that much"
    );
}

#[test]
fn an_unfunded_reward_cannot_bind_the_buyer() {
    let events = format!(
        r#"(id: "offer", trigger: Week(1), effects: [OfferContract(id: "c1", good: "grain", quantity: 0, node: "{START}", reward: 100000000000000000, deadline_week: 5, text: "")])"#
    );
    let mut sim = build(&scenario_with(500_000, "", &events));
    sim.step().expect("step");
    assert!(sim.accept_contract("c1").is_err());
    assert!(!sim.scenario_contracts()[0].accepted);
    assert!(min_household_cash(&sim) >= 0);
    assert_conserved(&sim, "unfunded promise");
}

fn first_buyable(sim: &mut Simulation) -> i32 {
    let db = std::sync::Arc::clone(&sim.context().services.database);
    db.goods
        .iter()
        .filter(|g| g.id.grade() == fes_core::QualityGrade::Mid && g.base_demand > 0)
        .filter(|g| g.traits.spoil_permille == 0) // a dealer takes the expected loss off its bid
        .map(|g| g.id.0)
        .find(|&good| {
            let buy = BuyGoods {
                good,
                quantity: 6,
                pay_from_deposit: false,
            };
            sim.preview(&buy) == CommandResult::Ok
        })
        .expect("a good to buy")
}

fn funded_opening() -> Simulation {
    let def = ScenarioDef::parse(&scenario_with(500_000, "protected_opening: true,", "")).unwrap();
    SimulationBuilder::from_data(&common::sample_config(&["world.sized_start,1"]), 99)
        .unwrap()
        .scenario(def)
        .build()
        .unwrap()
}

#[test]
fn an_unfunded_fief_cannot_promise_a_resale_or_charge_another_wallet() {
    let mut sim = build(&scenario_with(500_000, "protected_opening: true,", ""));
    // The village's first good that waits for no harvest is on the shelf in week 2.
    sim.step().unwrap();
    sim.step().unwrap();
    let node = sim.world().get::<PlayerState>().node;
    assert_eq!(sim.world().get::<NobleState>().cash[node as usize], 0);
    let good = sim
        .context()
        .services
        .database
        .try_get_good("saffra", fes_core::QualityGrade::Mid)
        .unwrap()
        .0;
    let sale = BuyGoods {
        good,
        quantity: 2,
        pay_from_deposit: false,
    };
    let balances = Account::balances(sim.world()).collect::<Vec<_>>();
    let saved = sim.save();
    let err = sim.preview_queued(&sale).error.unwrap();
    assert!(
        err.text.contains("cannot fund the guaranteed first resale"),
        "{err}"
    );
    assert_eq!(saved, sim.save());
    assert_eq!(balances, Account::balances(sim.world()).collect::<Vec<_>>());
}

#[test]
fn only_the_funded_initial_contract_fills_in_a_saturated_market() {
    check_opening_sale(false);
}

#[test]
fn the_protected_price_covers_only_the_first_purchase() {
    check_opening_sale(true);
}

fn check_opening_sale(ordinary_demand: bool) {
    let mut sim = funded_opening();
    sim.step().expect("step");
    let good = first_buyable(&mut sim);
    let node = sim.world().get::<PlayerState>().node;
    let player =
        Account::Player(sim.context().services.get::<NodeTable>().continent[node as usize]);
    let contractor = opening_contractor(&sim, node);
    let groups = sim.world().get::<GroupTable>();
    let dealer = (0..groups.count())
        .find(|&g| {
            groups.kind[g] == fes_sim::agents::groups::KIND_WHOLESALER && groups.node[g] == node
        })
        .unwrap();
    let sponsor = Account::Noble(fief_purse(sim.world().get::<NobleState>(), node).unwrap());
    set_resale_demand(&mut sim, ordinary_demand, good, node, player, dealer);
    let opening_cash = sim.world().journal.records().len();
    let opening_goods = sim.world().journal.goods().len();
    for quantity in [2, 3] {
        sim.queue(Box::new(BuyGoods {
            good,
            quantity,
            pay_from_deposit: false,
        }));
    }
    let sale = SellGoods { good, quantity: 5 };
    let saved = sim.save();
    let preview = sim.preview_queued(&sale);
    assert_eq!(preview.error, None);
    assert_eq!(sim.save(), saved);
    sim.queue(Box::new(sale));
    let events = sim.step().expect("step").events;
    let trades: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            E::GoodsTraded(t) => Some(*t),
            _ => None,
        })
        .collect();
    let paid = trades[0].price;
    let protected: i32 = trades
        .iter()
        .filter(|t| !t.bought && t.price == paid * 3 / 2)
        .map(|t| t.filled)
        .sum();
    let sold: i32 = trades.iter().filter(|t| !t.bought).map(|t| t.filled).sum();
    assert_eq!(protected, 2, "{trades:?}");
    let regular = if ordinary_demand { 3 } else { 0 };
    assert_eq!(sold, 2 + regular, "{trades:?}");
    let ordinary_offer = paid - fes_data::money::LEAST_DEALER_MARGIN;
    if ordinary_demand {
        assert!(trades
            .iter()
            .any(|t| !t.bought && t.filled == 3 && t.price == ordinary_offer));
    }
    assert_eq!(
        sim.world()
            .get::<fes_sim::agents::CargoTable>()
            .quantity_of(fes_sim::agents::cargo::PLAYER_CART, good),
        3 - regular
    );
    let sold_to = (contractor, Account::Group(dealer as i32), sponsor);
    let journal = &sim.world().journal;
    assert_opening_receipts(
        &journal.goods()[opening_goods..],
        &journal.records()[opening_cash..],
        (player, good),
        sold_to,
        regular,
        paid,
        paid * 3 / 2 - paid,
    );
    assert_conserved(&sim, "protected and ordinary sales");
}

fn opening_contractor(sim: &Simulation, node: i32) -> Account {
    let nation = sim
        .context()
        .services
        .get::<NodeTable>()
        .ancestor_at(node, WorldLevel::Nation);
    let groups = sim.world().get::<GroupTable>();
    Account::Group(
        (0..groups.count())
            .find(|&g| groups.kind[g] == KIND_STATE_ENTERPRISE && groups.node[g] == nation)
            .expect("the local state enterprise") as i32,
    )
}

fn set_resale_demand(
    sim: &mut Simulation,
    ordinary_demand: bool,
    good: i32,
    node: i32,
    player: Account,
    dealer: usize,
) {
    // Vary actual retail demand independently of the first purchase and of the guarantee. The
    // dealer's shelf is full after the opening: one without a type has no weeks it stops at.
    let types = sim.context_mut().world.get_mut::<Dispositions>();
    types.set_style(dealer as i32, NO_TYPE);
    let m = sim
        .context_mut()
        .world
        .get_mut::<fes_sim::economy::MarketStore>();
    m.good_base_demand[good as usize] = if ordinary_demand { 30_000 } else { 1 };
    if ordinary_demand {
        let funds = 3 * i64::from(m.price[m.try_find_cell(node as usize, good).unwrap()]);
        assert_eq!(
            fes_sim::stats::transfer(
                &mut sim.context_mut().world,
                player,
                Account::Group(dealer as i32),
                funds,
                TransferKind::Transfer
            ),
            funds
        );
    }
}

fn assert_opening_receipts(
    goods: &[fes_sim::stats::GoodsRecord],
    receipts: &[fes_sim::stats::Record],
    sale: (Account, i32),
    buyers: (Account, Account, Account),
    regular: i32,
    base: i32,
    premium: i32,
) {
    let (contractor, dealer, sponsor) = buyers;
    let (player, good) = sale;
    let purchases: Vec<_> = goods
        .iter()
        .filter(|g| g.seller == player && g.good == good)
        .collect();
    assert_eq!(
        purchases
            .iter()
            .filter(|g| g.buyer == contractor)
            .map(|g| g.qty)
            .sum::<i64>(),
        2
    );
    assert_eq!(
        purchases
            .iter()
            .filter(|g| g.buyer == dealer)
            .map(|g| g.qty)
            .sum::<i64>(),
        i64::from(regular)
    );
    assert_eq!(
        purchases.iter().map(|g| g.value).sum::<i64>(),
        2 * i64::from(base)
            + i64::from(regular) * i64::from(base - fes_data::money::LEAST_DEALER_MARGIN)
    );
    let received = |payer, kind| {
        receipts
            .iter()
            .filter(|r| r.payer == payer && r.payee == player && r.kind == kind)
            .map(|r| r.amount)
            .sum::<i64>()
    };
    assert_eq!(
        received(dealer, TransferKind::Purchase),
        i64::from(regular) * i64::from(base - fes_data::money::LEAST_DEALER_MARGIN)
    );
    assert_eq!(
        received(contractor, TransferKind::Purchase),
        2 * i64::from(base)
    );
    assert_eq!(
        received(sponsor, TransferKind::Subsidy),
        2 * i64::from(premium)
    );
}

#[test]
fn overseas_delivery_keeps_title_at_destination_and_pays_in_purchase_currency() {
    use fes_sim::commands::Command;
    use fes_sim::economy::{CurrencyState, MarketStore};
    use fes_sim::scenario::{OpeningDelivery, ScenarioRules};

    let mut sim = funded_opening();
    sim.step().unwrap();
    let good = first_buyable(&mut sim);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let origin = ctx.world.get::<PlayerState>().node;
    let currency = nodes.continent[origin as usize];
    let markets = ctx.world.get::<MarketStore>();
    let price = markets.price[markets.try_find_cell(origin as usize, good).unwrap()];
    let destination = (0..nodes.count())
        .find(|&n| nodes.continent[n] != currency && markets.try_find_cell(n, good).is_some())
        .unwrap();
    let foreign = nodes.continent[destination] as usize;
    BuyGoods {
        good,
        quantity: 2,
        pay_from_deposit: false,
    }
    .apply(ctx);
    ctx.world.get_mut::<PlayerState>().node = destination as i32;
    // The local bid is worth less than the original-currency guarantee here.
    ctx.world.get_mut::<CurrencyState>().exchange_rate[foreign] = fes_core::Fx::from_ratio(1, 10);
    let before = ctx.world.get::<PlayerState>().coins.clone();
    let buyer = opening_contractor(&sim, origin);
    let sale = SellGoods { good, quantity: 2 };
    check_overseas_preview(&mut sim, &sale);
    sim.queue(Box::new(sale));
    let events = sim.step().unwrap().events;
    let receipt = events
        .iter()
        .find_map(|e| match e {
            E::GoodsTraded(t) if !t.bought => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        (
            receipt.market,
            receipt.price_continent,
            receipt.filled,
            receipt.price
        ),
        (destination as i32, Some(currency), 2, price * 3 / 2)
    );
    assert_eq!(
        sim.context()
            .services
            .get::<ScenarioRules>()
            .stored_delivery,
        Some(OpeningDelivery {
            market: destination as i32,
            buyer,
            good,
            units: 2
        })
    );
    assert_eq!(
        sim.world().get::<PlayerState>().coins[foreign],
        before[foreign]
    );
    let received = i64::from(receipt.filled) * i64::from(receipt.price);
    assert_eq!(
        sim.world().get::<PlayerState>().coins[currency as usize] - before[currency as usize],
        received
    );
    assert_eq!(sim.statement().unwrap().revenue, received);
    assert_conserved(&sim, "overseas guaranteed resale");
}

fn check_overseas_preview(sim: &mut Simulation, sale: &SellGoods) {
    use fes_sim::scenario::ScenarioRules;
    let services = &sim.context().services;
    assert!(matches!(
        Simulation::load((*services.database).clone(), (*services.map).clone(), &sim.save()),
        Err(fes_sim::SimError::Invalid(reason)) if reason.contains("Scenario snapshots")
    ));
    assert_eq!(sim.preview_queued(sale).error, None);
    assert!(sim
        .context()
        .services
        .get::<ScenarioRules>()
        .stored_delivery
        .is_none());
}

#[test]
fn every_shipped_event_can_fire() {
    for file in [
        "s1_first_venture",
        "s2_shares_and_bonds",
        "s3_licences_abroad",
    ] {
        let path = format!(
            "{}/../../data/scenarios/{file}.ron",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).expect("read");
        let def = ScenarioDef::parse(&text).expect("parse");
        for e in &def.events {
            assert!(
                matches!(e.trigger, Trigger::Week(_)) || e.fallback_week.is_some(),
                "{file}: event '{}' may never fire",
                e.id
            );
        }
    }
}
