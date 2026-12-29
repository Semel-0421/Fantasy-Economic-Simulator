use fes_sim::agents::production::lines::input_grades;
use fes_sim::agents::{groups::KIND_WHOLESALER, GroupTable, InputStore};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::Simulation;

pub fn clear_market_cell(markets: &mut MarketStore, cell: usize) {
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
}

pub fn set_owner_offer(markets: &mut MarketStore, cell: usize, owner: Account, units: i32) {
    clear_market_cell(markets, cell);
    if units > 0 {
        assert!(markets.consign_owned(cell, owner, units));
    }
}

/// The store of `facility` holds many weeks of another grade of its input `good`, far over its cap.
pub fn overfill_with_another_grade(sim: &mut Simulation, facility: usize, good: i32) {
    let store = sim.context_mut().world.get_mut::<InputStore>();
    let [wanted, other, ..] = input_grades(good);
    store.take(facility, wanted, i64::MAX);
    let cap = store.cap(facility, wanted);
    assert!(cap > 0, "the facility uses the good");
    store.set_cap(facility, wanted, 10 * cap);
    assert_eq!(store.add_under(facility, wanted, other, 10 * cap, None), 0);
    store.set_cap(facility, wanted, cap);
}

pub fn market_seller(sim: &mut Simulation, node: usize) -> Account {
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let row = (0..groups.count())
        .find(|&i| groups.kind[i] == KIND_WHOLESALER && groups.node[i] == node as i32)
        .map_or_else(|| groups.add_wholesaler(node as i32), |i| i as i32);
    Account::Group(row)
}

pub fn set_market_offer(sim: &mut Simulation, cell: usize, units: i32) {
    let node = sim
        .world()
        .get::<MarketStore>()
        .market_cell_start
        .partition_point(|&start| start as usize <= cell)
        - 1;
    let owner = market_seller(sim, node);
    set_owner_offer(
        sim.context_mut().world.get_mut::<MarketStore>(),
        cell,
        owner,
        units,
    );
}
