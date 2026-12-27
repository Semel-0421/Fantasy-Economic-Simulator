use crate::common;

use common::build_sample;
use fes_sim::agents::order_system::{cancel_buy_order, place_buy_order, OrderSystem};
use fes_sim::agents::{AgentTable, FacilityTable, OrderTable, PurseState};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{SimClock, Simulation, System};

fn assert_reserved(
    world: &fes_sim::WorldState,
    cell: usize,
    opening: i64,
    records: usize,
    goods: usize,
) {
    let ready = world.get::<OrderTable>().ready_turn[0];
    assert!(ready >= 0);
    assert_eq!(world.get::<MarketStore>().owned_units(cell), 1);
    assert_eq!(world.get::<FacilityTable>().cash[0], opening);
    assert_eq!(world.get::<AgentTable>().cash[0], 0);
    assert_eq!(world.journal.records().len(), records);
    assert_eq!(world.journal.goods().len(), goods);
}

#[test]
fn made_to_order_holds_title_through_reload_and_pays_only_on_collection() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[0];
    let market = world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    market.price[cell] = 10;
    market.stock[cell] = 0;
    let seller = Account::Facility(0);
    assert!(market.consign_owned(cell, seller, 3));
    world.get_mut::<AgentTable>().cash[0] = 20;
    let opening = world.get::<FacilityTable>().cash[0];
    let float = world.get::<PurseState>().float.clone();
    let records = world.journal.records().len();
    let goods = world.journal.goods().len();
    world
        .get_mut::<OrderTable>()
        .add(0, node, cell as i32, 2, 0, 0);
    OrderSystem.execute(sim.context_mut()).unwrap();
    let world = sim.world();
    let ready = world.get::<OrderTable>().ready_turn[0];
    assert_reserved(world, cell, opening, records, goods);
    let services = &sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert_reserved(loaded.world(), cell, opening, records, goods);
    loaded.context_mut().world.get_mut::<SimClock>().turn = ready;
    OrderSystem.execute(loaded.context_mut()).unwrap();
    let world = loaded.world();
    assert_eq!(world.get::<FacilityTable>().cash[0], opening + 20);
    assert_eq!(world.get::<AgentTable>().cash[0], 0);
    assert_eq!(world.get::<OrderTable>().count(), 0);
    sim.context_mut().world.get_mut::<SimClock>().turn = ready;
    OrderSystem.execute(sim.context_mut()).unwrap();
    let world = sim.world();
    assert_eq!(world.get::<FacilityTable>().cash[0], opening + 20);
    assert_eq!(world.get::<AgentTable>().cash[0], 0);
    assert_eq!(world.get::<PurseState>().float, float);
    assert_eq!(world.get::<MarketStore>().owned_units(cell), 1);
    assert_eq!(world.get::<OrderTable>().count(), 0);
    let sale = &world.journal.goods()[goods];
    assert_eq!(
        (sale.buyer, sale.seller, sale.qty, sale.value),
        (Account::Merchant(0), seller, 2, 20)
    );
    assert_eq!(world.journal.records().len(), records + 1);
    assert_eq!(world.journal.goods().len(), goods + 1);
}

#[test]
fn spoiled_order_after_row_move_returns_only_surviving_stock() {
    let mut sim = build_sample(&[]);
    let expiry = sim.context().services.database.config.order_expiry_weeks;
    let world = &mut sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[0];
    let market = world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    market.stock[cell] = 0;
    market.supply[cell] = 0;
    market.price[cell] = 10;
    assert!(market.consign_owned(cell, Account::Facility(0), 2));
    let orders = world.get_mut::<OrderTable>();
    orders.add(0, node, cell as i32, 9, 1 - expiry, 0);
    orders.add(0, node, cell as i32, 2, 0, 0);
    world.get_mut::<AgentTable>().cash[0] = 110;
    OrderSystem.execute(sim.context_mut()).unwrap();
    assert_eq!(sim.world().get::<OrderTable>().count(), 2);
    sim.context_mut().world.get_mut::<SimClock>().turn = 1;
    OrderSystem.execute(sim.context_mut()).unwrap();
    let world = &mut sim.context_mut().world;
    assert_eq!(world.get::<OrderTable>().count(), 1);
    let ready = world.get::<OrderTable>().ready_turn[0];
    let market = world.get_mut::<MarketStore>();
    assert_eq!(market.stock[cell], 0);
    assert_eq!(market.owned_units(cell), 0);
    let (_, lost) = market.spoil_with_owners(cell, 1);
    assert_eq!((lost[0].owner, lost[0].units), (Account::Facility(0), 1));
    let mut loaded = Simulation::load(
        (*sim.context().services.database).clone(),
        (*sim.context().services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    let records = loaded.world().journal.records().len();
    let goods = loaded.world().journal.goods().len();
    loaded.context_mut().world.get_mut::<SimClock>().turn = ready;
    OrderSystem.execute(loaded.context_mut()).unwrap();
    let world = loaded.world();
    assert_eq!(world.journal.records().len(), records);
    assert_eq!(world.journal.goods().len(), goods);
    assert_eq!(world.get::<OrderTable>().count(), 0);
    assert_eq!(world.get::<AgentTable>().cash[0], 110);
    assert_eq!(world.get::<MarketStore>().stock[cell], 0);
    assert_eq!(
        world
            .get::<MarketStore>()
            .owned_by(cell, Account::Facility(0)),
        1
    );
}

#[test]
fn first_funded_bid_fills_before_later_bids_after_swap_removal() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[0];
    let node = Account::Households(node).node(world);
    let buyer = Account::Households(node);
    let market = world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    market.stock[cell] = 0;
    market.price[cell] = 10;
    assert!(market.consign_owned(cell, Account::Facility(0), 1));
    world.get_mut::<HouseholdCash>().cash[node as usize] = 30;
    let unused = place_buy_order(sim.context_mut(), node, cell as i32, 1, 10, 2).unwrap();
    let first = place_buy_order(sim.context_mut(), node, cell as i32, 1, 10, 2).unwrap();
    let later = place_buy_order(sim.context_mut(), node, cell as i32, 1, 10, 2).unwrap();
    assert!(cancel_buy_order(
        &mut sim.context_mut().world,
        buyer,
        unused
    ));
    OrderSystem.execute(sim.context_mut()).unwrap();
    assert!(!cancel_buy_order(
        &mut sim.context_mut().world,
        buyer,
        first
    ));
    assert!(cancel_buy_order(&mut sim.context_mut().world, buyer, later));
    assert_eq!(sim.world().get::<HouseholdCash>().cash[node as usize], 20);
}

#[test]
fn made_to_order_refunds_funding_if_seller_cannot_receive_payment() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[0];
    let market = world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    market.stock[cell] = 0;
    market.price[cell] = 10;
    let seller = Account::Facility(0);
    assert!(market.consign_owned(cell, seller, 2));
    world.get_mut::<FacilityTable>().cash[0] = i64::MAX;
    world.get_mut::<AgentTable>().cash[0] = 20;
    world
        .get_mut::<OrderTable>()
        .add(0, node, cell as i32, 2, 0, 0);
    OrderSystem.execute(sim.context_mut()).unwrap();
    let ready = sim.world().get::<OrderTable>().ready_turn[0];
    assert_eq!(sim.world().get::<AgentTable>().cash[0], 0);
    let records = sim.world().journal.records().len();
    let goods = sim.world().journal.goods().len();
    sim.context_mut().world.get_mut::<SimClock>().turn = ready;
    OrderSystem.execute(sim.context_mut()).unwrap();
    let world = sim.world();
    assert_eq!(world.get::<OrderTable>().count(), 0);
    assert_eq!(world.get::<AgentTable>().cash[0], 20);
    assert_eq!(world.get::<FacilityTable>().cash[0], i64::MAX);
    assert_eq!(world.get::<MarketStore>().owned_by(cell, seller), 2);
    assert_eq!(world.journal.records().len(), records);
    assert_eq!(world.journal.goods().len(), goods);
}

