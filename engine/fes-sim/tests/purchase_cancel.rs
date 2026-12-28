//! `CancelPurchase` (V44 Plan A Task 6): a purchase of the open input window is undone as if it
//! had never been made (D2: this turn only; D11: the whole receipt only).
use crate::common;

use common::banks::set_deposit;
use common::trade_market::{bank_market, market, market_with, Market};
use fes_core::DetRandom;
use fes_sim::agents::banks::BankState;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::groups::GroupTable;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::{ReceiptBook, ReceiptId, ReceiptStatus, Side};
use fes_sim::agents::trade_books::TradeBooks;
use fes_sim::agents::AgentTable;
use fes_sim::commands::trade::PurchaseCancelled;
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::TurnPipeline;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::merchant_exits::member_working_cash;
use fes_sim::{PlayerCommand, RejectCode, SimEventRecord};
use std::collections::BTreeMap;

fn cancel(m: &mut Market, receipt: ReceiptId) -> Result<(), RejectCode> {
    m.now(PlayerCommand::CancelPurchase { receipt }).map(|_| ())
}

/// Every saved section but the receipts themselves.
fn world(m: &Market) -> BTreeMap<String, Vec<u8>> {
    let sections = m.sim.world().sections_except(&["agents.receipts"]);
    sections.into_iter().map(|s| (s.key, s.bytes)).collect()
}

fn assert_same(a: &Market, b: &BTreeMap<String, Vec<u8>>) {
    for (key, bytes) in &world(a) {
        assert!(*bytes == b[key], "section {key} differs");
    }
}

fn status(m: &Market, id: ReceiptId) -> ReceiptStatus {
    let book = m.sim.world().get::<ReceiptBook>();
    book.get(id).unwrap().status
}

fn receipt_units(m: &Market, id: ReceiptId) -> i32 {
    let book = m.sim.world().get::<ReceiptBook>();
    book.get(id).unwrap().filled
}

fn last_receipt(m: &Market) -> ReceiptId {
    let book = m.sim.world().get::<ReceiptBook>();
    book.all().last().unwrap().id
}

fn withdrawals(m: &Market) -> Vec<i64> {
    let records = m.sim.world().journal.records().iter();
    let drawn = records.filter(|r| r.kind == TransferKind::Withdraw);
    drawn
        .filter(|r| matches!(r.payee, Account::Player(_)))
        .map(|r| r.amount)
        .collect()
}

/// A second seller's lot behind the first one's.
fn add_seller(m: &mut Market, units: i32) {
    let world = &mut m.sim.context_mut().world;
    let seller = world.get_mut::<GroupTable>().add_wholesaler(m.node);
    let markets = world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(m.cell, Account::Group(seller), units));
}

#[test]
fn cancel_refunds_and_restores_everything() {
    let mut m = market(4, 2);
    add_seller(&mut m, 4);
    let before = world(&m);
    // Part of the first lot; then the rest of it and part of the second; then the last units.
    for quantity in [1, 5, 8] {
        let id = m.buy(quantity);
        let (good, market) = (m.good, m.node);
        let command = PlayerCommand::CancelPurchase { receipt: id };
        let outcome = m.sim.apply_now(command, None).unwrap();
        assert_eq!(outcome.result, Ok(None));
        let event = outcome.events.iter().find_map(|e| match e {
            SimEventRecord::PurchaseCancelled(c) => Some(*c),
            _ => None,
        });
        let currency = m
            .sim
            .context()
            .services
            .get::<fes_sim::world::NodeTable>()
            .continent[market as usize];
        let expected = PurchaseCancelled {
            receipt: id,
            market,
            good,
            units: quantity,
            refund: i64::from(quantity) * 1_000,
            currency,
            turn: m.sim.turn(),
        };
        assert_eq!(event, Some(expected));
        assert_eq!(status(&m, id), ReceiptStatus::Cancelled);
        assert_same(&m, &before);
    }
}

