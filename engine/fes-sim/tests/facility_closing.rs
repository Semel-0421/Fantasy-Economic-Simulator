//! What a facility holds passes to its owner when it closes for good.
use crate::common;

use common::{assert_saved_and_loaded, build_sample, continent_count, continent_money};
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::requests::{NewRequest, Poster, Request};
use fes_sim::agents::{
    CargoTable, FacilityTable, GroupTable, IncomeTaxState, InputStore, NpcLoanTable, RequestBoard,
};
use fes_sim::economy::markets::{InventoryBasis, LotFill};
use fes_sim::economy::{clear_market_order, MarketOrder, MarketStore};
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::{Simulation, System};
use std::collections::BTreeMap;

const LOSS: i64 = 1_000_000_000;
const COST: InventoryBasis = InventoryBasis {
    book: 70,
    group: None,
    tax: None,
};

/// A world at a new year whose books close facility `f`, which has goods in its store.
struct Scene {
    sim: Simulation,
    f: usize,
    group: i32,
}

impl Scene {
    fn new() -> Self {
        let mut sim = build_sample(&["facility.close_loss_years,1"]);
        sim.step().unwrap();
        while !sim.context().clock().is_new_year() {
            sim.step().unwrap();
        }
        let world = sim.world();
        let facilities = world.get::<FacilityTable>();
        let db = &sim.context().services.database;
        let markets = world.get::<MarketStore>();
        let f = (0..facilities.count())
            .find(|&f| {
                facilities.owner[f] == OWNER_NPC
                    && facilities.level[f] > 0
                    && facilities.group[f] >= 0
                    && !db.facilities[facilities.def_index[f] as usize].state_owned
                    && world.get::<NpcLoanTable>().find(f as i32).is_none()
                    && world.get::<InputStore>().slots(f).iter().any(|s| s.qty > 1)
                    && markets
                        .titled_lots()
                        .any(|(_, lot)| lot.owner == Account::Facility(f as i32))
            })
            .expect("a facility with inputs and unsold goods");
        let group = facilities.group[f];
        let mut scene = Self { sim, f, group };
        scene.lose_money();
        scene
    }

    /// The year's book shows a loss for `f` and nothing for the other facilities.
    fn lose_money(&mut self) {
        let world = &mut self.sim.context_mut().world;
        let cash = world.get::<FacilityTable>().cash.clone();
        let books = world.get_mut::<IncomeTaxState>();
        books.facility_start.copy_from_slice(&cash);
        books.facility_start[self.f] += LOSS;
    }

    fn close(&mut self) {
        IncomeTaxSystem.execute(self.sim.context_mut()).unwrap();
    }

    fn level(&self) -> i32 {
        self.sim.world().get::<FacilityTable>().level[self.f]
    }

    fn row(&self) -> Account {
        Account::Facility(self.f as i32)
    }

    fn owner(&self) -> Account {
        Account::Group(self.group)
    }

    fn lots_of(&self, owner: Account) -> Vec<(usize, LotFill)> {
        let markets = self.sim.world().get::<MarketStore>();
        markets
            .titled_lots()
            .filter(|(_, lot)| lot.owner == owner)
            .collect()
    }

    /// Sets what the facility has in money, its escrow included, and what its owner has.
    fn set_cash(&mut self, facility: i64, owner: i64) {
        let world = &mut self.sim.context_mut().world;
        let escrow = world.get::<RequestBoard>().escrow_of(self.f as i32);
        world.get_mut::<FacilityTable>().cash[self.f] = facility - escrow;
        world.get_mut::<GroupTable>().cash[self.group as usize] = owner;
        self.lose_money();
    }

    fn cash(&self) -> (i64, i64) {
        let world = self.sim.world();
        (
            world.get::<FacilityTable>().cash[self.f],
            world.get::<GroupTable>().cash[self.group as usize],
        )
    }

    /// The transfers of the closing that the facility pays or gets, its own escrow left out.
    fn payments(&self, since: usize) -> Vec<Record> {
        let row = self.row();
        self.sim.world().journal.records()[since..]
            .iter()
            .filter(|r| r.kind != TransferKind::Withdraw && (r.payer == row || r.payee == row))
            .copied()
            .collect()
    }

    fn money(&self) -> Vec<i64> {
        (0..continent_count(&self.sim))
            .map(|c| continent_money(&self.sim, c))
            .collect()
    }

