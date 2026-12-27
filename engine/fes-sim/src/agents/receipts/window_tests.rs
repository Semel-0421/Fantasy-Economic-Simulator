//! The §14 seller of V44 Plan A: commission carry and storage debt over two open purchases.
use super::*;
use crate::agents::{GroupTable, PlayerState};
use crate::economy::settlement::accrue_storage;
use crate::economy::{clear_market_order, MarketStore};
use crate::stats::TransferKind;
use crate::{PlayerCommand, Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

/// Carry 520‰, 25 coins of storage owed, no cash; two units on the shelf at 13 coins.
pub(super) struct Debtor {
    pub sim: Simulation,
    pub good: i32,
    pub cell: usize,
    pub seller: i32,
}

pub(super) fn debtor() -> Debtor {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.market_commission_permille = 40;
    db.config.market_storage_permille_per_week = 1_000;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.open_week().unwrap().unwrap();
    let ctx = sim.context_mut();
    let cell = 0;
    let markets = ctx.world.get_mut::<MarketStore>();
    let (node, good) = (markets.market_for_cell(cell), markets.cell_good[cell]);
    let shelf = markets.quote_owned(cell, Account::Genesis, i32::MAX);
    for lot in shelf {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
    markets.price[cell] = 13;
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.add_wholesaler(node); // the operator, unless the market has one
    let seller = groups.add_wholesaler(node);
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    player.coins.fill(100);
    let owner = Account::Group(seller);
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, owner, 1));
    let currency = ctx.services.get::<NodeTable>().continent[node as usize];
    let first = MarketOrder {
        buyer: Account::Player(currency),
        cell,
        units: 1,
        limit: 13,
    };
    assert_eq!(clear_market_order(ctx, first).unwrap().commission, 0);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = 25;
    assert!(markets.consign_owned(cell, owner, 1));
    accrue_storage(ctx).unwrap();
    let markets = ctx.world.get_mut::<MarketStore>();
    assert_eq!(markets.storage_owed(cell, owner), 25);
    markets.price[cell] = 13;
    assert!(markets.consign_owned(cell, owner, 1));
    ctx.world.get_mut::<GroupTable>().cash[seller as usize] = 0;
    Debtor {
        sim,
        good,
        cell,
        seller,
    }
}

impl Debtor {
    pub fn buy(&mut self) -> ReceiptId {
        let buy = PlayerCommand::BuyGoods {
            good: self.good,
            quantity: 1,
            pay_from_deposit: false,
        };
        let outcome = self.sim.apply_now(buy, None).unwrap();
        outcome.result.unwrap().unwrap()
    }

    /// The seller's commission and storage legs of a receipt.
    pub fn charges(&self, id: ReceiptId) -> (i64, i64) {
        let receipt = self.sim.world().get::<ReceiptBook>().get(id).unwrap();
        let sum = |kind| {
            let legs = receipt.legs.iter().filter(|leg| leg.kind == kind);
            legs.map(|leg| leg.amount).sum()
        };
        (
            sum(TransferKind::MarketCommission),
            sum(TransferKind::StorageFee),
        )
    }

    /// (the seller's cash, storage still owed)
    pub fn books(&self) -> (i64, i64) {
        let world = self.sim.world();
        let owed = world
            .get::<MarketStore>()
            .storage_owed(self.cell, Account::Group(self.seller));
        (world.get::<GroupTable>().cash[self.seller as usize], owed)
    }
}

#[test]
fn quote_charges_never_reported_as_final() {
    let mut d = debtor();
    let (a, b) = (d.buy(), d.buy());
    let views = |d: &Debtor| [a, b].map(|id| crate::views::receipt(&d.sim, id).unwrap());
    let open = views(&d);
    assert_eq!((d.charges(a), d.charges(b)), ((0, 0), (0, 0)));
    assert_eq!(d.books(), (0, 25));
    settle_open(d.sim.context_mut());
    assert_eq!((d.charges(a), d.charges(b)), ((1, 12), (0, 13)));
    assert_eq!(d.books(), (0, 0));
    for (mut before, after) in open.into_iter().zip(views(&d)) {
        assert_eq!(before.status, ReceiptStatus::Open);
        assert_eq!(after.status, ReceiptStatus::Closed);
        before.status = ReceiptStatus::Closed;
        assert_eq!(before, after, "the player's own amounts never change");
    }
}

/// `open` reads the last turn's receipts alone, in their order.
#[test]
fn only_the_purchases_of_this_window_are_open() {
    let mut d = debtor();
    let (a, b) = (d.buy(), d.buy());
    let open = |book: &ReceiptBook| book.open().map(|r| r.id).collect::<Vec<_>>();
    let book = d.sim.context_mut().world.get_mut::<ReceiptBook>();
    assert_eq!(open(book), [a, b]);
    let turn = std::mem::replace(&mut book.receipts.get_mut(&a.0).unwrap().turn, -1);
    assert_eq!(open(book), [b], "an open one of an earlier turn");
    let older = book.receipts.get_mut(&a.0).unwrap();
    (older.turn, older.status) = (turn, ReceiptStatus::Closed);
    assert_eq!(open(book), [b], "a closed one of this turn");
    assert_eq!(open(&ReceiptBook::default()), []);
}

#[test]
fn combined_charges_refund_in_full() {
    let settled = |kept: &[usize]| {
        let mut d = debtor();
        let ids = [d.buy(), d.buy()];
        let coins = |d: &Debtor| d.sim.world().get::<PlayerState>().coins.iter().sum::<i64>();
        for at in [0, 1].into_iter().filter(|at| !kept.contains(at)) {
            let held = coins(&d);
            let receipt = ids[at];
            let cancel = PlayerCommand::CancelPurchase { receipt };
            d.sim.apply_now(cancel, None).unwrap().result.unwrap();
            assert_eq!(coins(&d) - held, 13);
        }
        let services = &d.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        d.sim = Simulation::load(db, map, &d.sim.save()).unwrap();
        settle_open(d.sim.context_mut());
        (d.books(), ids.map(|id| d.charges(id)))
    };
    // One purchase pays as the only one: commission 1, storage 12, 13 still owed.
    assert_eq!(settled(&[1]), ((0, 13), [(0, 0), (1, 12)]));
    assert_eq!(settled(&[0]), ((0, 13), [(1, 12), (0, 0)]));
    assert_eq!(settled(&[]), ((0, 25), [(0, 0), (0, 0)]));
}
