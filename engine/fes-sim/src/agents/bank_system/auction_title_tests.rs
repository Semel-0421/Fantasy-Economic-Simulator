use super::*;
use crate::agents::credit::SecuredBill;
use crate::agents::facilities::OWNER_BANK;
use crate::agents::money_ledger::family_at;
use crate::agents::private_banks::{deposits::CustodyTable, fund::FundTable};
use crate::agents::requests::settle::land_flights;
use crate::agents::requests::{NewRequest, Poster};
use crate::agents::BillRoom;
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::economy::{HouseholdCash, MarketStore};
use crate::testing::requests::post_funded;
use crate::{Simulation, SimulationBuilder};
use fes_core::{testing::free_data_dir, QualityGrade};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

const RESERVE: i64 = 5;
const STOCK: i32 = 4;
const BILL: u64 = 77;

pub(super) fn map() -> MapDef {
    MapDef::load(&FileDataSource::new(free_data_dir())).unwrap()
}

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.international_balance = false;
    db.config.npc_loan_max_reserve_share = Fx::from_permille(0);
    (db, map())
}

/// A bill of the facility on one unit of its shelf; its id.
pub(super) fn pledged_bill(rig: &mut Rig) -> u64 {
    let (cell, seller) = (rig.cell, rig.seller());
    assert!(rig.markets().pledge(cell, seller, 1, BILL));
    let bill = SecuredBill {
        id: BILL,
        borrower: seller,
        lender: Account::Group(rig.family as i32),
        cell,
        face: 3,
        advance: 3,
        balance: 3,
        due: 9,
        recourse: false,
        guarantor: -1,
        payable_at: -1,
    };
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<BillRoom>().secured.push(bill);
    BILL
}

/// A request of the facility with one unit on its way until turn 9.
pub(super) fn flying_request(rig: &mut Rig) {
    let node = rig.sim.world().get::<FacilityTable>().node[rig.f];
    let request = NewRequest {
        poster: Poster::Facility(rig.f as i32),
        node,
        good: 0,
        min_grade: QualityGrade::Low,
        quantity: 1,
        reward: 1,
        posted: 0,
        deadline: 9,
    };
    let world = &mut rig.sim.context_mut().world;
    // Paid by others: the facility itself may be failing.
    let r = post_funded(world, request, Account::Households(node));
    world.journal.clear();
    let board = world.get_mut::<RequestBoard>();
    assert_eq!(board.send_flight(r, 1, node, 9), Some(1));
}

/// A bank-held facility with a due auction, a funded local family and unsold output on the shelf.
pub(super) struct Rig {
    pub sim: Simulation,
    pub f: usize,
    pub cell: usize,
    pub family: usize,
}

impl Rig {
    pub fn new() -> Self {
        Self::with(|_| {})
    }

    pub fn with(change: impl FnOnce(&mut GameDatabase)) -> Self {
        Self::on(map(), change)
    }

    pub fn on(map: MapDef, change: impl FnOnce(&mut GameDatabase)) -> Self {
        let (mut db, _) = definitions();
        change(&mut db);
        let mut sim = SimulationBuilder::new(db, map, 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let db = Arc::clone(&ctx.services.database);
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let turn = ctx.turn();
        let world = &mut ctx.world;
        let markets = world.get::<MarketStore>();
        let facilities = world.get::<FacilityTable>();
        let (f, cell) = (0..facilities.count())
            .filter(|&f| banks.nation_of(nodes, facilities.node[f]) == 0)
            .find_map(|f| {
                let node = facilities.node[f] as usize;
                let cell = (0..db.goods.len() as i32)
                    .find_map(|good| markets.try_find_cell(node, good))?;
                Some((f, cell))
            })
            .unwrap();
        let node = facilities.node[f];
        let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
        let family = family_at(world, &db.config, node) as usize;
        let groups = world.get_mut::<GroupTable>();
        groups.cash[family] = 1_000;
        let former = (0..groups.count())
            .find(|&g| g != family && groups.node[g] == node)
            .unwrap();
        let facilities = world.get_mut::<FacilityTable>();
        facilities.owner[f] = OWNER_BANK;
        facilities.group[f] = former as i32;
        facilities.cash[f] = db.config.facility_start_cash[tier];
        let auctions = world.get_mut::<AuctionTable>();
        auctions.facility.push(f as i32);
        auctions.lender.push(0);
        auctions.closes_turn.push(turn);
        auctions.reserve_price.push(RESERVE);
        auctions.player_bid.push(0);
        auctions.for_player_loan.push(0);
        let markets = world.get_mut::<MarketStore>();
        markets.price[cell] = 10;
        let basis = InventoryBasis {
            book: 12,
            group: None,
            tax: None,
        };
        assert!(markets.consign_owned_with_basis(cell, Account::Facility(f as i32), STOCK, basis));
        world.journal.clear();
        Self {
            sim,
            f,
            cell,
            family,
        }
    }

    pub fn seller(&self) -> Account {
        Account::Facility(self.f as i32)
    }

    pub fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut::<MarketStore>()
    }

    pub fn close_due(&mut self) {
        self.with_bank(|bank| bank.close_due_auctions());
    }

