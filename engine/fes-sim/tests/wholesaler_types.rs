//! What a dealer pays by its type, how it answers a bad quarter, and that its books are the
//! journal's (dispositions design 7.5).
use crate::common;

use common::{assert_conserved, assert_saved_and_loaded, build_sample, clear_market_cell};
use fes_core::QualityGrade;
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::groups::KIND_WHOLESALER;
use fes_sim::agents::trade_books::{margin_permille, TradeBooks};
use fes_sim::agents::ventures::VentureSystem;
use fes_sim::agents::{CargoTable, GroupTable, NobleState, PlayerState, VentureTable};
use fes_sim::commands::trade::SellGoods;
use fes_sim::economy::markets::{dealer_margin, dealer_offer};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::eras::set_base_price;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{views, Simulation, System, TierSchedule};

const THIN: u8 = 0;
const STOCK: u8 = 1;

fn is_dealer(sim: &Simulation, group: i32) -> bool {
    sim.world().get::<GroupTable>().kind[group as usize] == KIND_WHOLESALER
}

/// The first dealer of `node`, of the given type and with coins to buy.
fn dealer_of(sim: &mut Simulation, node: i32, style: u8) -> i32 {
    let Account::Group(dealer) = common::market_seller(sim, node as usize) else {
        unreachable!()
    };
    let world = &mut sim.context_mut().world;
    world.get_mut::<GroupTable>().cash[dealer as usize] = 1_000_000;
    world.get_mut::<Dispositions>().set_style(dealer, style);
    dealer
}

/// An empty shelf at `price` with households who want its good and can pay.
fn want(sim: &mut Simulation, node: i32, cell: usize, price: i32) {
    let world = &mut sim.context_mut().world;
    let payer = Account::Households(node).node(world) as usize;
    let homes = world.get_mut::<HouseholdCash>();
    homes.cash[payer] = 10_000_000;
    homes.pending_units[cell] = 100;
    let markets = world.get_mut::<MarketStore>();
    clear_market_cell(markets, cell);
    set_base_price(markets, markets.cell_good[cell], price);
    markets.price[cell] = price;
}

fn margin_now(sim: &Simulation, dealer: i32) -> i64 {
    let rules = &sim.context().services.database.config.dispositions;
    margin_permille(sim.world(), rules, dealer)
}

#[test]
fn the_type_sets_the_margin() {
    let mut sim = build_sample(&[]);
    let node = sim.world().get::<PlayerState>().node;
    let mut asked = |style| {
        let dealer = dealer_of(&mut sim, node, style);
        margin_now(&sim, dealer)
    };
    let (thin, stock) = (asked(THIN), asked(STOCK));
    assert_eq!((thin, stock), (20, 80));
    assert_eq!(dealer_offer(10_000, thin), 9_800);
    assert_eq!(dealer_offer(10_000, stock), 9_200);
    assert_eq!(dealer_offer(1_000, thin), 900, "never under one gold");
    assert_eq!(dealer_margin(10_001, thin), 201, "rounded up");
    assert_eq!((dealer_offer(50, stock), dealer_offer(0, stock)), (0, 0));
    assert_eq!(dealer_offer(10_000, 0), 9_900, "without a type");
}

/// The player's sale at 10_000 a unit: what the screen shows and what the sale pays.
fn player_quote(style: u8) -> (i32, i32) {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    let goods = &ctx.services.database;
    let good = goods.try_get_good("produce", QualityGrade::Mid).unwrap().0;
    ctx.world.get_mut::<PlayerState>().node = node;
    let cart = ctx.world.get_mut::<CargoTable>();
    cart.change(PLAYER_CART, good, 1);
    let markets = ctx.world.get::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    dealer_of(&mut sim, node, style);
    want(&mut sim, node, cell, 10_000);
    let quote = sim.preview_queued(&SellGoods { good, quantity: 1 });
    assert_eq!(quote.error, None);
    (
        views::sell_offer(sim.context(), 10_000),
        quote.trades[0].price,
    )
}

