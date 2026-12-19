//! Receipt tags (V44 Plan A Task 4): units bought in the input window carry their receipt through
//! the cart, a warehouse and a consignment until the turn ends; a sale never takes them.
use crate::common;

use common::{build_sample, clear_market_cell, market_seller};
use fes_core::QualityGrade;
use fes_sim::agents::cargo::{warehouse_holder, CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::groups::{GroupTable, KIND_WHOLESALER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::{ReceiptBook, ReceiptId, Side};
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::commands::travel::Travel;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{Command, PlayerCommand, RejectCode, SimEventRecord, Simulation};

struct Market {
    sim: Simulation,
    good: i32,
    cell: usize,
    node: i32,
}

/// A hamlet market with a funded dealer, retail demand and an open week; the shelf holds
/// `shelf` units of a second, unfunded local dealer and the cart `old` older units.
fn market(shelf: i32, old: i32) -> Market {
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
    sim.open_week().unwrap().unwrap();
    let seller = market_seller(&mut sim, node as usize);
    let ctx = sim.context_mut();
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    player.coins.fill(10_000);
    let groups = ctx.world.get_mut::<GroupTable>();
    for g in 0..groups.count() {
        if groups.node[g] == node && groups.kind[g] == KIND_WHOLESALER {
            groups.cash[g] = 0;
        }
    }
    let dealer = groups.add_wholesaler(node) as usize;
    groups.cash[dealer] = 10_000;
    ctx.world.get_mut::<HouseholdCash>().cash.fill(500);
    if old > 0 {
        ctx.world
            .get_mut::<CargoTable>()
            .change(PLAYER_CART, good, old);
    }
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    markets.good_base_demand[good as usize] = 400;
    markets.good_base_price[good as usize] = 10;
    markets.price[cell] = 10;
    clear_market_cell(markets, cell);
    assert!(markets.consign_owned(cell, seller, shelf));
    Market {
        sim,
        good,
        cell,
        node,
    }
}

impl Market {
    fn now(&mut self, cmd: PlayerCommand) -> Result<Option<ReceiptId>, RejectCode> {
        let out = self.sim.apply_now(cmd, None).unwrap();
        out.result.map_err(|r| r.code)
    }

    fn buy(&mut self, quantity: i32) -> ReceiptId {
        let good = self.good;
        let id = self
            .now(PlayerCommand::BuyGoods {
                good,
                quantity,
                pay_from_deposit: false,
            })
            .unwrap()
            .unwrap();
        let filled = self
            .sim
            .world()
            .get::<ReceiptBook>()
            .get(id)
            .unwrap()
            .filled;
        assert_eq!(filled, quantity);
        id
    }

    fn sell(&mut self, quantity: i32) -> Result<i32, RejectCode> {
        let good = self.good;
        let id = self.now(PlayerCommand::SellGoods { good, quantity })?;
        let book = self.sim.world().get::<ReceiptBook>();
        Ok(book.get(id.unwrap()).unwrap().filled)
    }

    fn consign(&mut self, quantity: i32) {
        let good = self.good;
        self.now(PlayerCommand::ConsignGoods { good, quantity })
            .unwrap();
    }

    fn withdraw(&mut self, quantity: i32) {
        let good = self.good;
        self.now(PlayerCommand::WithdrawConsignment { good, quantity })
            .unwrap();
    }

    fn cargo(&self) -> &CargoTable {
        self.sim.world().get::<CargoTable>()
    }

    fn in_cart(&self) -> i32 {
        self.cargo().quantity_of(PLAYER_CART, self.good)
    }

    fn tagged(&self, holder: i32, id: ReceiptId) -> i32 {
        self.cargo().units_with_receipt(holder, id)
    }

    fn consigned(&self, id: ReceiptId) -> i32 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.consigned_with_receipt(self.cell, id)
    }

    /// A player facility at the market, and its warehouse.
    fn warehouse(&mut self) -> (i32, i32) {
        let facilities = self.sim.context_mut().world.get_mut::<FacilityTable>();
        let f = (0..facilities.count())
            .find(|&f| facilities.node[f] == self.node)
            .expect("a facility at the market");
        facilities.owner[f] = OWNER_PLAYER;
        (f as i32, warehouse_holder(f as i32))
    }

    fn step(&mut self) -> Vec<SimEventRecord> {
        self.sim.step().expect("step").events
    }

    fn reload(&mut self) {
        let services = &self.sim.context().services;
        self.sim = Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &self.sim.save(),
        )
        .expect("load");
    }
}

