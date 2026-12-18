//! Trade receipts (V44 Plan A Task 2): every player trade writes a saved receipt with its fills
//! and the journal postings made while it settled; the public view shows the player's own amounts.
use crate::common;

use common::{build_sample, clear_market_cell, market_seller};
use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;
use fes_save::{read_save, write_save};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::groups::GroupTable;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::{
    Escrow, ReceiptBook, ReceiptId, ReceiptStatus, Side, TradeReceipt,
};
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::economy::{
    quote_market_order, HouseholdCash, MarketOrder, MarketOrderQuote, MarketStore,
};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Command, CommandResult, RejectCode, SimEventRecord, Simulation};
use std::collections::BTreeMap;

fn player(sim: &mut Simulation) -> &mut PlayerState {
    sim.context_mut().world.get_mut::<PlayerState>()
}

fn book(sim: &Simulation) -> &ReceiptBook {
    sim.world().get::<ReceiptBook>()
}

fn receipts(sim: &Simulation) -> Vec<TradeReceipt> {
    book(sim).all().cloned().collect()
}

/// The player at the first market, price 1, plenty of coins, the shelf cleared: (good, cell).
fn empty_market(sim: &mut Simulation) -> (i32, usize) {
    let n = sim.context().services.get::<NodeTable>().count() as i32;
    let node = {
        let m = sim.world().get::<MarketStore>();
        (0..n)
            .find(|&x| m.market_cell_count[x as usize] > 0)
            .expect("a market")
    };
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = m.market_cell_start[node as usize] as usize;
    m.price[cell] = 1;
    clear_market_cell(m, cell);
    let good = m.cell_good[cell];
    player(sim).node = node;
    player(sim).coins.iter_mut().for_each(|c| *c = 1_000);
    (good, cell)
}

fn node_of(sim: &Simulation) -> i32 {
    sim.world().get::<PlayerState>().node
}

/// The player's local coin account.
fn local(sim: &Simulation) -> Account {
    let nodes = sim.context().services.get::<NodeTable>();
    Account::Player(nodes.continent[node_of(sim) as usize])
}

fn second_seller(sim: &mut Simulation) -> Account {
    let node = node_of(sim);
    Account::Group(
        sim.context_mut()
            .world
            .get_mut::<GroupTable>()
            .add_wholesaler(node),
    )
}

fn stock(sim: &mut Simulation, cell: usize, owner: Account, units: i32) {
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    assert!(m.consign_owned(cell, owner, units));
}

fn buy(good: i32, quantity: i32) -> BuyGoods {
    BuyGoods {
        good,
        quantity,
        pay_from_deposit: false,
    }
}

fn apply(sim: &mut Simulation, cmd: &dyn Command) {
    assert_eq!(cmd.validate(sim.context()), CommandResult::Ok);
    cmd.apply(sim.context_mut());
}

fn balances(sim: &Simulation) -> BTreeMap<Account, i64> {
    Account::balances(sim.world()).collect()
}

/// A funded dealer at a hamlet market and one unit of produce in the cart.
fn dealer_market(cash: i64) -> (Simulation, SellGoods) {
    use fes_core::QualityGrade;
    use fes_sim::agents::groups::KIND_WHOLESALER;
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
    ctx.world.get_mut::<HouseholdCash>().cash.fill(500);
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 3);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    markets.good_base_demand[good as usize] = 100;
    markets.good_base_price[good as usize] = 10;
    markets.price[cell] = 10;
    clear_market_cell(markets, cell);
    (sim, SellGoods { good, quantity: 3 })
}

#[test]
fn buy_split_over_two_sellers_has_two_fills() {
    let mut sim = build_sample(&[]);
    let (good, cell) = empty_market(&mut sim);
    let node = node_of(&sim) as usize;
    let a = market_seller(&mut sim, node);
    let b = second_seller(&mut sim);
    stock(&mut sim, cell, a, 3);
    stock(&mut sim, cell, b, 3);
    apply(&mut sim, &buy(good, 5));
    let r = receipts(&sim);
    assert_eq!(r.len(), 1);
    let r = &r[0];
    assert_eq!((r.side, r.requested, r.filled), (Side::Buy, 5, 5));
    assert_eq!(r.status, ReceiptStatus::Closed);
    let owners: Vec<_> = r.fills.iter().map(|f| f.source.unwrap().owner).collect();
    assert_eq!(owners, [a, b]);
    assert_eq!(
        r.fills.iter().map(|f| f.units).collect::<Vec<_>>(),
        [3, 2]
    );
    assert!(r.fills.iter().all(|f| f.cell == cell && f.unit_price == 1));
}