/// What the dealer at a venture's port pays for a unit of its cargo at 10_000.
fn venture_sale(style: u8) -> i64 {
    let mut sim = build_sample(&[]);
    sim.context_mut().schedule = TierSchedule::every_turn();
    let port = sim.world().get::<VentureTable>().port[0];
    let markets = sim.world().get::<MarketStore>();
    let cell = markets.market_cell_start[port as usize] as usize;
    let good = markets.cell_good[cell];
    dealer_of(&mut sim, port, style);
    want(&mut sim, port, cell, 10_000);
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let voyages = ctx.world.get_mut::<VentureTable>();
    voyages.sail_until.fill(i32::MAX);
    voyages.sail_until[0] = turn;
    (voyages.good[0], voyages.units[0], voyages.lost[0]) = (good, 4, 0);
    voyages.proceeds[0] = 0;
    voyages.cargo_source[0] = voyages.far[0] + 1;
    VentureSystem.execute(ctx).unwrap();
    let sale = ctx.world.journal.goods().last().unwrap();
    assert_eq!((sale.seller, sale.qty), (Account::Venture(0), 4));
    sale.value / sale.qty
}

#[test]
fn every_path_to_the_dealer_asks_the_same_margin() {
    for (style, offer) in [(THIN, 9_800), (STOCK, 9_200)] {
        assert_eq!(player_quote(style), (offer, offer), "the player's sale");
        assert_eq!(venture_sale(style), i64::from(offer), "a venture's cargo");
    }
}

/// The year's receipts of the dealer's nation, the nobles' coins, and what the dealer's account of
/// the quarter shows as paid in tax and to the households.
fn after_payout(sim: &Simulation, dealer: i32) -> [i64; 4] {
    let node = sim.world().get::<GroupTable>().node[dealer as usize];
    let services = &sim.context().services;
    let (nodes, seats) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let nation = seats.nation_of(nodes, node) as usize;
    let quarter = sim.world().stats_history.quarters.back().unwrap();
    let paid = |kind| {
        let accounts = quarter.by_group[dealer as usize].by_node.values();
        accounts
            .filter_map(|flows| flows.cash_paid.get(&kind))
            .sum()
    };
    [
        common::fiscal::fiscal(sim).receipts_year[nation],
        sim.world().get::<NobleState>().cash.iter().sum(),
        paid(TransferKind::Tax),
        paid(TransferKind::Dividend),
    ]
}

#[test]
fn a_payout_is_in_the_week_s_receipts_and_in_the_dealer_s_account() {
    let mut sim = build_sample(&[]);
    let node = sim.world().get::<PlayerState>().node;
    let dealer = dealer_of(&mut sim, node, THIN);
    for _ in 0..12 {
        sim.step().unwrap();
    }
    sim.context_mut().world.get_mut::<GroupTable>().cash[dealer as usize] = 1_000_000;
    // The same week twice: once the dealer needs all its coins, once none.
    let last_week = |bought_coins: i64| {
        let services = &sim.context().services;
        let (db, map) = (&services.database, &services.map);
        let mut sim = Simulation::load((**db).clone(), (**map).clone(), &sim.save()).unwrap();
        let books = sim.context_mut().world.get_mut::<TradeBooks>();
        books.bought[dealer as usize] += 1;
        books.bought_coins[dealer as usize] = bought_coins;
        sim.step().unwrap();
        after_payout(&sim, dealer)
    };
    let (kept, paid) = (last_week(1_000_000_000), last_week(0));
    assert_eq!(kept[2..], [0, 0]);
    let [receipts, nobles, tax, homes] = std::array::from_fn(|i| paid[i] - kept[i]);
    assert!(tax > 0 && homes > tax, "tax {tax}, households {homes}");
    assert_eq!(receipts, tax - nobles, "the state's part, in the same week");
}

#[test]
fn the_books_are_the_journals_and_come_back_from_a_save() {
    let mut sim = common::build(&common::free_config(&[]), 42);
    for _ in 0..5 {
        sim.step().unwrap();
    }
    let mut units = vec![0; sim.world().get::<GroupTable>().count()];
    let mut coins = units.clone();
    for sale in sim.world().journal.goods() {
        if let Account::Group(buyer) = sale.buyer {
            if is_dealer(&sim, buyer) {
                units[buyer as usize] += sale.qty;
                coins[buyer as usize] += sale.value;
            }
        }
    }
    let books = sim.world().get::<TradeBooks>();
    assert!(units.iter().any(|&units| units > 0), "nobody sold");
    assert_eq!((&books.bought, &books.bought_coins), (&units, &coins));
    assert_saved_and_loaded(&sim);
    for _ in 5..14 {
        sim.step().unwrap();
        assert_conserved(&sim, "the dealers' quarter");
    }
    let books = sim.world().get::<TradeBooks>();
    let last_quarter = books.bought_before.iter().zip(&units);
    assert!(last_quarter.clone().all(|(before, five)| before >= five));
    assert_saved_and_loaded(&sim);
}
