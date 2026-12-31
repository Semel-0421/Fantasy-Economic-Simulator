//! Deferred counterparty settlement (V44 Plan A Task 5): an immediate purchase moves the goods and
//! parks the player's funds; the seller, the operator and the bank are paid when `step` closes the
//! window, exactly as a queued purchase pays them. The sale-room rule is U1.
use crate::common;

use common::trade_market::{bank_market, market, market_with, Market};
use fes_sim::agents::banks::BankState;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::groups::{GroupTable, KIND_WHOLESALER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::{ReceiptBook, ReceiptId, ReceiptStatus};
use fes_sim::commands::bank::BankTransfer;
use fes_sim::commands::trade::BuyGoods;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::error::SimError;
use fes_sim::pipeline::{SimPhase, System, TurnPipeline};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{Command, RejectCode, SimContext};

/// Sections an immediate purchase may change before the window closes.
const GOODS_AND_PURSE: [&str; 4] = [
    "agents.cargo",
    "agents.player",
    "agents.receipts",
    "economy.markets",
];

const CHARGES: [&str; 2] = [
    "market.commission_permille,40",
    "market.storage_permille_per_week,15",
];

/// A market that charges its sellers; the shelf's owner is not the operator.
fn charged() -> Market {
    let mut m = market_with(&CHARGES, 0, 0);
    let world = &mut m.sim.context_mut().world;
    let seller = world.get_mut::<GroupTable>().add_wholesaler(m.node);
    let markets = world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(m.cell, Account::Group(seller), 10));
    m
}

fn assert_same_world(a: &Market, b: &Market) {
    let sections = |m: &Market| m.sim.world().sections_except(&[]);
    for (x, y) in sections(a).iter().zip(&sections(b)) {
        assert!(x.bytes == y.bytes, "section {} differs", x.key);
    }
    assert_eq!(
        a.sim.world().journal.records(),
        b.sim.world().journal.records()
    );
}

fn queue_buy(m: &mut Market, quantity: i32, pay_from_deposit: bool) {
    let good = m.good;
    m.sim.queue(Box::new(BuyGoods {
        good,
        quantity,
        pay_from_deposit,
    }));
}

/// The player's deposit, the coins in custody and the state's own coins.
fn account(m: &Market) -> (i64, i64, i64) {
    let (nation, world) = (m.nation(), m.sim.world());
    let bank = world.get::<BankState>();
    (
        bank.player_deposit[nation],
        bank.national_custody[nation],
        bank.reserve[nation],
    )
}

/// `bank_market` with the player's company, which the national bank serves.
fn client_market(deposit: i64, reserve: i64) -> Market {
    let mut m = bank_market(deposit, reserve);
    common::banks::found_player_company(&mut m.sim);
    m
}