#[test]
fn cancel_then_step_equals_step() {
    let setup = || {
        let mut m = bank_market(10_000, 100_000);
        let coins = &mut m.sim.context_mut().world.get_mut::<PlayerState>().coins;
        coins.fill(1_000);
        m
    };
    let (mut cancelled, mut idle) = (setup(), setup());
    cancelled.buy_from_deposit(3).unwrap();
    cancelled.reload();
    let id = last_receipt(&cancelled);
    cancel(&mut cancelled, id).unwrap();
    for _ in 0..2 {
        cancelled.step();
        idle.step();
        assert_eq!(
            cancelled.sim.world().journal.records(),
            idle.sim.world().journal.records()
        );
        assert_same(&cancelled, &world(&idle));
        assert!(
            statistics(&cancelled) == statistics(&idle),
            "the statistics differ"
        );
    }
}

/// The saved journal, bond evidence and other statistics, which are no world section.
fn statistics(m: &Market) -> Vec<u8> {
    let (_, sections) = fes_save::read_save(&m.sim.save()).unwrap();
    let mut found = sections
        .into_iter()
        .filter(|s| s.key == fes_save::STATISTICS_SECTION_KEY);
    found.next().expect("a statistics section").bytes
}

#[test]
fn cancel_next_turn_is_expired() {
    let mut m = market(10, 0);
    let id = m.buy(3);
    m.step();
    assert_eq!(cancel(&mut m, id), Err(RejectCode::WeekNotOpen));
    m.sim.open_week().unwrap().unwrap();
    assert_eq!(cancel(&mut m, id), Err(RejectCode::ReceiptExpired));
}

#[test]
fn cancel_twice_is_refused() {
    let mut m = market(10, 0);
    let id = m.buy(3);
    cancel(&mut m, id).unwrap();
    let after = m.sim.save();
    assert_eq!(cancel(&mut m, id), Err(RejectCode::ReceiptExpired));
    let unknown = ReceiptId(id.0 + 1);
    assert_eq!(cancel(&mut m, unknown), Err(RejectCode::ReceiptNotFound));
    assert_eq!(m.sim.save(), after);
}

#[test]
fn a_sale_receipt_is_not_cancelled() {
    let mut m = market(10, 3);
    m.sell(1).unwrap();
    let id = last_receipt(&m);
    assert_eq!(cancel(&mut m, id), Err(RejectCode::ReceiptExpired));
}

#[test]
fn cancel_resend_replays_the_first_answer() {
    let mut m = market(10, 0);
    let receipt = m.buy(3);
    let command = PlayerCommand::CancelPurchase { receipt };
    let first = m.sim.apply_now(command.clone(), Some(9)).unwrap();
    m.reload();
    let again = m.sim.apply_now(command, Some(9)).unwrap();
    assert!(again.replayed);
    assert_eq!((again.result, again.events), (first.result, first.events));
}

#[test]
fn cancel_while_part_in_warehouse_is_not_in_cart() {
    let mut m = market(10, 0);
    let (facility, warehouse) = m.warehouse();
    let before = world(&m);
    let id = m.buy(3);
    m.carry(facility, 1, true);
    assert_eq!(m.tagged(warehouse, id), 1);
    assert_eq!(cancel(&mut m, id), Err(RejectCode::ReceiptNotInCart));
    m.carry(facility, 1, false);
    cancel(&mut m, id).unwrap();
    assert_same(&m, &before);
}

/// `old` older units in the cart and one in a warehouse of the player's.
fn one_stored(old: i32) -> (Market, i32) {
    let mut m = market(10, old);
    let (facility, warehouse) = m.warehouse();
    let cargo = m.sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(warehouse, m.good, 1);
    (m, facility)
}

#[test]
fn cancel_forgets_units_that_arrived_behind_it() {
    let (mut bought, facility) = one_stored(2);
    let (mut idle, _) = one_stored(2);
    let id = bought.buy(3);
    bought.carry(facility, 1, false);
    let mut both = bought.copy();
    idle.carry(facility, 1, false);
    cancel(&mut bought, id).unwrap();
    assert_same(&bought, &world(&idle));
    // The same with another purchase still open behind them.
    both.buy(2);
    idle.buy(2);
    cancel(&mut both, id).unwrap();
    assert_same_goods(&both, &idle);
}

