//! A nation's two private banks and the money around them, for the Plan 4a bank tests.
use fes_data::SimulationConfig;
use fes_sim::agents::asset_prices::Refs;
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::{BankState, FacilityTable, GroupTable, PlayerState};
use fes_sim::economy::{CurrencyState, HouseholdCash};
use fes_sim::stats::Account;
use fes_sim::world::{NodeBanks, NodeTable, WorldState};
use fes_sim::Simulation;
use std::sync::Arc;

pub const NATION: usize = 1;

pub fn refs(sim: &Simulation) -> Refs<'_> {
    let services = &sim.context().services;
    Refs {
        db: &services.database,
        nodes: services.get::<NodeTable>(),
        banks: services.get::<NodeBanks>(),
    }
}

pub fn banks(sim: &Simulation) -> [i32; 2] {
    sim.world().get::<PrivateBanks>().of_nation(NATION as i32)
}

pub fn continent(sim: &Simulation) -> usize {
    let r = refs(sim);
    r.nodes.continent[r.banks.nation_node(r.nodes, NATION as i32) as usize] as usize
}

/// New coins in the nation's continent, counted as issued.
pub fn issue(sim: &mut Simulation, coins: i64) {
    let c = continent(sim);
    let world = &mut sim.context_mut().world;
    world.get_mut::<CurrencyState>().coin_supply[c] += coins;
    world.get_mut::<BankState>().distributed_supply[c] += coins;
}

pub fn set_capital(sim: &mut Simulation, bank: i32, coins: i64) {
    let cash = sim.world().get::<GroupTable>().cash[bank as usize];
    sim.context_mut().world.get_mut::<GroupTable>().cash[bank as usize] = coins;
    issue(sim, coins - cash);
}

/// Groups of the nation that are no bank, each given `coins`: depositors for the tests.
pub fn savers(sim: &mut Simulation, count: usize, coins: i64) -> Vec<Account> {
    let r = refs(sim);
    let [postal, trade] = banks(sim);
    let groups = sim.world().get::<GroupTable>();
    let found: Vec<i32> = (0..groups.count() as i32)
        .filter(|&g| {
            g != postal
                && g != trade
                && r.banks.nation_of(r.nodes, groups.node[g as usize]) == NATION as i32
        })
        .take(count)
        .collect();
    assert_eq!(found.len(), count, "groups in the nation");
    for &g in &found {
        sim.context_mut().world.get_mut::<GroupTable>().cash[g as usize] += coins;
        issue(sim, coins);
    }
    found.into_iter().map(Account::Group).collect()
}

pub fn cash(sim: &Simulation, account: Account) -> i64 {
    match account {
        Account::Group(g) => sim.world().get::<GroupTable>().cash[g as usize],
        Account::Facility(f) => sim.world().get::<FacilityTable>().cash[f as usize],
        Account::Player(c) => sim.world().get::<PlayerState>().coins[c as usize],
        Account::Households(n) => sim.world().get::<HouseholdCash>().cash[n as usize],
        _ => unreachable!(),
    }
}

/// Runs `f` on the world with the config beside it.
pub fn with<R>(sim: &mut Simulation, f: impl FnOnce(&mut WorldState, &SimulationConfig) -> R) -> R {
    let ctx = sim.context_mut();
    let db = Arc::clone(&ctx.services.database);
    f(&mut ctx.world, &db.config)
}

pub fn turn(sim: &Simulation) -> i32 {
    sim.context().turn()
}

pub fn facility(sim: &Simulation, nth: usize) -> i32 {
    let r = refs(sim);
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count() as i32)
        .filter(|&f| r.banks.nation_of(r.nodes, facilities.node[f as usize]) == NATION as i32)
        .nth(nth)
        .expect("a facility in the nation")
}
