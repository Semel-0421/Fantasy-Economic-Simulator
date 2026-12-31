//! Typed reject reasons (V44 Plan A Task 1): each refusal keeps its old English text and gains a
//! stable code; only `Ok` ever applies.
use crate::common;

use common::build_sample;
use fes_core::testing::free_data_dir;
use fes_core::QualityGrade;
use fes_data::FileDataSource;
use fes_sim::agents::asset_prices::{asking_price, Refs};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC};
use fes_sim::agents::groups::{GroupTable, KIND_WHOLESALER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::policy::PolicyState;
use fes_sim::commands::facility::BuyFacility;
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::world::{NodeBanks, NodeTable, StartMark};
use fes_sim::{
    Command, CommandResult, RejectCode, RejectReason, SimContext, SimEventRecord, Simulation,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const BUY_TEXT: &str = "Nothing can be bought: no stock, room or cash.";
const SELL_TEXT: &str = "No funded buyer is bidding for this good here.";

/// The refusal, checked for its code and old text; args name only the player's own figures.
fn refused(result: CommandResult, code: RejectCode, text: &str) -> RejectReason {
    let r = result.reject().expect("refused");
    assert_eq!((r.code, r.text.as_str()), (code, text));
    assert!(
        r.args.iter().all(|(k, _)| k == "room" || k == "cap"),
        "{:?}",
        r.args
    );
    r
}

fn nodes(sim: &Simulation) -> NodeTable {
    sim.context().services.get::<NodeTable>().clone()
}

fn player(sim: &mut Simulation) -> &mut PlayerState {
    sim.context_mut().world.get_mut::<PlayerState>()
}

fn set_coins(sim: &mut Simulation, coins: i64) {
    player(sim).coins.iter_mut().for_each(|c| *c = coins);
}

/// The player at a market with plenty of stock at price 1 and no coins: (good, cell).
fn at_market(sim: &mut Simulation) -> (i32, usize) {
    let n = nodes(sim);
    let node = {
        let m = sim.world().get::<MarketStore>();
        (0..n.count() as i32)
            .find(|&x| m.market_cell_count[x as usize] > 0)
            .expect("a market")
    };
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = m.market_cell_start[node as usize] as usize;
    m.price[cell] = 1;
    let good = m.cell_good[cell];
    player(sim).node = node;
    set_coins(sim, 0);
    common::set_market_offer(sim, cell, 1_000);
    (good, cell)
}

fn buy(good: i32) -> BuyGoods {
    BuyGoods {
        good,
        quantity: 5,
        pay_from_deposit: false,
    }
}

type Rejection = (RejectCode, Vec<(String, i64)>, String);

fn rejections(sim: &mut Simulation) -> Vec<Rejection> {
    let report = sim.step().expect("step");
    report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::CommandRejected {
                code, args, reason, ..
            } => Some((*code, args.clone(), reason.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn rejects_before_arrival_with_not_arrived() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    let turn = sim.turn();
    sim.context_mut().world.get_mut::<StartMark>().turn = turn + 5;
    sim.queue(Box::new(buy(good)));
    let got = rejections(&mut sim);
    assert_eq!(
        got,
        vec![(
            RejectCode::NotArrived,
            Vec::new(),
            "The player has not arrived.".to_string()
        )]
    );
}

#[test]
fn zero_quantity_is_invalid_quantity() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    let cmd = BuyGoods {
        quantity: 0,
        ..buy(good)
    };
    refused(
        cmd.validate(sim.context()),
        RejectCode::InvalidQuantity,
        "Quantity must be positive.",
    );
    let sell = SellGoods { good, quantity: -1 };
    refused(
        sell.validate(sim.context()),
        RejectCode::InvalidQuantity,
        "Quantity must be positive.",
    );
}

#[test]
fn buy_without_cash_is_no_funds() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    refused(
        buy(good).validate(sim.context()),
        RejectCode::NoFunds,
        BUY_TEXT,
    );
    set_coins(&mut sim, 1_000);
    assert_eq!(buy(good).validate(sim.context()), CommandResult::Ok);
}

#[test]
fn buy_with_full_cart_is_cart_full() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    set_coins(&mut sim, 1_000);
    let config = &mut Arc::make_mut(&mut sim.context_mut().services.database).config;
    config.cart_max_weight = 0;
    config.cart_max_size = 0;
    refused(
        buy(good).validate(sim.context()),
        RejectCode::CartFull,
        BUY_TEXT,
    );
}

#[test]
fn buy_from_an_empty_shelf_is_no_stock() {
    let mut sim = build_sample(&[]);
    let (good, cell) = at_market(&mut sim);
    set_coins(&mut sim, 1_000);
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    common::clear_market_cell(m, cell);
    m.stock[cell] = 0;
    refused(
        buy(good).validate(sim.context()),
        RejectCode::NoStock,
        BUY_TEXT,
    );
}

/// The dealer market of `resale.rs`'s unit test: retail room exists; one wholesaler with `cash`.
fn dealer_market(cash: i64) -> (Simulation, SellGoods) {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let node = ctx
        .services
        .get::<NodeTable>()
        .try_find("aur_n1_r1_c1")
        .unwrap()
        .0;
    let good = ctx
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid)
        .unwrap()
        .0;
    ctx.world.get_mut::<PlayerState>().node = node;
    let groups = ctx.world.get_mut::<GroupTable>();
    for (g, &market) in groups.node.iter().enumerate() {
        if market == node && groups.kind[g] == KIND_WHOLESALER {
            groups.cash[g] = 0;
        }
    }
    let dealer = groups.add_wholesaler(node);
    groups.cash[dealer as usize] = cash;
    // The flat sample has no household cores: every node's households hold their own cash.
    ctx.world.get_mut::<HouseholdCash>().cash.fill(50_000);
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 1);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    markets.good_base_demand[good as usize] = 100;
    fes_sim::testing::eras::set_base_price(markets, good, 1_000);
    markets.price[cell] = 1_000;
    common::clear_market_cell(markets, cell);
    (sim, SellGoods { good, quantity: 1 })
}