#[test]
fn sell_over_unequal_bids_has_one_fill_per_bid() {
    let (mut sim, sale) = dealer_market(10_000);
    sim.queue(Box::new(sale));
    let report = sim.step().expect("step");
    let traded: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::GoodsTraded(t) if !t.bought && t.filled > 0 => {
                Some((t.filled, t.price))
            }
            _ => None,
        })
        .collect();
    let r = receipts(&sim);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].side, Side::Sell);
    assert!(!traded.is_empty());
    assert_eq!(
        r[0].fills
            .iter()
            .map(|f| (f.units, f.unit_price))
            .collect::<Vec<_>>(),
        traded
    );
    assert!(r[0].fills.iter().all(|f| f.source.is_none()));
}

#[test]
fn receipt_legs_sum_to_cash_change() {
    let mut sim = build_sample(&[]);
    let (good, cell) = empty_market(&mut sim);
    let node = node_of(&sim) as usize;
    let seller = market_seller(&mut sim, node);
    stock(&mut sim, cell, seller, 4);
    let before = balances(&sim);
    apply(&mut sim, &buy(good, 4));
    let after = balances(&sim);
    let r = &receipts(&sim)[0];
    let mut flow = BTreeMap::<Account, i64>::new();
    for leg in &r.legs {
        *flow.entry(leg.to).or_default() += leg.amount;
        *flow.entry(leg.from).or_default() -= leg.amount;
    }
    assert!(!flow.is_empty());
    for (account, delta) in flow {
        let was = before.get(&account).copied().unwrap_or(0);
        let now = after.get(&account).copied().unwrap_or(0);
        assert_eq!(now - was, delta, "{account:?}");
    }
}

#[test]
fn commission_and_storage_recorded() {
    let mut sim = build_sample(&[
        "market.commission_permille,20",
        "market.storage_permille_per_week,15",
    ]);
    let (good, cell) = empty_market(&mut sim);
    let node = node_of(&sim) as usize;
    market_seller(&mut sim, node); // the operator
    let seller = second_seller(&mut sim);
    sim.context_mut().world.get_mut::<MarketStore>().price[cell] = 50;
    stock(&mut sim, cell, seller, 4);
    let quote = quote_market_order(
        sim.context(),
        MarketOrder {
            buyer: local(&sim),
            cell,
            units: 4,
            limit: 50,
        },
    )
    .expect("quote");
    apply(&mut sim, &buy(good, 4));
    let r = &receipts(&sim)[0];
    let sum = |kind| -> i64 {
        r.legs
            .iter()
            .filter(|l| l.kind == kind)
            .map(|l| l.amount)
            .sum()
    };
    assert!(quote.commission > 0);
    assert_eq!(sum(TransferKind::MarketCommission), quote.commission);
    assert_eq!(sum(TransferKind::StorageFee), quote.storage);
}

#[test]
fn exchange_leg_recorded() {
    // Player trades are in local coin only (buy: `pair.0 == pair.1`; sale bids pay in their own
    // continent), so no player trade path pays an FX fee: local buys and sells carry none.
    let mut sim = build_sample(&[]);
    let (good, cell) = empty_market(&mut sim);
    let node = node_of(&sim) as usize;
    let seller = market_seller(&mut sim, node);
    stock(&mut sim, cell, seller, 2);
    let quote = quote_market_order(
        sim.context(),
        MarketOrder {
            buyer: local(&sim),
            cell,
            units: 2,
            limit: 1,
        },
    )
    .expect("quote");
    assert_eq!(quote.exchange_fee, 0);
    apply(&mut sim, &buy(good, 2));
    let (mut sold, sale) = dealer_market(10_000);
    apply(&mut sold, &sale);
    for r in receipts(&sim).iter().chain(&receipts(&sold)) {
        assert!(r.legs.iter().all(|l| l.kind != TransferKind::FxFee));
    }
}

#[test]
fn natural_older_cargo_sale_succeeds() {
    // §8 control: cargo held from before, sold to a funded dealer, settles and leaves a receipt.
    let (mut sim, sale) = dealer_market(10_000);
    let coins_before: i64 = sim.world().get::<PlayerState>().coins.iter().sum();
    apply(&mut sim, &sale);
    let r = &receipts(&sim)[0];
    assert!(r.filled > 0);
    let coins_after: i64 = sim.world().get::<PlayerState>().coins.iter().sum();
    assert!(coins_after > coins_before);
}

