use super::super::estate::{estate_goods, pay_estates};
use super::super::rig::Solo;
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::{AgentTable, CargoTable, FacilityTable, MerchantSystem};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::SimClock;

const LOAD: i32 = 7;

/// A row that reached a full shelf at home in week 10 with a load of its group's.
struct Held {
    solo: Solo,
    system: MerchantSystem,
    cell: usize,
    good: i32,
}

impl Held {
    fn new() -> Self {
        let mut solo = Solo::new(1_000);
        let (home, row, owner) = (solo.home, solo.row, Account::Group(solo.owner));
        let world = solo.world_mut();
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.market_cell_start[home as usize] as usize;
        let good = markets.cell_good[cell];
        let room = markets.consign_room(cell);
        assert!(markets.consign_owned(cell, Account::Households(home), room));
        let lot = CargoLot::new(LOAD, None).with_open_title(owner);
        world.get_mut::<FacilityTable>().level.fill(0);
        let cargo = world.get_mut::<CargoTable>();
        cargo.add_lot(merchant_holder(row), good, lot);
        let agents = world.get_mut::<AgentTable>();
        agents.mode[1..].fill(0);
        agents.destination[row as usize] = home;
        agents.arrival_turn[row as usize] = 10;
        Self {
            solo,
            system: MerchantSystem::default(),
            cell,
            good,
        }
    }

    /// (still held, units aboard, units in the estate)
    fn step_to(&mut self, week: i32) -> (bool, i32, i32) {
        self.solo.world_mut().get_mut::<SimClock>().turn = week;
        self.system.run_detailed(self.solo.ctx());
        let world = self.solo.world();
        let cargo = world.get::<CargoTable>();
        (
            world.get::<AgentTable>().held_arrival(0).is_some(),
            cargo.quantity_of(merchant_holder(0), self.good),
            estate_goods(world).map(|(_, _, _, lot)| lot.units).sum(),
        )
    }
}

#[test]
fn a_held_arrival_ends_after_the_wait() {
    let mut held = Held::new();
    assert_eq!(held.step_to(22), (true, LOAD, 0));
    assert_eq!(held.step_to(23), (false, 0, LOAD));
    let owner = Account::Group(held.solo.owner);
    let (of, node, good, _) = estate_goods(held.solo.world()).next().unwrap();
    assert_eq!((of, node, good), (owner, held.solo.home, held.good));
}

#[test]
fn a_held_load_leaves_the_estate_when_the_shelf_has_room() {
    let mut held = Held::new();
    held.step_to(23);
    let (cell, home) = (held.cell, held.solo.home);
    let owner = Account::Group(held.solo.owner);
    let markets = held.solo.world_mut().get_mut::<MarketStore>();
    let before = markets.owned_by(cell, owner);
    let freed = markets.withdraw_owned(cell, Account::Households(home), LOAD);
    assert_eq!(freed, LOAD);
    let ctx = held.solo.ctx();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    pay_estates(ctx, &mut budget);
    budget.put_back(&mut ctx.world);
    let world = held.solo.world();
    assert_eq!(estate_goods(world).count(), 0);
    let markets = world.get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, owner), before + LOAD);
}