#[test]
fn sell_without_bidder_is_no_bidder() {
    let (sim, sale) = dealer_market(0);
    refused(
        sale.validate(sim.context()),
        RejectCode::NoBidder,
        SELL_TEXT,
    );
    // Control: the same market with a funded dealer sells, so the bidder was what was missing.
    let (sim, sale) = dealer_market(500);
    assert_eq!(sale.validate(sim.context()), CommandResult::Ok);
}

#[test]
fn sell_without_demand_is_no_demand() {
    let mut sim = common::build(&FileDataSource::new(free_data_dir()), 1);
    let goods = sim.context().services.database.goods.len() as i32;
    let cart = sim.context_mut().world.get_mut::<CargoTable>();
    for good in 0..goods {
        cart.change(PLAYER_CART, good, 1);
    }
    let sale = (0..goods)
        .map(|good| SellGoods { good, quantity: 1 })
        .find(|sale| {
            let refusal = sale.validate(sim.context()).reject();
            refusal.is_some_and(|r| r.code == RejectCode::NoDemand)
        })
        .expect("a good without resale room");
    let r = refused(
        sale.validate(sim.context()),
        RejectCode::NoDemand,
        SELL_TEXT,
    );
    assert!(r.args.contains(&("room".to_string(), 0)));
}

#[test]
fn licence_missing_is_no_licence() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    let policy = sim.context_mut().world.get_mut::<PolicyState>();
    let base = (good / QualityGrade::COUNT as i32) as usize;
    for row in 0..=policy.nation_count {
        policy.licensed[row * policy.base_good_count + base] = 1;
    }
    sim.context_mut()
        .world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 1);
    refused(
        SellGoods { good, quantity: 1 }.validate(sim.context()),
        RejectCode::NoLicence,
        "Selling this good here needs this nation's license.",
    );
}

#[test]
fn trade_while_travelling_is_travelling() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    set_coins(&mut sim, 1_000);
    let turn = sim.turn();
    let p = player(&mut sim);
    p.travel_destination = if p.node == 0 { 1 } else { 0 };
    p.arrival_turn = turn + 3;
    refused(
        buy(good).validate(sim.context()),
        RejectCode::Travelling,
        "Cannot trade while travelling.",
    );
}

#[test]
fn facility_purchase_short_of_cash_is_no_funds() {
    let mut sim = build_sample(&[]);
    let f = {
        let t = sim.world().get::<FacilityTable>();
        let db = &sim.context().services.database;
        (0..t.count())
            .find(|&i| {
                t.owner[i] == OWNER_NPC && !db.facilities[t.def_index[i] as usize].state_owned
            })
            .expect("a facility")
    };
    let price = {
        let ctx = sim.context();
        let refs = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        asking_price(&ctx.world, refs, f)
    };
    let node = sim.world().get::<FacilityTable>().node[f];
    let continent = nodes(&sim).continent[node as usize] as usize;
    let p = player(&mut sim);
    p.node = node;
    p.coins[continent] = price - 1;
    let cmd = BuyFacility {
        facility: f as i32,
        price,
        axis: 0,
    };
    refused(
        cmd.validate(sim.context()),
        RejectCode::NoFunds,
        "Not enough cash.",
    );
    player(&mut sim).coins[continent] = price;
    assert_eq!(cmd.validate(sim.context()), CommandResult::Ok);
}

static APPLIED: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
struct AlwaysRejected;

impl Command for AlwaysRejected {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Rejected(RejectReason::new(RejectCode::NoFunds, &[], "never"))
    }

    fn apply(&self, _: &mut SimContext) {
        APPLIED.store(true, Ordering::SeqCst);
    }
}

#[test]
fn rejected_variant_never_applies() {
    let mut sim = build_sample(&[]);
    let preview = sim.preview_queued(&AlwaysRejected);
    assert_eq!(
        preview.error,
        Some(RejectReason::new(RejectCode::NoFunds, &[], "never"))
    );
    sim.queue(Box::new(AlwaysRejected));
    let got = rejections(&mut sim);
    assert_eq!(
        got,
        vec![(RejectCode::NoFunds, Vec::new(), "never".to_string())]
    );
    assert!(!APPLIED.load(Ordering::SeqCst));
    assert!(sim.context().commands.applied_this_turn().is_empty());
}

#[test]
fn preview_and_dispatch_agree() {
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    let previewed = sim.preview(&buy(good)).reject().expect("refused");
    sim.queue(Box::new(buy(good)));
    let got = rejections(&mut sim);
    assert_eq!(got, vec![(previewed.code, previewed.args, previewed.text)]);
}

#[test]
fn preview_keeps_message() {
    // A coded refusal keeps its text in both previews.
    let mut sim = build_sample(&[]);
    let (good, _) = at_market(&mut sim);
    let refusal = sim.preview(&buy(good)).reject().expect("refused");
    assert_eq!(refusal.text, BUY_TEXT);
    let queued = sim.preview_queued(&buy(good)).error.expect("refused");
    assert_eq!(queued.wire(), refusal.wire());
    assert_eq!(queued.text, BUY_TEXT);
}
