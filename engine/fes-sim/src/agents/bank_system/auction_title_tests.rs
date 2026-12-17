use super::*;
use crate::agents::credit::SecuredBill;
use crate::agents::facilities::OWNER_BANK;
use crate::agents::money_ledger::family_at;
use crate::agents::BillRoom;
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::economy::{HouseholdCash, MarketStore};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

const RESERVE: i64 = 5;
const STOCK: i32 = 4;

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.international_balance = false;
    db.config.npc_loan_max_reserve_share = Fx::from_permille(0);
    (db, MapDef::load(&source).unwrap())
}

/// A bank-held facility with a due auction, a funded local family and unsold output on the shelf.
struct Rig {
    sim: Simulation,
    f: usize,
    cell: usize,
    family: usize,
}

impl Rig {
    fn new() -> Self {
        let (db, map) = definitions();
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
        world.get_mut::<GroupTable>().cash[family] = 1_000;
        let facilities = world.get_mut::<FacilityTable>();
        facilities.owner[f] = OWNER_BANK;
        facilities.cash[f] = db.config.facility_start_cash[tier];
        let auctions = world.get_mut::<AuctionTable>();
        auctions.facility.push(f as i32);
        auctions.nation.push(0);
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

    fn seller(&self) -> Account {
        Account::Facility(self.f as i32)
    }

    fn markets(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut::<MarketStore>()
    }

    fn close_due(&mut self) {
        let ctx = self.sim.context_mut();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        let turn = ctx.turn();
        Bank {
            world: &mut ctx.world,
            events: &mut ctx.events,
            offers: &mut BondOffers::default(),
            r,
            services: &ctx.services,
            schedule: &ctx.schedule,
            turn,
            spent_loans: 0,
        }
        .close_due_auctions();
    }

    fn sold(&self) -> bool {
        let world = self.sim.world();
        world.get::<AuctionTable>().count() == 0
            && world.get::<FacilityTable>().owner[self.f] == OWNER_NPC
    }

    fn coins(&self) -> i64 {
        let world = self.sim.world();
        let bank = world.get::<BankState>();
        [
            &world.get::<GroupTable>().cash,
            &world.get::<FacilityTable>().cash,
            &world.get::<HouseholdCash>().cash,
            &world.get::<PlayerState>().coins,
            &bank.reserve,
            &bank.international_reserve,
        ]
        .into_iter()
        .flatten()
        .sum()
    }

    fn shelf(&self) -> Vec<(usize, LotFill)> {
        self.sim
            .world()
            .get::<MarketStore>()
            .titled_lots()
            .collect()
    }

    fn assert_held(&mut self) {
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
    let (coins, shelf) = (rig.coins(), rig.shelf());
    let family_cash = rig.sim.world().get::<GroupTable>().cash[rig.family];
    let reserve = rig.sim.world().get::<BankState>().reserve[0];

    rig.close_due();

    assert!(rig.sold());
    let world = rig.sim.world();
    assert_eq!(world.get::<FacilityTable>().group[rig.f], rig.family as i32);
    assert_eq!(
        world.get::<GroupTable>().cash[rig.family],
        family_cash - RESERVE
    );
    assert_eq!(world.get::<BankState>().reserve[0], reserve + RESERVE);
    assert_eq!(rig.coins(), coins);
    assert_eq!(rig.shelf(), shelf);
    let markets = world.get::<MarketStore>();
    assert_eq!(markets.title_units(rig.cell, rig.seller()), STOCK);
    let basis: i64 = rig
        .shelf()
        .iter()
        .filter(|(_, lot)| lot.owner == rig.seller())
        .filter_map(|(_, lot)| lot.basis.map(|basis| basis.book))
        .sum();
    assert_eq!(basis, 12);
}

#[test]
fn a_reserved_lot_holds_the_handover() {
    let mut rig = Rig::new();
    let (cell, seller) = (rig.cell, rig.seller());
    let markets = rig.markets();
    let held: Vec<_> = markets
        .titled_lots()
        .filter(|&(at, lot)| at == cell && lot.owner == seller)
        .map(|(_, lot)| LotFill { units: 1, ..lot })
        .collect();
    markets.lots.reserve_order(cell, 0, 0, held);
    rig.assert_held();
}

#[test]
fn a_pledged_lot_holds_the_handover_until_its_release() {
    let mut rig = Rig::new();
    let (cell, seller) = (rig.cell, rig.seller());
    assert!(rig.markets().pledge(cell, seller, 1, 77));
    rig.assert_held();
    rig.markets().release_pledge(77);
    rig.close_due();
    assert!(rig.sold());
}

#[test]
fn a_secured_bill_holds_the_handover() {
    let mut rig = Rig::new();
    let bill = SecuredBill {
        id: 77,
        borrower: rig.seller(),
        lender: Account::BankReserve(0),
        cell: rig.cell,
        face: 3,
        advance: 3,
        balance: 3,
        due: 9,
        recourse: false,
    };
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<BillRoom>().secured.push(bill);
    rig.assert_held();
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