#[test]
fn foreign_bank_sale_reports_the_actual_fund_or_wallet_credit() {
    use common::bank_kit::refs;
    use fes_core::Fx;
    use fes_sim::agents::asset_prices::{households_holder, PLAYER_HOLDER};
    use fes_sim::agents::private_banks::{
        fund::{fund_holder, FundTable},
        shares::BankShareTable,
        PrivateBanks,
    };
    use fes_sim::agents::trade_place::unified_exchange;
    use fes_sim::commands::private_bank::{SellBankShare, SetMainBank};
    use fes_sim::SimEventRecord;

    for price in [0, Fx::ONE_RAW, i64::MAX] {
        let mut m = market(0, 0);
        let sim = &mut m.sim;
        let r = refs(sim);
        let nations = r.banks.nation_count(r.nodes);
        let exchange = (0..nations)
            .map(|n| unified_exchange(r.nodes, r.banks, n))
            .find(|&node| node >= 0)
            .unwrap();
        let home = r.nodes.continent[exchange as usize];
        let (nation, far) = (0..nations)
            .map(|n| {
                (
                    n,
                    r.nodes.continent[r.banks.nation_node(r.nodes, n) as usize],
                )
            })
            .find(|&(_, continent)| continent != home)
            .unwrap();
        let world = &mut sim.context_mut().world;
        world.get_mut::<PlayerState>().node = exchange;
        let [postal, bank] = world.get::<PrivateBanks>().of_nation(nation);
        let shares = world.get_mut::<BankShareTable>();
        shares.add(bank, households_holder(nation), -2);
        shares.add(bank, PLAYER_HOLDER, 2);
        let funds = world.get_mut::<FundTable>();
        let fund = funds.of_bank(postal).unwrap();
        funds.price[fund] = price;
        let before = world.get::<PlayerState>().coins[far as usize];
        // A queued choice supersedes the account in the starting snapshot.
        sim.queue(Box::new(SetMainBank {
            nation,
            bank: fund_holder(postal),
        }));
        let order = SellBankShare { bank, count: 2 };
        let (preview, events) = sim.preview_counter(&order);
        assert!(preview.error.is_none(), "{:?}", preview.error);
        let [SimEventRecord::PlayerEquitySale(sale)] = events.as_slice() else {
            panic!("expected exactly this order's sale: {events:?}");
        };
        assert_eq!(
            (sale.issuer_kind, sale.issuer, sale.continent),
            (0, bank, far)
        );
        // The households here can afford only one of the two posted shares.
        assert_eq!((sale.requested, sale.filled), (2, 1));
        assert!(sale.coins > 0);
        assert_eq!(sale.account, Account::Player(far));
        let wallet = preview.purse.coins[far as usize] - before;
        if price == Fx::ONE_RAW {
            assert_eq!(sale.fund, Some((postal, sale.coins, sale.coins)));
            assert_eq!(wallet, 0);
        } else {
            assert_eq!(sale.fund, None);
            assert_eq!(wallet, sale.coins);
        }
        assert_eq!(sim.world().get::<PlayerState>().coins[far as usize], before);
        let held = |sim: &fes_sim::Simulation| {
            sim.world()
                .get::<BankShareTable>()
                .held(bank, PLAYER_HOLDER)
        };
        assert_eq!(held(sim), 2);
        sim.queue(Box::new(order));
        assert!(m.step().contains(&events[0]));
        assert_eq!(held(&m.sim), 1);
    }
}

fn can_withdraw(m: &Market, amount: i64) -> bool {
    let withdraw = BankTransfer { amount: -amount };
    withdraw.validate(m.sim.context()) == fes_sim::CommandResult::Ok
}

fn status(m: &Market, id: ReceiptId) -> ReceiptStatus {
    let book = m.sim.world().get::<ReceiptBook>();
    book.get(id).unwrap().status
}

fn legs(m: &Market, id: ReceiptId, kind: TransferKind) -> Vec<i64> {
    let book = m.sim.world().get::<ReceiptBook>();
    let legs = book.get(id).unwrap().legs.iter();
    legs.filter(|l| l.kind == kind).map(|l| l.amount).collect()
}

fn seller_balances(m: &Market) -> Vec<(Account, i64)> {
    Account::balances(m.sim.world())
        .filter(|(a, _)| matches!(a, Account::Group(_)))
        .collect()
}

#[test]
fn buy_moves_goods_now_and_pays_seller_at_close() {
    let mut now = charged();
    let mut queued = charged();
    let other = |m: &Market| m.sim.world().sections_except(&GOODS_AND_PURSE);
    let (before, sections) = (seller_balances(&now), other(&now));
    let posted = now.sim.world().journal.records().len();
    let id = now.buy(3);
    assert_eq!(now.in_cart(), 3);
    assert_eq!(status(&now, id), ReceiptStatus::Open);
    assert_eq!(seller_balances(&now), before);
    assert!(other(&now) == sections, "only goods and the purse move");
    assert_eq!(now.sim.world().journal.records().len(), posted);
    queue_buy(&mut queued, 3, false);
    now.step();
    queued.step();
    assert_eq!(status(&now, id), ReceiptStatus::Closed);
    assert_eq!(legs(&now, id, TransferKind::Purchase), [3_000]);
    assert_eq!(
        legs(&now, id, TransferKind::MarketCommission),
        [3_000 * 40 / 1_000]
    );
    assert_same_world(&now, &queued);
}