#[test]
fn buy_tags_cart_lot() {
    let mut m = market(10, 2);
    let id = m.buy(3);
    assert_eq!((m.in_cart(), m.tagged(PLAYER_CART, id)), (5, 3));
    let tags: Vec<_> = m
        .cargo()
        .basis_lots()
        .filter(|&(holder, good, _)| holder == PLAYER_CART && good == m.good)
        .map(|(_, _, lot)| (lot.units, lot.receipt))
        .collect();
    assert_eq!(tags, [(2, None), (3, Some((id, 0)))]);
    let hash = m.sim.world_hash();
    m.reload();
    assert_eq!(m.sim.world_hash(), hash);
    assert_eq!(m.tagged(PLAYER_CART, id), 3);
}

#[test]
fn queued_purchase_is_not_tagged() {
    let mut m = market(10, 0);
    let buy = BuyGoods {
        good: m.good,
        quantity: 3,
        pay_from_deposit: false,
    };
    buy.apply(m.sim.context_mut());
    let lot = m.cargo().basis_lots().find(|l| l.0 == PLAYER_CART).unwrap();
    assert_eq!((lot.2.units, lot.2.receipt), (3, None));
}

#[test]
fn warehouse_round_trip_keeps_tag() {
    let mut m = market(10, 0);
    let id = m.buy(5);
    let (facility, warehouse) = m.warehouse();
    let good = m.good;
    let mut shift = |quantity, to_warehouse| {
        m.now(PlayerCommand::MoveCargo {
            facility,
            good,
            quantity,
            to_warehouse,
        })
        .unwrap();
        (m.tagged(PLAYER_CART, id), m.tagged(warehouse, id))
    };
    assert_eq!(shift(3, true), (2, 3));
    assert_eq!(shift(3, false), (5, 0));
}

#[test]
fn consign_then_withdraw_keeps_tag_and_index() {
    let mut m = market(10, 0);
    let id = m.buy(5);
    m.consign(5);
    assert_eq!((m.tagged(PLAYER_CART, id), m.consigned(id)), (0, 5));
    m.reload();
    assert_eq!(m.consigned(id), 5);
    m.withdraw(5);
    assert_eq!((m.tagged(PLAYER_CART, id), m.consigned(id)), (5, 0));
    let lots: Vec<_> = m
        .cargo()
        .basis_lots()
        .filter(|l| l.0 == PLAYER_CART)
        .map(|l| (l.2.units, l.2.receipt))
        .collect();
    assert_eq!(lots, [(5, Some((id, 0)))]);
}

#[test]
fn partial_withdraw_leaves_rest_consigned() {
    let mut m = market(10, 0);
    let id = m.buy(5);
    m.consign(5);
    m.withdraw(2);
    assert_eq!((m.tagged(PLAYER_CART, id), m.consigned(id)), (2, 3));
}

#[test]
fn different_tags_never_merge() {
    let mut m = market(10, 0);
    let a = m.buy(2);
    let b = m.buy(3);
    let both = |m: &Market, holder| (m.tagged(holder, a), m.tagged(holder, b));
    assert_eq!(both(&m, PLAYER_CART), (2, 3));
    m.consign(5);
    assert_eq!((m.consigned(a), m.consigned(b)), (2, 3));
    m.withdraw(5);
    assert_eq!(both(&m, PLAYER_CART), (2, 3));
    let books: Vec<_> = m
        .cargo()
        .basis_lots()
        .filter(|l| l.0 == PLAYER_CART)
        .map(|l| l.2.basis.unwrap().book)
        .collect();
    assert_eq!(books, [20, 30]);
}

#[test]
fn sell_uses_untagged_units_only() {
    let mut m = market(10, 0);
    let id = m.buy(3);
    let good = m.good;
    // The older units arrive behind the purchase, so first-in-first-out would take the purchase.
    let cargo = m.sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(PLAYER_CART, good, 2);
    assert_eq!(m.sell(5), Ok(2));
    assert_eq!((m.in_cart(), m.tagged(PLAYER_CART, id)), (3, 3));
}

#[test]
fn sell_with_only_open_units_is_cancel_instead() {
    let mut m = market(10, 0);
    let id = m.buy(3);
    let before = m.sim.save();
    assert_eq!(m.sell(1), Err(RejectCode::CancelInstead));
    assert_eq!(m.sim.save(), before);
    assert_eq!(m.tagged(PLAYER_CART, id), 3);
}

