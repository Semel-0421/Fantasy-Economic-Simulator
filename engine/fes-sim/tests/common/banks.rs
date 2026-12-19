//! Private-bank test helpers for Plan 4a (`tests/private_banks_*.rs`).
use fes_core::GuidanceAxis;
use fes_sim::agents::{BankState, PlayerState};
use fes_sim::commands::facility::FoundCompany;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{Command, Simulation};

/// F2: the coins in every custody account equal what its holders may claim.
pub fn assert_full_reserve(sim: &Simulation, what: &str) {
    let bank = sim.world().get::<BankState>();
    assert_eq!(
        bank.national_custody, bank.player_deposit,
        "{what}: national custody against the deposits"
    );
}

/// Gives the player a deposit of `coins` with the same coins in custody.
pub fn set_deposit(bank: &mut BankState, nation: usize, coins: i64) {
    bank.player_deposit[nation] = coins;
    bank.national_custody[nation] = coins;
}

/// Founds the player's company where the player stands, without a stake.
pub fn found_player_company(sim: &mut Simulation) {
    let found = FoundCompany {
        headquarters: sim.world().get::<PlayerState>().node,
        focus: GuidanceAxis::Trade as u8,
        cost: 0,
    };
    assert_eq!(found.validate(sim.context()), fes_sim::CommandResult::Ok);
    found.apply(sim.context_mut());
}

/// Puts the player at a branch of `nation`'s bank.
pub fn player_at_branch(sim: &mut Simulation, nation: usize) {
    let nodes = sim.context().services.get::<NodeTable>();
    let banks = sim.context().services.get::<NodeBanks>();
    let node = (0..nodes.count() as i32)
        .find(|&n| banks.branch_nation(nodes, n) == nation as i32)
        .expect("a branch in the nation");
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = node;
    player.travel_destination = -1;
}