#[test]
fn sold_owned_deferred_to_close() {
    let mut now = market(10, 0);
    let mut queued = market(10, 0);
    let sold = |m: &Market| m.sim.world().get::<MarketStore>().sold_owned[m.cell];
    let before = sold(&now);
    now.buy(3);
    queue_buy(&mut queued, 3, false);
    assert_eq!(sold(&now), before);
    let commands = |m: &mut Market| {
        TurnPipeline::new(vec![Box::new(fes_sim::commands::CommandSystem)])
            .advance(m.sim.context_mut())
            .unwrap();
    };
    commands(&mut now);
    commands(&mut queued);
    assert_eq!(sold(&now), before + 3);
    assert_eq!(sold(&queued), before + 3);
}

#[test]
fn close_settles_in_receipt_order() {
    let mut now = charged();
    let mut queued = charged();
    for quantity in [2, 1, 4] {
        now.buy(quantity);
        queue_buy(&mut queued, quantity, false);
    }
    now.step();
    queued.step();
    assert_same_world(&now, &queued);
}

#[test]
fn seller_cannot_spend_unsettled_proceeds() {
    let only_seller = |cash: i64| {
        let mut m = market(10, 5);
        let groups = m.sim.context_mut().world.get_mut::<GroupTable>();
        for g in 0..groups.count() {
            if groups.node[g] == m.node && groups.kind[g] == KIND_WHOLESALER {
                groups.cash[g] = 0;
            }
        }
        let owner = m
            .sim
            .world()
            .get::<MarketStore>()
            .quote_owned(m.cell, Account::Genesis, 1)[0]
            .owner;
        let Account::Group(seller) = owner else {
            panic!("a dealer sells");
        };
        let groups = m.sim.context_mut().world.get_mut::<GroupTable>();
        groups.cash[seller as usize] = cash;
        m
    };
    assert!(only_seller(5_000).sell(1).is_ok(), "the proceeds would do");
    let mut m = only_seller(0);
    m.buy(5);
    assert!(m.sell(1).is_err());
}

#[test]
fn escrow_survives_save_and_load() {
    let mut live = charged();
    let mut loaded = charged();
    live.buy(3);
    loaded.buy(3);
    loaded.reload();
    assert_eq!(live.sim.world_hash(), loaded.sim.world_hash());
    live.step();
    loaded.step();
    assert_eq!(live.sim.world_hash(), loaded.sim.world_hash());
}

#[test]
fn deposit_reserved_not_drawn() {
    let setup = || {
        let mut m = bank_market(10_000, 100_000);
        let coins = &mut m.sim.context_mut().world.get_mut::<PlayerState>().coins;
        coins.fill(1_000);
        m
    };
    let (mut now, mut queued) = (setup(), setup());
    let other = |m: &Market| m.sim.world().sections_except(&GOODS_AND_PURSE);
    let (before, sections, coins) = (account(&now), other(&now), now.coins());
    now.buy_from_deposit(3).unwrap();
    assert_eq!(account(&now), before);
    assert!(other(&now) == sections, "the bank and the bond books wait");
    assert_eq!(coins - now.coins(), 1_000);
    queue_buy(&mut queued, 3, true);
    now.step();
    queued.step();
    assert_eq!(legs(&now, ReceiptId(0), TransferKind::Withdraw), [2_000]);
    let (deposit, custody, _) = account(&now);
    assert_eq!((deposit, custody), (8_000, 8_000), "custody paid");
    assert_same_world(&now, &queued);
}

