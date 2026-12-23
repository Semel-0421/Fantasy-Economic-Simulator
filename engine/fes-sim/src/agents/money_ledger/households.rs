use super::{nation_wage_weights, town_shortfall};
use crate::agents::purses::PurseState;
use crate::economy::{HouseholdCash, HouseholdState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_data::SimulationConfig;

/// Pay a nation's households in proportion to population.
pub fn transfer_to_nation_households(
    world: &mut WorldState,
    nation: i32,
    payer: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let population = &world.get::<HouseholdState>().population;
    let weights: Vec<_> = world.get::<PurseState>().nation_nodes[nation as usize]
        .iter()
        .filter_map(|&node| {
            let people = population[node as usize];
            (people > 0).then_some((node, people))
        })
        .collect();
    transfer_weighted(world, payer, amount, kind, &weights)
}

/// Pay wages by population and level in nation node order.
pub fn transfer_to_nation_wages(
    world: &mut WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    nation: i32,
    payer: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let weights = nation_wage_weights(world, nodes, config, nation);
    transfer_weighted(world, payer, amount, kind, &weights)
}

/// Pay public wages by town shortfall, using usual wage weights when there is no shortfall.
pub fn transfer_to_nation_town_wages(
    world: &mut WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    nation: i32,
    payer: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let weights = town_wage_weights(world, nodes, config, nation);
    transfer_weighted(world, payer, amount, kind, &weights)
}

/// Whether a town of the nation can be paid public wages.
pub fn takes_town_wages(
    world: &WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    nation: i32,
) -> bool {
    town_wage_weights(world, nodes, config, nation)
        .iter()
        .any(|&(_, weight)| weight > 0)
}

fn town_wage_weights(
    world: &WorldState,
    nodes: &NodeTable,
    config: &SimulationConfig,
    nation: i32,
) -> Vec<(i32, i64)> {
    let candidates = &world.get::<PurseState>().nation_nodes[nation as usize];
    let population = &world.get::<HouseholdState>().population;
    if !candidates.iter().any(|&node| population[node as usize] > 0) {
        return Vec::new();
    }
    let households = world.get::<HouseholdCash>();
    let weights: Vec<_> = candidates
        .iter()
        .filter_map(|&node| {
            let gap = town_shortfall(nodes, households, config, node);
            (gap > 0).then_some((node, gap))
        })
        .collect();
    if weights.is_empty() {
        nation_wage_weights(world, nodes, config, nation)
    } else {
        weights
    }
}

fn transfer_weighted(
    world: &mut WorldState,
    payer: Account,
    amount: i64,
    kind: TransferKind,
    weights: &[(i32, i64)],
) -> i64 {
    let total: i128 = weights.iter().map(|&(_, weight)| i128::from(weight)).sum();
    if total == 0 || amount <= 0 {
        return 0;
    }
    let mut paid = 0;
    let mut allocated = 0;
    for &(node, weight) in weights {
        let share = (i128::from(amount) * i128::from(weight) / total) as i64;
        allocated += share;
        paid += transfer_recipient(world, payer, node, share, kind);
    }
    // Keep the first recipient's rounding remainder from the original split.
    paid + transfer_recipient(world, payer, weights[0].0, amount - allocated, kind)
}

fn transfer_recipient(
    world: &mut WorldState,
    payer: Account,
    node: i32,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let paid = transfer(world, payer, Account::Households(node), amount, kind);
    if kind == TransferKind::Loan && paid > 0 {
        let node = world.household_account_node(node);
        world.get_mut::<HouseholdCash>().saved_year[node as usize] -= paid;
    }
    paid
}