#[test]
fn cancel_leaves_no_trace_in_a_warehouse() {
    let (mut m, facility) = one_stored(0);
    let before = world(&m);
    let id = m.buy(3);
    m.carry(facility, 1, false);
    m.carry(facility, 3, true);
    m.carry(facility, 1, true);
    m.carry(facility, 3, false);
    cancel(&mut m, id).unwrap();
    assert_same(&m, &before);
}

/// The cargo alone: a purchase that stays open took other lots of the shelf.
fn assert_same_goods(a: &Market, b: &Market) {
    let lots = |m: &Market| -> Vec<_> {
        let lots = m.cargo().basis_lots();
        lots.map(|(holder, good, lot)| (holder, good, lot.units, lot.receipt.is_some()))
            .collect()
    };
    assert_eq!(lots(a), lots(b));
}

#[test]
fn cancel_keeps_the_order_of_the_other_goods() {
    for through_warehouse in [false, true] {
        let mut m = market(10, 0);
        let (facility, _) = m.warehouse();
        let goods = other_goods(&mut m, 2);
        let mut idle = m.copy();
        let id = m.buy(3);
        for &good in &goods {
            for market in [&mut m, &mut idle] {
                let buy = PlayerCommand::BuyGoods {
                    good,
                    quantity: 2,
                    pay_from_deposit: false,
                };
                market.now(buy).unwrap();
            }
        }
        if through_warehouse {
            m.carry(facility, 3, true);
            m.carry(facility, 3, false);
        }
        cancel(&mut m, id).unwrap();
        assert_same_goods(&m, &idle);
    }
}

/// Puts ten units of `count` further goods on the market's shelf.
fn other_goods(m: &mut Market, count: usize) -> Vec<i32> {
    let (node, first) = (m.node as usize, m.good);
    let world = &mut m.sim.context_mut().world;
    let seller = world.get_mut::<GroupTable>().add_wholesaler(m.node);
    let markets = world.get_mut::<MarketStore>();
    let mut goods = Vec::new();
    for good in (0..markets.good_weight.len() as i32).filter(|&g| g != first) {
        let Some(cell) = markets.try_find_cell(node, good) else {
            continue;
        };
        if goods.len() == count {
            break;
        }
        common::clear_market_cell(markets, cell);
        markets.price[cell] = 1_000;
        assert!(markets.consign_owned(cell, Account::Group(seller), 10));
        goods.push(good);
    }
    assert_eq!(goods.len(), count);
    goods
}

#[test]
fn cancel_after_withdraw_back_succeeds() {
    let mut m = market(10, 0);
    let (cell, node) = (m.cell, m.node);
    let shelf = |m: &Market| {
        let markets = m.sim.world().get::<MarketStore>();
        markets.quote_owned(cell, Account::Genesis, i32::MAX)
    };
    let before = (shelf(&m), m.coins(), m.bids());
    let id = m.buy(5);
    m.consign(2);
    assert_eq!(cancel(&mut m, id), Err(RejectCode::ReceiptNotInCart));
    m.withdraw(2);
    cancel(&mut m, id).unwrap();
    assert_eq!((shelf(&m), m.coins(), m.bids()), before);
    assert_eq!((m.in_cart(), m.node), (0, node));
}

#[test]
fn cancel_a_keeps_b() {
    let mut m = market(10, 0);
    let (a, b) = (m.buy(3), m.buy(4));
    cancel(&mut m, a).unwrap();
    assert_eq!((m.in_cart(), m.tagged(PLAYER_CART, b)), (4, 4));
    let mut loaded = m.copy();
    loaded.step();
    m.step();
    assert_eq!(m.sim.world_hash(), loaded.sim.world_hash());
    assert_eq!(status(&m, a), ReceiptStatus::Cancelled);
    assert_eq!(status(&m, b), ReceiptStatus::Closed);
    let book = m.sim.world().get::<ReceiptBook>();
    assert!(book.get(a).unwrap().legs.is_empty());
    let paid = |l: &&fes_sim::agents::receipts::SettlementLeg| l.kind == TransferKind::Purchase;
    let legs = &book.get(b).unwrap().legs;
    assert_eq!(legs.iter().find(paid).unwrap().amount, 4_000);
}