#[test]
fn immediate_walk_keeps_the_purchase_currency_for_a_reserved_deposit() {
    use fes_sim::world::NodeTable;
    let mut m = bank_market(10_000, 100_000);
    assert_eq!(m.buy_from_deposit(3), Ok(3));
    // Isolate settlement after a change of continent, without charging the empty purse for travel.
    let nodes = m.sim.context().services.get::<NodeTable>();
    let currency = nodes.continent[m.node as usize];
    let foreign = nodes
        .continent
        .iter()
        .position(|&c| c != currency && c >= 0)
        .unwrap();
    m.sim.context_mut().world.get_mut::<PlayerState>().node = foreign as i32;
    TurnPipeline::new(vec![Box::new(fes_sim::commands::CommandSystem)])
        .advance(m.sim.context_mut())
        .unwrap();
    let receipt = m
        .sim
        .world()
        .get::<ReceiptBook>()
        .get(ReceiptId(0))
        .unwrap();
    let draw = receipt
        .legs
        .iter()
        .find(|l| l.kind == TransferKind::Withdraw)
        .unwrap();
    assert_eq!((draw.to, draw.amount), (Account::Player(currency), 3_000));
    assert!(m
        .sim
        .world()
        .get::<PlayerState>()
        .coins
        .iter()
        .all(|&coins| coins == 0));
}

#[test]
fn escrow_deposit_saved() {
    let deposit_buy = || {
        let mut m = bank_market(10_000, 100_000);
        m.buy_from_deposit(3).unwrap();
        m
    };
    let (mut live, mut loaded) = (deposit_buy(), deposit_buy());
    loaded.reload();
    live.step();
    loaded.step();
    assert_eq!(live.sim.world_hash(), loaded.sim.world_hash());
}

/// The units the market can absorb from the player this week.
fn room(m: &Market) -> i32 {
    m.bids().iter().map(|&(_, units)| units).sum()
}

#[test]
fn room_counts_open_receipts() {
    let demand = room(&market(0, 0));
    assert!(demand > 0);
    let mut m = market(demand, 1);
    assert_eq!(m.bids(), []);
    m.buy(1);
    assert_eq!(m.bids(), []);
    assert_eq!(m.sell(1), Err(RejectCode::NoDemand));
}

#[test]
fn household_lot_buy_keeps_room() {
    // Demand small enough that the households' purses do not limit it.
    let basic = || {
        let mut m = market(0, 0);
        let markets = m.sim.context_mut().world.get_mut::<MarketStore>();
        markets.good_base_demand[m.good as usize] = 40;
        m
    };
    let demand = room(&basic());
    assert!(demand > 0);
    let mut m = basic();
    let (cell, home) = (m.cell, Account::Households(m.node));
    let markets = m.sim.context_mut().world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, home, demand));
    assert_eq!(m.bids(), []);
    m.buy(demand);
    assert_eq!(m.bids(), []);
}

#[test]
fn bids_unchanged_by_open_buy() {
    let mut m = market(10, 0);
    let before = m.bids();
    assert!(!before.is_empty());
    m.buy(4);
    assert_eq!(m.bids(), before);
    m.buy(6);
    assert_eq!(m.bids(), before);
    m.step();
    m.sim.open_week().unwrap().unwrap();
    let live = m.bids();
    m.reload();
    assert_eq!(m.bids(), live);
}

#[test]
fn purse_view_leaves_out_the_reserved_deposit() {
    let mut m = bank_market(10_000, 100_000);
    let nation = m.nation();
    let shown = |m: &Market| fes_sim::views::purse(m.sim.context()).deposits[nation];
    assert_eq!(shown(&m), 10_000);
    m.buy_from_deposit(3).unwrap();
    assert_eq!(
        shown(&m),
        7_000,
        "as the coins of a purchase leave the purse"
    );
    let receipt = ReceiptId(0);
    m.now(fes_sim::PlayerCommand::CancelPurchase { receipt })
        .unwrap();
    assert_eq!(shown(&m), 10_000);
}

#[test]
fn consigned_purchase_not_counted_twice() {
    let mut m = market(10, 0);
    let before = m.bids();
    let id = m.buy(5);
    m.consign(5);
    assert_eq!(m.consigned(id), 5);
    assert_eq!(m.bids(), before);

    // Nor do they take shelf room from the player's older goods.
    let mut spare = market(10, 0);
    fill_shelf(&mut spare, 8);
    spare.buy(5);
    spare.consign(5);
    let cargo = spare.sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(PLAYER_CART, spare.good, 10);
    spare.try_consign(10).unwrap();
    assert_eq!(spare.in_cart(), 10 - 8);
}