#[test]
fn old_unfunded_foreign_order_is_loadable_and_expires_without_payment() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0] as usize;
    let nodes = ctx.services.get::<NodeTable>();
    let foreign = nodes
        .continent
        .iter()
        .position(|&currency| currency != nodes.continent[node])
        .unwrap() as i32;
    let market = ctx.world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node];
    market.price[cell as usize] = 10;
    ctx.world
        .get_mut::<OrderTable>()
        .add(-1, foreign, cell, 1, 0, 0);
    let mut loaded = Simulation::load(
        (*sim.context().services.database).clone(),
        (*sim.context().services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    let records = loaded.world().journal.records().len();
    OrderSystem.execute(loaded.context_mut()).unwrap();
    assert_eq!(loaded.world().get::<OrderTable>().count(), 0);
    assert_eq!(loaded.world().journal.records().len(), records);
}

#[test]
fn funded_bid_keeps_remaining_cash_through_partial_fill_reload_and_expiry() {
    let mut sim = build_sample(&[]);
    let world = &mut sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[0];
    // Use the cash account actually responsible for the settlement at this market.
    let node = Account::Households(node).node(world);
    let buyer = Account::Households(node);
    let market = world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    market.stock[cell] = 0;
    market.price[cell] = 11;
    assert!(market.consign_owned(cell, buyer, 2));
    assert!(market.consign_owned(cell, Account::Facility(0), 1));
    world.get_mut::<HouseholdCash>().cash[node as usize] = 20;
    let opening = world.get::<FacilityTable>().cash[0];
    let id = place_buy_order(sim.context_mut(), node, cell as i32, 2, 10, 2).unwrap();
    assert!(place_buy_order(sim.context_mut(), node, cell as i32, 1, 1, 2).is_none());
    assert!(!cancel_buy_order(
        &mut sim.context_mut().world,
        Account::Merchant(0),
        id
    ));
    OrderSystem.execute(sim.context_mut()).unwrap();
    assert_eq!(sim.world().get::<FacilityTable>().cash[0], opening);
    sim.context_mut().world.get_mut::<MarketStore>().price[cell] = 9;
    OrderSystem.execute(sim.context_mut()).unwrap();
    let world = sim.world();
    assert_eq!(world.get::<OrderTable>().quantity, [1]);
    assert_eq!(world.get::<HouseholdCash>().cash[node as usize], 1);
    assert_eq!(world.get::<FacilityTable>().cash[0], opening + 9);
    assert_eq!(world.get::<MarketStore>().owned_by(cell, buyer), 2);
    let mut loaded = Simulation::load(
        (*sim.context().services.database).clone(),
        (*sim.context().services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    assert!(cancel_buy_order(&mut loaded.context_mut().world, buyer, id));
    assert!(!cancel_buy_order(
        &mut loaded.context_mut().world,
        buyer,
        id
    ));
    assert_eq!(
        loaded.world().get::<HouseholdCash>().cash[node as usize],
        11
    );
    sim.context_mut().world.get_mut::<SimClock>().turn = 2;
    OrderSystem.execute(sim.context_mut()).unwrap();
    assert_eq!(sim.world().get::<OrderTable>().count(), 0);
    assert_eq!(sim.world().get::<HouseholdCash>().cash[node as usize], 11);
}