    /// Units and book cost by good: on the markets, in the input stores and on the way.
    fn goods(&self) -> BTreeMap<i32, (i64, i64)> {
        let world = self.sim.world();
        let markets = world.get::<MarketStore>();
        let mut goods = BTreeMap::<i32, (i64, i64)>::new();
        let mut add = |good, units, basis: Option<InventoryBasis>| {
            let held = goods.entry(good).or_default();
            held.0 += units;
            held.1 += basis.map_or(0, |b| b.book);
        };
        for (cell, lot) in markets.titled_lots() {
            add(markets.cell_good[cell], i64::from(lot.units), lot.basis);
        }
        let store = world.get::<InputStore>();
        for f in 0..world.get::<FacilityTable>().count() {
            let slots = store.slots(f).iter().map(|slot| slot.good);
            for (good, lot) in
                slots.flat_map(|good| store.lots(f, good).iter().map(move |l| (good, l)))
            {
                add(good, lot.units, lot.basis);
            }
        }
        for flight in world.get::<RequestBoard>().flights() {
            add(flight.good, flight.qty, flight.basis);
        }
        goods.retain(|_, held| held.0 > 0);
        goods
    }

    fn assert_row_is_empty(&self) {
        let world = self.sim.world();
        assert_eq!(self.level(), 0);
        assert_eq!(world.get::<FacilityTable>().cash[self.f], 0, "no cash");
        assert_eq!(self.lots_of(self.row()), [], "no offer");
        let mut slots = world.get::<InputStore>().slots(self.f).iter();
        assert!(slots.all(|slot| slot.qty == 0), "no inputs and no seed");
    }

    /// Weeks after the closing: the row stays empty and neither buys nor sells.
    fn run_closed(&mut self, weeks: usize) {
        for _ in 0..weeks {
            let row = self.row();
            self.sim.step().unwrap();
            self.assert_row_is_empty();
            let mut trades = self.sim.world().journal.goods().iter();
            assert!(trades.all(|sale| sale.seller != row && sale.buyer != row));
        }
    }
}

#[test]
fn unsold_goods_pass_to_the_owner_who_is_paid_for_them() {
    let mut scene = Scene::new();
    let row = scene.row();
    let (cell, _) = scene.lots_of(row)[0];
    let markets = scene.sim.context_mut().world.get_mut::<MarketStore>();
    assert!(markets.consign_owned_with_basis(cell, row, 7, COST));
    let unsold = scene.lots_of(row);
    let (money, goods) = (scene.money(), scene.goods());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.money(), money);
    assert_eq!(scene.goods(), goods);
    let held = scene.lots_of(scene.owner());
    for (cell, mut lot) in unsold {
        lot.owner = scene.owner();
        assert!(held.contains(&(cell, lot)), "the same lot under its owner");
    }

    let owner = scene.owner();
    let ctx = scene.sim.context_mut();
    let buyer = Account::Player(0);
    fes_sim::stats::transfer(
        &mut ctx.world,
        Account::Genesis,
        buyer,
        1_000_000,
        fes_sim::stats::TransferKind::Seeding,
    );
    let units = ctx.world.get::<MarketStore>().owned_units(cell);
    let sale = clear_market_order(
        ctx,
        MarketOrder {
            buyer,
            cell,
            units,
            limit: i32::MAX,
        },
    )
    .unwrap();
    assert!(sale.fills.iter().any(|lot| lot.owner == owner));
    let mut sales = ctx.world.journal.goods().iter();
    assert!(sales.any(|sale| sale.seller == owner && sale.buyer == buyer && sale.value > 0));
    scene.run_closed(4);
}

#[test]
fn the_cash_passes_to_the_owner_and_not_to_the_households() {
    let mut scene = Scene::new();
    scene.set_cash(500, 1_000);
    let (money, since) = (scene.money(), scene.sim.world().journal.records().len());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.cash(), (0, 1_500));
    assert_eq!(scene.money(), money);
    let [payout] = scene.payments(since)[..] else {
        panic!("one payout");
    };
    assert_eq!((payout.payer, payout.payee), (scene.row(), scene.owner()));
    assert_eq!((payout.amount, payout.kind), (500, TransferKind::Dividend));
    scene.run_closed(4);
}

#[test]
fn the_owner_pays_in_what_a_closing_facility_lacks() {
    let mut scene = Scene::new();
    scene.set_cash(-300, 1_000);
    let (money, since) = (scene.money(), scene.sim.world().journal.records().len());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.cash(), (0, 700));
    assert_eq!(scene.money(), money);
    let [paid_in] = scene.payments(since)[..] else {
        panic!("one payment");
    };
    assert_eq!((paid_in.payer, paid_in.payee), (scene.owner(), scene.row()));
    assert_eq!(
        (paid_in.amount, paid_in.kind),
        (300, TransferKind::Transfer)
    );
    scene.run_closed(4);
}

#[test]
fn a_debt_the_owner_cannot_pay_holds_the_closing_back() {
    let mut scene = Scene::new();
    scene.set_cash(-300, 299);
    let (cash, since) = (scene.cash(), scene.sim.world().journal.records().len());

    scene.close();

    assert!(scene.level() > 0, "it waits");
    assert_eq!(scene.cash(), cash);
    assert_eq!(scene.payments(since), []);

    scene.set_cash(-300, 300);
    scene.close();
    scene.assert_row_is_empty();
    assert_eq!(scene.cash(), (0, 0));
}

