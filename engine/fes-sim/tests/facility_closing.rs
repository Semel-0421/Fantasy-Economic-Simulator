//! What a facility holds passes to its owner when it closes for good.
use crate::common;

use common::{assert_saved_and_loaded, build_sample, continent_count, continent_money};
use fes_sim::agents::asset_prices::{households_holder, share_price, Refs};
use fes_sim::agents::bond_desk::group_holder;
use fes_sim::agents::facilities::OWNER_NPC;
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::private_banks::fund::{fund_holder, FundTable};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::requests::{NewRequest, Poster, Request};
use fes_sim::agents::{
    BondTable, CargoTable, FacilityTable, GroupTable, IncomeTaxState, InputStore, NpcLoanTable,
    RequestBoard, ShareTable, ShortTable,
};
use fes_sim::economy::markets::{InventoryBasis, LotFill};
use fes_sim::economy::{clear_market_order, MarketOrder, MarketStore};
use fes_sim::seasons::crops::StandingCrops;
use fes_sim::stats::losses::CarryingLossCause;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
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
        Self::of(|_, _| true)
    }

    /// The scene with a facility of the wanted kind.
    fn of(wanted: impl Fn(&Simulation, usize) -> bool) -> Self {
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
                    && wanted(&sim, f)
            })
            .expect("a facility with inputs and unsold goods");
        let group = facilities.group[f];
        let mut scene = Self { sim, f, group };
        scene.hold(&[]);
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

    fn nation(&self) -> i32 {
        let ctx = self.sim.context();
        let node = ctx.world.get::<FacilityTable>().node[self.f];
        let nodes = ctx.services.get::<NodeTable>();
        ctx.services.get::<NodeBanks>().nation_of(nodes, node)
    }

    /// The private banks of its nation: the postal bank and the trade bank.
    fn banks(&self) -> [i32; 2] {
        let banks = self.sim.world().get::<PrivateBanks>();
        banks.of_nation(self.nation())
    }

    /// Every kind of holder in its nation: the households, a bank and a fund.
    fn holders(&self) -> [i32; 3] {
        let [postal, trade] = self.banks();
        [households_holder(self.nation()), postal, fund_holder(trade)]
    }

    /// Only these hold shares of `f` outside its group, and no share is sold short.
    fn hold(&mut self, holders: &[(i32, i32)]) {
        let (f, world) = (self.f as i32, &mut self.sim.context_mut().world);
        let shorts = world.get_mut::<ShortTable>();
        while let Some(&r) = shorts.rows_of(false, f).first() {
            shorts.remove_row_swap_back(r);
        }
        let shares = world.get_mut::<ShareTable>();
        while let Some(r) = shares.facility.iter().position(|&of| of == f) {
            shares.remove_row_swap_back(r);
        }
        for &(holder, count) in holders {
            shares.add(f, holder, count);
        }
    }

    /// The fund among the holders sells `count` shares short; the households hold them.
    fn sell_short(&mut self, count: i32) {
        let (f, [homes, _, fund]) = (self.f as i32, self.holders());
        let [_, bank] = self.banks();
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<ShareTable>().add(f, homes, count);
        let shorts = world.get_mut::<ShortTable>();
        shorts.add(fund, false, f, bank, count);
    }

    /// What the owner passed on as dividends: to households, to groups and to funds.
    fn passed_on(&self, since: usize) -> [i64; 3] {
        let mut paid = [0; 3];
        let records = &self.sim.world().journal.records()[since..];
        let owner = self.owner();
        let passed = records.iter().filter(|r| r.payer == owner);
        for record in passed.filter(|r| r.kind == TransferKind::Dividend) {
            let to = match record.payee {
                Account::Households(_) => 0,
                Account::Group(_) => 1,
                Account::BankFund(_) => 2,
                other => panic!("no holder: {other:?}"),
            };
            paid[to] += record.amount;
        }
        paid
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
        let f = self.f as i32;
        assert!(!world.get::<ShareTable>().facility.contains(&f), "no share");
        let shorts = world.get::<ShortTable>();
        assert_eq!(shorts.total_held(false, f), 0, "no short sale");
        let crops = world.get::<StandingCrops>();
        assert_eq!(crops.lines(self.f), [], "nothing in the field");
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

/// Closes with `cash` of 100 shares, `counts` of them with the outside holders, and checks what
/// each of them and the owner gets.
fn close_with_holders(cash: i64, counts: [i32; 3], parts: [i64; 3]) {
    let mut scene = Scene::new();
    let holders = scene.holders();
    let held: Vec<_> = holders.into_iter().zip(counts).collect();
    scene.hold(&held);
    scene.set_cash(cash, 1_000);
    let (money, since) = (scene.money(), scene.sim.world().journal.records().len());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.passed_on(since), parts);
    let rest = cash - parts.iter().sum::<i64>();
    assert_eq!(scene.cash(), (0, 1_000 + rest));
    assert_eq!(scene.money(), money);
    scene.run_closed(4);
}

#[test]
fn an_owner_of_every_share_keeps_all_the_cash() {
    close_with_holders(501, [0, 0, 0], [0, 0, 0]);
}

#[test]
fn outside_holders_are_paid_by_their_shares() {
    close_with_holders(1_000, [20, 17, 12], [200, 170, 120]);
}

#[test]
fn the_rounding_of_an_odd_share_count_stays_with_the_owner() {
    close_with_holders(501, [7, 5, 1], [35, 25, 5]);
}