#[test]
fn turn_end_clears_tags_everywhere() {
    let mut m = market(12, 0);
    let id = m.buy(9);
    let (facility, warehouse) = m.warehouse();
    let good = m.good;
    m.now(PlayerCommand::MoveCargo {
        facility,
        good,
        quantity: 3,
        to_warehouse: true,
    })
    .unwrap();
    m.consign(3);
    assert_eq!(
        (
            m.tagged(PLAYER_CART, id),
            m.tagged(warehouse, id),
            m.consigned(id)
        ),
        (3, 3, 3)
    );
    m.step();
    assert!(m.cargo().basis_lots().all(|l| l.2.receipt.is_none()));
    assert_eq!(m.consigned(id), 0);
    assert!(m.in_cart() >= 3);
}

fn queued_sale(m: &mut Market, quantity: i32) -> Vec<SimEventRecord> {
    let sale = SellGoods {
        good: m.good,
        quantity,
    };
    m.sim.queue(Box::new(sale));
    m.step()
}

#[test]
fn queued_sell_skips_this_turns_purchase() {
    let mut m = market(10, 2);
    m.buy(3);
    queued_sale(&mut m, 5);
    let book = m.sim.world().get::<ReceiptBook>();
    let sold: i32 = book
        .all()
        .filter(|r| r.side == Side::Sell)
        .map(|r| r.filled)
        .sum();
    assert!((1..=2).contains(&sold), "sold {sold}");
    assert_eq!(m.in_cart(), 5 - sold);

    let mut m = market(10, 0);
    m.buy(3);
    let events = queued_sale(&mut m, 1);
    let codes: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::CommandRejected { code, .. } => Some(*code),
            _ => None,
        })
        .collect();
    assert_eq!(codes, [RejectCode::CancelInstead]);
    assert_eq!(m.in_cart(), 3);
}

/// Restores demand for the good at the player's market: a funded dealer and no shelf stock
/// but the player's own.
fn refresh_demand(m: &mut Market) {
    let ctx = m.sim.context_mut();
    let groups = ctx.world.get_mut::<GroupTable>();
    let dealer = groups.add_wholesaler(m.node) as usize;
    groups.cash[dealer] = 10_000;
    ctx.world.get_mut::<HouseholdCash>().cash.fill(500);
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(m.node as usize, m.good).unwrap();
    markets.price[cell] = 10;
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        if !matches!(lot.owner, Account::Player(_)) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
    }
}

#[test]
fn consigned_rest_sells_next_week() {
    const LOAD: i32 = 60;
    let mut m = market(LOAD, 0);
    let id = m.buy(LOAD);
    m.consign(LOAD);
    assert_eq!(m.consigned(id), LOAD);
    // Only the households' basic needs are left, so the week sells a few units.
    let markets = m.sim.context_mut().world.get_mut::<MarketStore>();
    markets.good_base_demand[m.good as usize] = 0;
    m.step();
    let seller =
        Account::Player(m.sim.context().services.get::<NodeTable>().continent[m.node as usize]);
    let rest = m.sim.world().get::<MarketStore>().owned_by(m.cell, seller);
    assert!(rest > 0 && rest < LOAD, "rest {rest}");
    m.sim.open_week().unwrap().unwrap();
    m.withdraw(rest);
    assert_eq!(m.in_cart(), rest);
    let markets = m.sim.context_mut().world.get_mut::<MarketStore>();
    markets.good_base_demand[m.good as usize] = 400;
    refresh_demand(&mut m);
    assert!(m.sell(rest).unwrap() > 0);
}

#[test]
fn carried_cargo_sells_after_arrival() {
    let mut m = market(10, 0);
    m.buy(3);
    let markets = m.sim.world().get::<MarketStore>();
    let nodes = m.sim.context().services.get::<NodeTable>().count() as i32;
    let destination = (0..nodes)
        .filter(|&n| n != m.node && markets.try_find_cell(n as usize, m.good).is_some())
        .find(|&destination| {
            let trip = Travel {
                destination,
                guards: true,
                insurance: false,
            };
            trip.validate(m.sim.context()) == fes_sim::CommandResult::Ok
        })
        .expect("a reachable market");
    m.sim.queue(Box::new(Travel {
        destination,
        guards: true,
        insurance: false,
    }));
    m.step();
    for _ in 0..20 {
        if m.sim.world().get::<PlayerState>().node == destination
            && !m.sim.world().get::<PlayerState>().is_travelling()
        {
            break;
        }
        m.step();
    }
    assert_eq!(m.sim.world().get::<PlayerState>().node, destination);
    let carried = m.in_cart();
    assert!(carried > 0);
    m.node = destination;
    m.sim.open_week().unwrap().unwrap();
    refresh_demand(&mut m);
    assert!(m.sell(carried).unwrap() > 0);
}
