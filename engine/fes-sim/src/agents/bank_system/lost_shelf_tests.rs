//! The shelf lots of a facility the player loses go back into its warehouse (order S2-C, A.8).
use super::auction_title_tests::Rig;
use super::handover_tests::{Failing, DEBT, FAILING};
use super::*;
use crate::agents::cargo::{warehouse_holder, CargoLot, PLAYER_CART};
use crate::agents::production::bankruptcy::{expire_warehouse_claims, go_bankrupt};
use crate::agents::{CargoTable, OrderTable};
use crate::commands::trade::MoveCargo;
use crate::commands::{Command, CommandResult};
use crate::economy::markets::{InventoryBasis, LotFill, ShelfCustody};
use crate::economy::{HouseholdCash, MarketStore};
use crate::SimClock;

const COST: i64 = 12;

fn cost(book: i64) -> Option<InventoryBasis> {
    Some(InventoryBasis {
        book,
        ..InventoryBasis::FREE
    })
}

impl Rig {
    fn good(&self) -> i32 {
        self.sim.world().get::<MarketStore>().cell_good[self.cell]
    }

    /// Units, cost and title of what lies in the facility's warehouse.
    fn warehouse(&self) -> (i32, i64, bool) {
        let holder = warehouse_holder(self.f as i32);
        let cargo = self.sim.world().get::<CargoTable>();
        let lots = cargo.basis_lots().filter(|row| row.0 == holder);
        lots.fold((0, 0, false), |(units, book, titled), (_, good, lot)| {
            assert_eq!(good, self.good());
            let basis = lot.basis.expect("a known cost");
            (
                units + lot.units,
                book + basis.book,
                titled || lot.title().is_some(),
            )
        })
    }

    fn own_shelf(&self) -> Vec<(usize, LotFill)> {
        let mut lots = self.shelf();
        lots.retain(|(_, lot)| lot.owner == self.seller());
        lots
    }

    /// Two units of the good on the shelf of another town.
    fn consign_far(&mut self) -> usize {
        let (good, seller, home) = (self.good(), self.seller(), self.cell);
        let markets = self.markets();
        let home = markets.market_for_cell(home) as usize;
        let far = (0..markets.market_cell_start.len())
            .filter(|&market| market != home)
            .find_map(|market| markets.try_find_cell(market, good))
            .unwrap();
        let basis = cost(5).unwrap();
        assert!(markets.consign_owned_with_basis(far, seller, 2, basis));
        far
    }

    /// A household order holds one unit of the facility, which stands last in the cell.
    fn order_one(&mut self) {
        let (cell, turn) = (self.cell as i32, self.sim.turn());
        let before = self
            .shelf()
            .into_iter()
            .filter(|&(at, lot)| at == self.cell && lot.owner != self.seller());
        let units = before.map(|(_, lot)| lot.units).sum::<i32>() + 1;
        let world = &mut self.sim.context_mut().world;
        let node = world.get::<FacilityTable>().node[self.f];
        let purse = world.household_account_node(node) as usize;
        world.get_mut::<HouseholdCash>().cash[purse] += 1_000_000;
        world
            .get_mut::<OrderTable>()
            .add(-1, node, cell, units, turn, 0);
        self.order_week();
    }

    fn take_out(&mut self, quantity: i32) -> CommandResult {
        let take = MoveCargo {
            facility: self.f as i32,
            good: self.good(),
            quantity,
            to_warehouse: false,
        };
        let result = take.validate(self.sim.context());
        if matches!(result, CommandResult::Ok) {
            take.apply(self.sim.context_mut());
        }
        result
    }

    fn claim_until(&self) -> i32 {
        self.sim
            .world()
            .get::<FacilityTable>()
            .warehouse_claim_until[self.f]
    }
}

#[test]
fn a_bankrupt_players_free_lots_at_home_go_back_and_can_be_taken_out() {
    let mut rig = Rig::with(|db| db.config.order_lead_weeks = 0).failing(Failing::Player);
    let (f, home) = (rig.f, rig.cell);
    let far = rig.consign_far();
    rig.order_one();
    rig.owe_storage();
    let stock = rig.stock();
    let coins = rig.coins();
    let node = rig.sim.world().get::<FacilityTable>().node[f];
    rig.sim.context_mut().world.get_mut::<PlayerState>().node = node;

    go_bankrupt(rig.sim.context_mut(), f);

    let left = rig.own_shelf();
    let at = |cell| left.iter().filter(move |lot| lot.0 == cell);
    assert_eq!(at(home).map(|lot| lot.1.units).sum::<i32>(), 1, "reserved");
    let kept = at(home).map(|lot| lot.1.basis.unwrap().book).sum::<i64>();
    let there: Vec<_> = at(far).map(|lot| (lot.1.units, lot.1.basis)).collect();
    assert_eq!(there, [(2, cost(5))]);
    assert_eq!(rig.warehouse(), (stock - 1, COST - kept, false));
    assert_eq!(rig.coins(), coins);
    assert_eq!((rig.storage_owed(), rig.storage_written_off()), (DEBT, 0));
    let stored = rig.warehouse();
    rig.reload();
    assert_eq!(rig.warehouse(), stored);

    assert!(matches!(rig.take_out(1), CommandResult::Ok));
    let cart = |rig: &Rig| {
        let cargo = rig.sim.world().get::<CargoTable>();
        cargo.quantity_of(PLAYER_CART, rig.good())
    };
    assert_eq!((cart(&rig), rig.warehouse().0), (1, stock - 2));
    let until = rig.claim_until();
    rig.sim.context_mut().world.get_mut::<SimClock>().turn = until;
    expire_warehouse_claims(rig.sim.context_mut());
    assert_eq!(rig.warehouse().0, 0);
    assert!(!matches!(rig.take_out(1), CommandResult::Ok));
    assert_eq!(cart(&rig), 1);
}