#[test]
fn deposit_funded_cancel() {
    let mut m = bank_market(10_000, 100_000);
    let before = world(&m);
    m.buy_from_deposit(3).unwrap();
    let id = last_receipt(&m);
    cancel(&mut m, id).unwrap();
    assert_same(&m, &before);
    m.step();
    assert!(withdrawals(&m).is_empty());
}

#[test]
fn two_deposit_buys_cancelled_both_orders() {
    for first_to_go in [0, 1] {
        let mut m = bank_market(10_000, 100_000);
        let before = world(&m);
        m.buy_from_deposit(3).unwrap();
        m.buy_from_deposit(4).unwrap();
        for id in [first_to_go, 1 - first_to_go] {
            cancel(&mut m, ReceiptId(id)).unwrap();
        }
        assert_same(&m, &before);
        assert_eq!(m.buy_from_deposit(10), Ok(10));
    }
}

#[test]
fn cancel_survives_save_load() {
    let mut live = market(10, 2);
    let id = live.buy(3);
    cancel(&mut live, id).unwrap();
    let mut loaded = live.copy();
    assert_eq!(status(&loaded, id), ReceiptStatus::Cancelled);
    live.step();
    loaded.step();
    assert_eq!(live.sim.world_hash(), loaded.sim.world_hash());
}

#[test]
fn cancel_releases_deposit_budget() {
    let mut m = bank_market(3_000, 0);
    assert_eq!(m.buy_from_deposit(2), Ok(2));
    assert_eq!(m.buy_from_deposit(2), Ok(1), "1,000 of the deposit is left");
    assert!(m.buy_from_deposit(1).is_err());
    cancel(&mut m, ReceiptId(0)).unwrap();
    m.reload();
    assert_eq!(m.copy().buy_from_deposit(5), Ok(2), "a budget of 2,000");
    m.step();
    assert_eq!(withdrawals(&m), [1_000]);
}

#[test]
fn escrow_deposit_cancel_after_load() {
    let mut m = bank_market(10_000, 100_000);
    let before = world(&m);
    let posted = m.sim.world().journal.records().len();
    m.buy_from_deposit(3).unwrap();
    assert_eq!(m.sim.world().journal.records().len(), posted);
    m.reload();
    cancel(&mut m, ReceiptId(0)).unwrap();
    assert!(withdrawals(&m).is_empty());
    assert_same(&m, &before);
}

#[test]
fn u1_after_cancel() {
    let mut m = market(10, 1);
    let before = m.bids();
    let id = m.buy(4);
    cancel(&mut m, id).unwrap();
    assert_eq!(m.bids(), before);

    // A full shelf: the bought unit's place stays taken, so the cancel fits.
    let cell = m.cell;
    let markets = m.sim.context_mut().world.get_mut::<MarketStore>();
    let owner = markets.quote_owned(cell, Account::Genesis, 1)[0].owner;
    let units = i32::MAX - markets.owned_units(cell) - markets.stock[cell];
    assert!(markets.consign_owned(cell, owner, units));
    let id = m.buy(1);
    assert!(m.try_consign(1).is_err());
    cancel(&mut m, id).unwrap();
    assert!(m.try_consign(1).is_err());
    let markets = m.sim.world().get::<MarketStore>();
    assert_eq!(markets.owned_units(cell) + markets.stock[cell], i32::MAX);
    m.step();
    assert!(m.bids().is_empty(), "the full shelf survives the week");
}

fn books(m: &Market) -> BTreeMap<Account, i64> {
    Account::balances(m.sim.world()).collect()
}