#[test]
fn outside_holders_of_a_facility_without_cash_get_and_pay_nothing() {
    close_with_holders(0, [20, 17, 12], [0, 0, 0]);
    close_with_holders(-300, [20, 17, 12], [0, 0, 0]);
}

#[test]
fn a_fund_pays_the_households_for_the_shares_it_sold_short() {
    let mut scene = Scene::new();
    let [homes, _, _] = scene.holders();
    scene.hold(&[(homes, 20)]);
    scene.sell_short(10);
    scene.set_cash(1_000, 1_000);
    let (money, since) = (scene.money(), scene.sim.world().journal.records().len());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.passed_on(since), [200, 0, 0]);
    assert_eq!(scene.cash(), (0, 1_800), "the owner pays no lent share");
    let records = &scene.sim.world().journal.records()[since..];
    let of_fund = |r: &&Record| {
        matches!(
            (r.payer, r.payee),
            (Account::BankFund(_), Account::Households(_))
        )
    };
    let paid: i64 = records.iter().filter(of_fund).map(|r| r.amount).sum();
    assert_eq!(paid, 100);
    assert_eq!(scene.money(), money);
    scene.run_closed(4);
}

/// A fund without coins sells a share to pay for its short sale, and the owner buys it back.
#[test]
fn a_buy_back_by_the_owner_leaves_the_holders_their_part() {
    let mut scene = Scene::new();
    let ([_, bank, fund], [_, trade]) = (scene.holders(), scene.banks());
    scene.sell_short(10);
    let f = scene.f;
    let ctx = scene.sim.context_mut();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let other = (0..facilities.count())
        .find(|&o| o != f && facilities.node[o] == facilities.node[f] && facilities.level[o] > 0)
        .expect("a neighbour");
    facilities.group[other] = scene.group;
    let shares = ctx.world.get_mut::<ShareTable>();
    while let Some(r) = shares.holder.iter().position(|&h| h == fund) {
        shares.remove_row_swap_back(r);
    }
    shares.add(f as i32, bank, 39);
    shares.add(other as i32, fund, 1);
    for holder in &mut ctx.world.get_mut::<BondTable>().holder {
        if *holder == fund {
            *holder = group_holder(bank);
        }
    }
    ctx.world.get_mut::<FundTable>().coins[trade as usize] = 0;
    let services = &ctx.services;
    let refs = Refs {
        db: &services.database,
        nodes: services.get::<NodeTable>(),
        banks: services.get::<NodeBanks>(),
    };
    // Enough for the share, not for the share and the bank's part.
    let cash = share_price(&ctx.world, refs, other) * 3 / 2;
    scene.set_cash(cash, 0);
    let since = scene.sim.world().journal.records().len();

    scene.close();

    let shares = scene.sim.world().get::<ShareTable>();
    assert_eq!(shares.held(other as i32, fund), 0, "the fund sold it");
    assert_eq!(scene.passed_on(since), [0, cash * 39 / 100, 0]);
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

/// A crop is no stock: it cannot pass to the owner, and nobody brings it in.
#[test]
fn the_crop_of_a_closed_farm_is_lost_with_its_cost() {
    let mut scene = Scene::of(|sim, f| sim.world().get::<StandingCrops>().is_standing(f));
    let (f, row) = (scene.f, scene.row());
    let crops = scene.sim.context_mut().world.get_mut::<StandingCrops>();
    let good = crops.lines(f)[0].good;
    crops.grow(f, good, 40, Some(COST));
    crops.begin(f, i32::MAX, 1_000);
    crops.grow(f, good, 60, Some(COST));
    let lines = crops.lines(f).to_vec();
    let units: i64 = lines.iter().map(|l| l.growing + l.target - l.taken).sum();
    let cost: i64 = lines
        .iter()
        .map(|l| l.growing_cost.book + l.cost.book)
        .sum();
    let (money, goods) = (scene.money(), scene.goods());

    scene.close();

    scene.assert_row_is_empty();
    assert_eq!(scene.money(), money);
    assert_eq!(scene.goods(), goods, "no crop became stock");
    let losses = &scene.sim.world().inventory_write_offs().current;
    let lost = losses
        .iter()
        .filter(|(key, _)| key.owner == row && key.cause == CarryingLossCause::AbandonedCrop);
    let (n, book) = lost.fold((0, 0), |(n, book), (_, row)| {
        (n + row.known_units, book + row.legal_cost)
    });
    assert_eq!((n, book), (units, i128::from(cost)));
    assert_saved_and_loaded(&scene.sim);
    scene.run_closed(4);
}

#[test]
fn goods_on_the_way_hold_the_closing_back() {
    let mut scene = Scene::new();
    let (row, turn) = (scene.row(), scene.sim.turn());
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
    assert!(scene.level() > 0, "it waits");
    assert_eq!(scene.goods(), goods);

    let world = &mut scene.sim.context_mut().world;
    fes_sim::agents::requests::settle::land_flights(world, turn + 2);
    assert_eq!(world.get::<RequestBoard>().in_flight_to(poster, good), 0);
    scene.lose_money();
    scene.close();
    scene.assert_row_is_empty();
    assert_eq!(scene.goods(), goods);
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
    save_across_the_closing_week(Scene::new());
}

#[test]
fn saving_across_the_closing_week_with_outside_holders_changes_nothing() {
    let mut scene = Scene::new();
    let holders = scene.holders();
    scene.hold(&[(holders[0], 20), (holders[1], 17), (holders[2], 12)]);
    scene.sell_short(10);
    save_across_the_closing_week(scene);
}

fn save_across_the_closing_week(mut scene: Scene) {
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