    pub fn with_bank<R>(&mut self, ask: impl FnOnce(&mut Bank) -> R) -> R {
        let ctx = self.sim.context_mut();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        let turn = ctx.turn();
        ask(&mut Bank {
            world: &mut ctx.world,
            events: &mut ctx.events,
            offers: &mut BondOffers::default(),
            r,
            services: &ctx.services,
            schedule: &ctx.schedule,
            turn,
            spent_loans: 0,
        })
    }

    pub fn sold(&self) -> bool {
        let world = self.sim.world();
        world.get::<AuctionTable>().count() == 0
            && world.get::<FacilityTable>().owner[self.f] == OWNER_NPC
    }

    pub fn coins(&self) -> i64 {
        let world = self.sim.world();
        let bank = world.get::<BankState>();
        [
            &world.get::<GroupTable>().cash,
            &world.get::<FacilityTable>().cash,
            &world.get::<HouseholdCash>().cash,
            &world.get::<PlayerState>().coins,
            &bank.reserve,
            &bank.international_reserve,
            &bank.national_custody,
            &world.get::<CustodyTable>().vault,
            &world.get::<FundTable>().coins,
        ]
        .into_iter()
        .flatten()
        .sum()
    }

    /// The facility's units of the rigged good on the shelf.
    pub fn stock(&self) -> i32 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.title_units(self.cell, self.seller())
    }

    pub fn shelf(&self) -> Vec<(usize, LotFill)> {
        self.sim
            .world()
            .get::<MarketStore>()
            .titled_lots()
            .collect()
    }

    pub fn assert_held(&mut self) {
        let opening = self.sim.world().hash();
        self.close_due();
        assert!(!self.sold());
        assert_eq!(self.sim.world().hash(), opening);
        assert!(self.sim.world().journal.records().is_empty());
    }
}

#[test]
fn an_operating_facility_is_sold_with_its_unsold_stock() {
    let mut rig = Rig::new();
    let (coins, shelf, stock) = (rig.coins(), rig.shelf(), rig.stock());
    let family_cash = rig.sim.world().get::<GroupTable>().cash[rig.family];

    rig.close_due();

    assert!(rig.sold());
    let world = rig.sim.world();
    assert_eq!(world.get::<FacilityTable>().group[rig.f], rig.family as i32);
    assert_eq!(
        world.get::<GroupTable>().cash[rig.family],
        family_cash - RESERVE
    );
    assert_eq!(rig.coins(), coins);
    assert_eq!(rig.shelf(), shelf, "every lot stays, at its book cost");
    assert!(stock >= STOCK);
    assert_eq!(rig.stock(), stock);
}

#[test]
fn a_lot_reserved_for_a_buyer_passes_with_the_facility() {
    let mut rig = Rig::new();
    let (cell, seller) = (rig.cell, rig.seller());
    let markets = rig.markets();
    let held: Vec<_> = markets
        .titled_lots()
        .filter(|&(at, lot)| at == cell && lot.owner == seller)
        .map(|(_, lot)| LotFill { units: 1, ..lot })
        .collect();
    let units: i32 = held.iter().map(|lot| lot.units).sum();
    markets.lots.reserve_order(cell, 0, 0, held);
    let (coins, shelf) = (rig.coins(), rig.shelf());

    rig.close_due();

    assert!(rig.sold());
    assert_eq!((rig.coins(), rig.shelf()), (coins, shelf));
    let (_, kept) = rig.markets().lots.release_order(cell, 0, units);
    assert_eq!(kept.iter().map(|lot| lot.units).sum::<i32>(), units);
    assert!(kept.iter().all(|lot| lot.owner == seller));
}

#[test]
fn the_players_winning_bid_takes_a_producing_facility() {
    let mut rig = Rig::new();
    let bid = RESERVE + 3;
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<PlayerState>().coins.fill(bid);
    world.get_mut::<AuctionTable>().player_bid[0] = bid;
    let (coins, shelf) = (rig.coins(), rig.shelf());
    let family_cash = rig.sim.world().get::<GroupTable>().cash[rig.family];

    rig.close_due();

    let world = rig.sim.world();
    assert_eq!(world.get::<AuctionTable>().count(), 0);
    assert_eq!(world.get::<FacilityTable>().owner[rig.f], OWNER_PLAYER);
    assert_eq!(world.get::<GroupTable>().cash[rig.family], family_cash);
    assert_eq!((rig.coins(), rig.shelf()), (coins, shelf));
}

#[test]
fn a_secured_bill_holds_the_handover_until_it_is_settled() {
    let mut rig = Rig::new();
    let bill = pledged_bill(&mut rig);
    rig.assert_held();

    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<BillRoom>().secured.clear();
    rig.markets().release_pledge(bill);
    rig.close_due();
    assert!(rig.sold());
}

#[test]
fn a_request_in_flight_holds_the_handover() {
    let mut rig = Rig::new();
    flying_request(&mut rig);
    rig.assert_held();

    land_flights(&mut rig.sim.context_mut().world, 9);
    rig.close_due();
    assert!(rig.sold());
}

#[test]
fn a_sale_with_stock_saves_and_loads_to_the_same_bytes() {
    let mut rig = Rig::new();
    rig.close_due();
    assert!(rig.sold());
    let saved = rig.sim.save();
    let (db, map) = definitions();
    let loaded = Simulation::load(db, map, &saved).unwrap();
    assert_eq!(loaded.world().hash(), rig.sim.world().hash());
    assert_eq!(loaded.save(), saved);
}