/// Fills the shelf with one seller's units until `room` is left.
fn fill_shelf(m: &mut Market, room: i32) {
    let cell = m.cell;
    let markets = m.sim.context_mut().world.get_mut::<MarketStore>();
    let owner = markets.quote_owned(cell, Account::Genesis, 1)[0].owner;
    let units = i32::MAX - room - markets.owned_units(cell) - markets.stock[cell];
    assert!(markets.consign_owned(cell, owner, units));
}

#[test]
fn consign_room_not_raised_by_buy() {
    let mut full = market(10, 1);
    fill_shelf(&mut full, 0);
    assert!(full.try_consign(1).is_err());
    full.buy(1);
    assert!(full.try_consign(1).is_err(), "a cancel must still fit");

    let mut spare = market(10, 10);
    fill_shelf(&mut spare, 3);
    spare.buy(5);
    let before = spare.in_cart();
    spare.try_consign(10).unwrap();
    assert_eq!(before - spare.in_cart(), 3);
}

#[test]
fn reserved_deposit_limits_withdraw_and_collateral() {
    use fes_sim::agents::balance_sheet::collateral_value;
    use fes_sim::commands::support::{local_continent, refs};
    let collateral = |m: &Market| {
        let ctx = m.sim.context();
        collateral_value(&ctx.world, refs(ctx), local_continent(ctx) as i32)
    };
    let mut now = client_market(10_000, 100_000);
    let mut settled = client_market(10_000, 100_000);
    assert!(can_withdraw(&now, 1));
    assert_eq!(now.buy_from_deposit(10), Ok(10));
    BuyGoods {
        good: settled.good,
        quantity: 10,
        pay_from_deposit: true,
    }
    .apply(settled.sim.context_mut());
    assert!(!can_withdraw(&now, 1));
    assert_eq!(collateral(&now), collateral(&settled));
    now.step();
    settled.step();
    assert!(!can_withdraw(&now, 1), "the deposit is spent");
    assert_eq!(collateral(&now), collateral(&settled));

    let mut poor = client_market(10_000, 0);
    poor.buy_from_deposit(3).unwrap();
    assert!(
        can_withdraw(&poor, 7_000),
        "the state's own coins do not matter"
    );
    assert!(!can_withdraw(&poor, 7_001));
}

struct Broken;

impl System for Broken {
    fn id(&self) -> &'static str {
        "test.broken"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Commands
    }
    fn execute(&mut self, _: &mut SimContext) -> Result<(), SimError> {
        Err(SimError::Invalid("injected".into()))
    }
}

#[test]
fn failed_step_after_close() {
    let deposit_buy = || {
        let mut m = bank_market(10_000, 100_000);
        m.buy_from_deposit(3).unwrap();
        m
    };
    let mut clean = deposit_buy();
    let mut saved = deposit_buy();
    saved.reload();
    let mut failed = deposit_buy();
    TurnPipeline::new(vec![Box::new(Broken)])
        .advance(failed.sim.context_mut())
        .unwrap_err();
    assert_eq!(failed.buy_from_deposit(1), Err(RejectCode::WeekNotOpen));
    assert_eq!(account(&failed).0, 7_000);
    failed.step();
    clean.step();
    saved.step();
    assert_eq!(failed.sim.world_hash(), clean.sim.world_hash());
    assert_eq!(saved.sim.world_hash(), clean.sim.world_hash());
}

#[test]
fn no_audit_sees_escrow_as_lost_money() {
    let mut m = market(10, 0);
    let held = |m: &Market| -> Vec<(Account, i64)> { Account::balances(m.sim.world()).collect() };
    let continents = |m: &Market| -> Vec<i64> {
        (0..common::continent_count(&m.sim))
            .map(|c| common::continent_money(&m.sim, c))
            .collect()
    };
    let before = (held(&m), continents(&m));
    let coins = m.coins();
    m.buy(3);
    assert_eq!(m.coins(), coins - 3_000);
    assert_eq!((held(&m), continents(&m)), before);
    assert!(m
        .sim
        .world()
        .get::<HouseholdCash>()
        .cash
        .iter()
        .all(|&c| c >= 0));
}