#[test]
fn the_input_store_passes_to_the_owner_with_its_cost() {
    let mut scene = Scene::new();
    let f = scene.f;
    let store = scene.sim.context_mut().world.get_mut::<InputStore>();
    let good = store.slots(f).iter().find(|s| s.qty > 1).unwrap().good;
    store.take(f, good, 2);
    assert_eq!(store.add_with_basis(f, good, 2, Some(COST)), 0);
    let stored = store.held(f, good);
    let before = scene.lots_of(scene.owner()).len() + scene.lots_of(scene.row()).len();
    let (money, goods) = (scene.money(), scene.goods());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.money(), money);
    assert_eq!(scene.goods(), goods);
    let markets = scene.sim.world().get::<MarketStore>();
    let listed = scene.lots_of(scene.owner());
    assert!(listed.len() > before);
    let of_good = listed
        .iter()
        .filter(|(cell, _)| markets.cell_good[*cell] == good);
    assert!(
        of_good
            .clone()
            .map(|(_, l)| i64::from(l.units))
            .sum::<i64>()
            >= stored
    );
    assert!(of_good
        .clone()
        .any(|(_, lot)| lot.units == 2 && lot.basis == Some(COST)));
    scene.run_closed(4);
}

#[test]
fn goods_on_the_way_land_with_the_owner() {
    let mut scene = Scene::new();
    let (row, owner, turn) = (scene.row(), scene.owner(), scene.sim.turn());
    let (cell, _) = scene.lots_of(row)[0];
    let ctx = scene.sim.context_mut();
    let good = ctx.world.get::<MarketStore>().cell_good[cell];
    let starts = &ctx.world.get::<MarketStore>().market_cell_start;
    let node = starts.partition_point(|&start| start as usize <= cell) as i32 - 1;
    let poster = Poster::Facility(scene.f as i32);
    let board = ctx.world.get_mut::<RequestBoard>();
    let request = board.push(Request::new(NewRequest {
        poster,
        node,
        good,
        min_grade: fes_core::QualityGrade::Low,
        quantity: 9,
        reward: 0,
        posted: turn,
        deadline: turn + 10,
    }));
    assert_eq!(board.send_flight(request, 9, node, turn + 2), Some(0));
    let goods = scene.goods();

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.goods(), goods);
    let world = &mut scene.sim.context_mut().world;
    fes_sim::agents::requests::settle::land_flights(world, turn + 2);
    assert_eq!(world.get::<RequestBoard>().in_flight_to(poster, good), 0);
    scene.assert_row_is_empty();
    assert_eq!(scene.goods(), goods);
    let held = scene.lots_of(owner);
    assert!(held.iter().any(|(at, lot)| *at == cell && lot.units == 9));
}

#[test]
fn a_facility_with_goods_in_anothers_cart_closes_once_they_are_free() {
    let mut scene = Scene::new();
    let row = scene.row();
    let good = {
        let markets = scene.sim.world().get::<MarketStore>();
        markets.cell_good[scene.lots_of(row)[0].0]
    };
    let holder = fes_sim::agents::cargo::merchant_holder(0);
    let cargo = scene.sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(holder, good, 3);
    let lot = cargo.take_with_basis(holder, good, 3)[0];
    cargo.add_titled_lot(holder, good, row, None, lot);
    let unsold = scene.lots_of(row);

    scene.close();

    assert!(scene.level() > 0, "it waits");
    assert_eq!(scene.lots_of(row), unsold);

    let cargo = scene.sim.context_mut().world.get_mut::<CargoTable>();
    cargo.take_for_owner(holder, good, row, 3);
    scene.lose_money();
    scene.close();
    scene.assert_row_is_empty();
}

#[test]
fn saving_across_the_closing_week_changes_nothing() {
    let mut scene = Scene::new();
    let load = |sim: &Simulation| {
        let services = &sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &sim.save()).expect("load")
    };
    // The books are read in the new year's first week.
    let mut before = load(&scene.sim);
    let mut weeks = 0;
    while scene.level() > 0 {
        assert!(weeks < 2, "the next week closes it");
        scene.sim.step().unwrap();
        before.step().unwrap();
        weeks += 1;
    }
    scene.assert_row_is_empty();
    assert_saved_and_loaded(&scene.sim);
    let mut after = load(&scene.sim);
    for _ in 0..3 {
        for sim in [&mut scene.sim, &mut before, &mut after] {
            sim.step().unwrap();
        }
        assert_eq!(scene.sim.world_hash(), before.world_hash());
        assert_eq!(scene.sim.world_hash(), after.world_hash());
    }
    scene.assert_row_is_empty();
}