/// The coins of every continent.
fn money(m: &Market) -> Vec<i64> {
    (0..common::continent_count(&m.sim))
        .map(|continent| common::continent_money(&m.sim, continent))
        .collect()
}

/// Tops the cell up to a few lots of different sellers and gives the player some old cargo.
fn restock(m: &mut Market, sellers: &[i32]) {
    let cell = m.cell;
    let world = &mut m.sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    common::clear_market_cell(markets, cell);
    markets.price[cell] = 1_000;
    for &seller in sellers {
        assert!(markets.consign_owned(cell, Account::Group(seller), 4));
    }
    let cargo = world.get_mut::<CargoTable>();
    let held = cargo.quantity_of(PLAYER_CART, m.good);
    cargo.change(PLAYER_CART, m.good, 3 - held);
}

/// The week closes. The dealers need all their coins, so none go to their markets at a quarter's
/// end: only trades and top-ups move coins here.
fn closing_window(m: &mut Market) {
    let books = m.sim.context_mut().world.get_mut::<TradeBooks>();
    books.bought_coins.fill(1_000_000_000);
    TurnPipeline::new(Vec::new())
        .advance(m.sim.context_mut())
        .unwrap();
}

/// What the recorded trades of `turn` did to every account, from the fills and the sale legs.
fn expected_books(m: &Market, before: &BTreeMap<Account, i64>) -> BTreeMap<Account, i64> {
    let mut books = before.clone();
    let mut pay = |from, to, amount| {
        *books.entry(from).or_default() -= amount;
        *books.entry(to).or_default() += amount;
    };
    let turn = m.sim.turn();
    let book = m.sim.world().get::<ReceiptBook>();
    for receipt in book.all().filter(|r| r.turn == turn) {
        if receipt.status == ReceiptStatus::Cancelled {
            continue;
        }
        if receipt.side == Side::Sell {
            receipt
                .legs
                .iter()
                .for_each(|l| pay(l.from, l.to, l.amount));
            continue;
        }
        let buyer = receipt.escrow.as_ref().unwrap().order.buyer;
        if let Some((custody, drawn)) = receipt.escrow.as_ref().unwrap().deposit {
            pay(custody, buyer, drawn);
        }
        for fill in &receipt.fills {
            let value = i64::from(fill.units) * i64::from(fill.unit_price);
            pay(buyer, fill.source.unwrap().owner, value);
        }
    }
    books
}

/// The coins companies gave their own members when the week closed: at most what each lacked of
/// its working cash.
fn add_top_ups(m: &Market, earlier: usize, books: &mut BTreeMap<Account, i64>) {
    let (world, records) = (m.sim.world(), m.sim.world().journal.records().iter());
    let closing = records.skip(earlier);
    for record in closing.filter(|r| r.kind == TransferKind::InternalFunding) {
        let Account::Merchant(row) = record.payee else {
            panic!("{record:?}");
        };
        let company = world.get::<AgentTable>().group[row as usize];
        assert_eq!(record.payer, Account::Group(company));
        *books.entry(record.payer).or_default() -= record.amount;
        let cash = books.entry(record.payee).or_default();
        let lacked = member_working_cash(m.sim.context(), row) - *cash;
        assert!(
            (1..=lacked).contains(&record.amount),
            "{lacked}: {record:?}"
        );
        *cash += record.amount;
    }
}

/// One random action; returns the receipt of a purchase.
fn act(m: &mut Market, rng: &mut DetRandom, sells: bool) -> Option<ReceiptId> {
    let quantity = 1 + rng.next_int(5);
    match rng.next_int(if sells { 5 } else { 2 }) {
        0 => m.buy_from_deposit(quantity).is_ok(),
        1 => {
            let good = m.good;
            let pay_from_deposit = false;
            m.now(PlayerCommand::BuyGoods {
                good,
                quantity,
                pay_from_deposit,
            })
            .is_ok()
        }
        2 => return m.sell(quantity).ok().and(None),
        3 => return m.try_consign(quantity).ok().and(None),
        _ => {
            let good = m.good;
            let _ = m.now(PlayerCommand::WithdrawConsignment { good, quantity });
            return None;
        }
    }
    .then(|| last_receipt(m))
}

