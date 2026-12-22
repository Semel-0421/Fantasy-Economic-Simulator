//! Credibility test helpers for Plan 4c (`tests/credibility_*.rs`).
use fes_sim::agents::{BankState, GroupTable};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::Simulation;

/// Group `g` pays `coins` of its cash into `nation`'s custody as a claim, by a journal transfer.
pub fn give_claim(sim: &mut Simulation, g: usize, nation: usize, coins: i64) {
    let world = &mut sim.context_mut().world;
    let moved = transfer(
        world,
        Account::Group(g as i32),
        Account::NationalCustody(nation as i32),
        coins,
        TransferKind::Deposit,
    );
    assert_eq!(moved, coins, "the group has the coins");
    let groups = world.get::<GroupTable>().count();
    let bank = world.get_mut::<BankState>();
    bank.sync_claims(groups);
    bank.group_custody[g] += coins;
    bank.group_custody_nation[g] = nation as i32;
}

/// The claim group `g` holds and the nation it is held at.
pub fn claim(sim: &Simulation, g: usize) -> (i64, i32) {
    let bank = sim.world().get::<BankState>();
    (
        bank.group_custody.get(g).copied().unwrap_or(0),
        bank.group_custody_nation.get(g).copied().unwrap_or(-1),
    )
}

/// A group that may entrust at `nation` (spec 5.1b E2), with the most cash.
pub fn entrusting_group(sim: &Simulation, nation: usize) -> usize {
    let world = sim.world();
    let groups = world.get::<GroupTable>();
    (0..groups.count())
        .filter(|&g| {
            fes_sim::economy::national_credibility::entrusts_at(world, g) == Some(nation as i32)
        })
        .max_by_key(|&g| (groups.cash[g], std::cmp::Reverse(g)))
        .expect("a group that may entrust")
}