#[test]
fn no_demand_control_is_refused() {
    // §2-R: seed 1 starts at turn 26 on node 18, where good 4 has no resale room.
    let mut sim = common::build(&FileDataSource::new(free_data_dir()), 1);
    sim.context_mut()
        .world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, 4, 1);
    let sale = SellGoods {
        good: 4,
        quantity: 1,
    };
    let r = sale.validate(sim.context()).reject().expect("refused");
    assert_eq!(r.code, RejectCode::NoDemand);
    assert!(receipts(&sim).is_empty());
}

#[test]
fn preview_does_not_issue_ids() {
    let mut sim = build_sample(&[]);
    let (good, cell) = empty_market(&mut sim);
    let node = node_of(&sim) as usize;
    let seller = market_seller(&mut sim, node);
    stock(&mut sim, cell, seller, 4);
    let preview = sim.preview_queued(&buy(good, 2));
    assert_eq!(preview.error, None);
    assert_eq!(preview.trades.len(), 1);
    assert!(receipts(&sim).is_empty());
    sim.queue(Box::new(buy(good, 2)));
    sim.step().expect("step");
    assert_eq!(
        receipts(&sim).iter().map(|r| r.id).collect::<Vec<_>>(),
        [ReceiptId(0)]
    );
}

fn reloaded(sim: &Simulation, bytes: &[u8]) -> Result<Simulation, fes_sim::SimError> {
    let services = &sim.context().services;
    Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        bytes,
    )
}

fn traded_sim() -> Simulation {
    let mut sim = build_sample(&[]);
    let (good, cell) = empty_market(&mut sim);
    let node = node_of(&sim) as usize;
    let seller = market_seller(&mut sim, node);
    stock(&mut sim, cell, seller, 4);
    apply(&mut sim, &buy(good, 3));
    sim
}

#[test]
fn receipts_survive_save_and_load() {
    let sim = traded_sim();
    let loaded = reloaded(&sim, &sim.save()).expect("load");
    assert_eq!(receipts(&loaded), receipts(&sim));
    assert_eq!(receipts(&loaded).len(), 1);
}

#[test]
fn corrupt_receipt_section_is_rejected_on_load() {
    let sim = traded_sim();
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let s = sections
        .iter_mut()
        .find(|s| s.key == "agents.receipts")
        .expect("receipt section");
    // The first receipt's side tag follows next (8), count (4), id (8), no request (1), three i32s.
    s.bytes[8 + 4 + 8 + 1 + 12] = 9;
    assert!(reloaded(&sim, &write_save(&header, &sections)).is_err());
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let s = sections
        .iter_mut()
        .find(|s| s.key == "agents.receipts")
        .unwrap();
    s.bytes.push(0);
    assert!(reloaded(&sim, &write_save(&header, &sections)).is_err());
}

#[test]
fn receipt_view_hides_counterparty() {
    let sim = traded_sim();
    let id = receipts(&sim)[0].id;
    let view = fes_sim::views::receipt(&sim, id).expect("view");
    assert_eq!((view.side, view.filled, view.gross), (Side::Buy, 3, 3));
    assert_eq!(view.net, -3);
    assert_eq!(view.basis.map(|b| b.0), Some(3));
    assert_eq!(view.wallet.iter().map(|w| w.1).sum::<i64>(), -3);
    assert_eq!(view.status, ReceiptStatus::Closed);
    let text = format!("{view:?}");
    assert!(!text.contains("Group") && !text.contains("Households"), "{text}");
    assert!(fes_sim::views::receipt(&sim, ReceiptId(99)).is_none());
}

#[test]
fn escrow_round_trips() {
    let mut sim = traded_sim();
    let mut with_escrow = receipts(&sim)[0].clone();
    let fill = with_escrow.fills[0].source.unwrap();
    with_escrow.escrow = Some(Escrow {
        order: MarketOrder {
            buyer: Account::Player(0),
            cell: with_escrow.fills[0].cell,
            units: 3,
            limit: 1,
        },
        quote: MarketOrderQuote {
            fills: vec![fill],
            unfilled: 0,
            unit_price: 1,
            gross: 3,
            commission: 0,
            storage: 0,
            buyer_currency: 0,
            market_currency: 0,
            buyer_debit: 3,
            exchange_fee: 0,
        },
        coins: vec![(0, 2)],
        deposit: Some((0, 1)),
    });
    with_escrow.status = ReceiptStatus::Open;
    sim.context_mut()
        .world
        .get_mut::<ReceiptBook>()
        .replace_for_tests(with_escrow.clone());
    let loaded = reloaded(&sim, &sim.save()).expect("load");
    assert_eq!(receipts(&loaded), vec![with_escrow]);
    assert_eq!(receipts(&traded_sim())[0].escrow, None);
}