fn property_market() -> (Market, Vec<i32>, DetRandom) {
    let mut m = bank_market(6_000, 1_000_000);
    let groups = m.sim.context_mut().world.get_mut::<GroupTable>();
    let sellers = (0..3).map(|_| groups.add_wholesaler(m.node)).collect();
    (m, sellers, DetRandom::new(44))
}

#[test]
fn window_property_cancelling_every_buy_equals_no_buy() {
    let (mut m, sellers, mut rng) = property_market();
    let nation = m.nation();
    for window in 0..500 {
        restock(&mut m, &sellers);
        let world_now = &mut m.sim.context_mut().world;
        set_deposit(world_now.get_mut::<BankState>(), nation, 6_000);
        world_now.get_mut::<PlayerState>().coins.fill(3_500);
        let before = world(&m);
        let mut bought = Vec::new();
        for _ in 0..=rng.next_int(5) {
            bought.extend(act(&mut m, &mut rng, false));
        }
        while !bought.is_empty() {
            let id = bought.swap_remove(rng.next_int(bought.len() as i32) as usize);
            assert_eq!(cancel(&mut m, id), Ok(()), "window {window}");
        }
        assert_same(&m, &before);
        closing_window(&mut m);
        m.sim.open_week().unwrap().unwrap();
    }
}

#[test]
fn window_property_mixed_trades_settle_as_recorded() {
    let (mut m, sellers, mut rng) = property_market();
    let mut seen = [0; 3];
    for window in 0..500 {
        restock(&mut m, &sellers);
        let (start, coins) = (books(&m), money(&m));
        let mut bought = Vec::new();
        for _ in 0..8 {
            if !bought.is_empty() && rng.next_int(3) == 0 {
                let id = bought[rng.next_int(bought.len() as i32) as usize];
                let whole = m.tagged(PLAYER_CART, id) == receipt_units(&m, id);
                let expected = whole.then_some(()).ok_or(RejectCode::ReceiptNotInCart);
                assert_eq!(cancel(&mut m, id), expected, "window {window}");
                seen[usize::from(whole)] += 1;
                bought.retain(|&b| b != id || !whole);
            } else {
                bought.extend(act(&mut m, &mut rng, true));
            }
        }
        let book = m.sim.world().get::<ReceiptBook>();
        let turn = m.sim.turn();
        seen[2] += book
            .all()
            .filter(|r| r.turn == turn && r.side == Side::Sell)
            .count();
        let mut expected = expected_books(&m, &start);
        let nation = m.nation();
        let deposit = |m: &Market| m.sim.world().get::<BankState>().player_deposit[nation];
        let left = deposit(&m) - book.reserved_deposit(Account::NationalCustody(nation as i32));
        let earlier = m.sim.world().journal.records().len();
        closing_window(&mut m);
        add_top_ups(&m, earlier, &mut expected);
        assert_eq!(books(&m), expected, "window {window}");
        assert_eq!(deposit(&m), left, "window {window}");
        assert_eq!(money(&m), coins, "window {window}");
        m.sim.open_week().unwrap().unwrap();
    }
    // (cancels refused for units on the shelf, cancels, sales): none of them is rare.
    assert!(seen.iter().all(|&n| n > 50), "{seen:?}");
}

#[test]
fn commissioned_market_cancel_leaves_no_charge() {
    let config = [
        "market.commission_permille,40",
        "market.storage_permille_per_week,15",
    ];
    let setup = || {
        let mut m = market_with(&config, 0, 0);
        add_seller(&mut m, 10);
        m
    };
    let (mut cancelled, mut idle) = (setup(), setup());
    let id = cancelled.buy(7);
    cancel(&mut cancelled, id).unwrap();
    cancelled.step();
    idle.step();
    assert_same(&cancelled, &world(&idle));
}