/// The facility made what it had on the shelf, so nothing of it is marked. What the player put
/// there from the cart stays the player's, with its mark.
#[test]
fn only_the_players_own_lot_on_the_lost_shelf_is_marked() {
    let mut rig = Rig::new().failing(Failing::Player);
    let (f, cell, good, stock) = (rig.f, rig.cell, rig.good(), rig.stock());
    let player = Account::Player(0);
    let lot = CargoLot::new(2, cost(5)).bought_on_order(true);
    assert!(rig.markets().consign_cargo(cell, player, lot));

    go_bankrupt(rig.sim.context_mut(), f);

    let cargo = rig.sim.world().get::<CargoTable>();
    let holder = warehouse_holder(f as i32);
    let filling = cargo.filling_quantity(holder, good);
    assert_eq!((rig.warehouse().0, filling), (stock, stock));
    let back = rig.markets().withdraw_cargo(cell, player, 2);
    assert_eq!(back, [lot]);
}

#[test]
fn a_lot_under_an_agent_stays_on_the_shelf() {
    let mut rig = Rig::new().failing(Failing::Player);
    let (f, cell, seller) = (rig.f, rig.cell, rig.seller());
    let stock = rig.stock();
    let custody = ShelfCustody {
        contract: 0,
        custodian: Account::Group(rig.family as i32),
    };
    let lot = (seller, 2, cost(5), None);
    assert!(rig.markets().consign_agency(cell, lot, custody).is_some());

    go_bankrupt(rig.sim.context_mut(), f);

    let left = rig.own_shelf();
    assert_eq!(left.len(), 1);
    assert_eq!((left[0].1.units, left[0].1.agency), (2, Some(custody)));
    assert_eq!(rig.warehouse(), (stock, COST, false));
}

#[test]
fn an_npc_facility_leaves_its_lots_on_the_shelf() {
    for how in FAILING.into_iter().filter(|&how| how != Failing::Player) {
        let mut rig = Rig::new().failing(how);
        let (f, shelf) = (rig.f, rig.shelf());
        go_bankrupt(rig.sim.context_mut(), f);
        assert_eq!(rig.shelf(), shelf, "{how:?}");
        assert_eq!(rig.warehouse().0, 0, "{how:?}");
    }
}

#[test]
fn a_facility_lost_for_the_players_loan_gives_its_lots_back_at_the_sale() {
    let mut rig = Rig::with_storage_fee();
    rig.owe_storage();
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<AuctionTable>().for_player_loan[0] = 1;
    let (stock, coins) = (rig.stock(), rig.coins());

    rig.close_due();

    assert!(rig.sold());
    assert_eq!(rig.coins(), coins);
    assert!(rig.own_shelf().is_empty());
    assert_eq!(rig.warehouse(), (stock, COST, false));
    assert_eq!((rig.storage_owed(), rig.storage_written_off()), (0, DEBT));
    let weeks = rig
        .sim
        .context()
        .services
        .database
        .config
        .lost_warehouse_weeks;
    assert_eq!(rig.claim_until(), rig.sim.turn() + weeks);
    rig.reload();
    assert_eq!(rig.warehouse(), (stock, COST, false));
}

#[test]
fn a_facility_the_player_wins_back_keeps_its_lots_on_the_shelf() {
    let mut rig = Rig::new();
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<PlayerState>().coins.fill(8);
    let auctions = world.get_mut::<AuctionTable>();
    (auctions.for_player_loan[0], auctions.player_bid[0]) = (1, 8);
    let shelf = rig.shelf();
    rig.close_due();
    let facilities = rig.sim.world().get::<FacilityTable>();
    assert_eq!(facilities.owner[rig.f], OWNER_PLAYER);
    assert_eq!((rig.shelf(), rig.warehouse().0), (shelf, 0));
}
