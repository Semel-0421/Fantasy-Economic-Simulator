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
    let part = |weight: i64| (i128::from(amount) * i128::from(weight) / total) as i64;
    let rest = amount - weights.iter().map(|&(_, weight)| part(weight)).sum::<i64>();
    // The first recipient gets the rest, last of all if the payer cannot pay everybody.
    let covered = payer.spendable(world).is_none_or(|coins| coins >= amount);
    let (at_once, at_last) = if covered { (rest, 0) } else { (0, rest) };
    let mut extra = at_once;
    let mut paid = 0;
    for &(node, weight) in weights {
        let share = part(weight) + std::mem::take(&mut extra);
        paid += transfer_recipient(world, payer, node, share, kind);
    }
    paid + transfer_recipient(world, payer, weights[0].0, at_last, kind)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::GroupTable;
    use fes_core::DetRandom;

    /// `transfer_weighted` when the rest was a second payment to the first recipient.
    fn rest_paid_last(
        world: &mut WorldState,
        payer: Account,
        amount: i64,
        kind: TransferKind,
        weights: &[(i32, i64)],
    ) -> i64 {
        let total: i128 = weights.iter().map(|&(_, w)| i128::from(w)).sum();
        if total == 0 || amount <= 0 {
            return 0;
        }
        let (mut paid, mut allocated) = (0, 0);
        for &(node, weight) in weights {
            let share = (i128::from(amount) * i128::from(weight) / total) as i64;
            allocated += share;
            paid += transfer_recipient(world, payer, node, share, kind);
        }
        paid + transfer_recipient(world, payer, weights[0].0, amount - allocated, kind)
    }

    fn set_cash(world: &mut WorldState, account: Account, cash: i64) {
        let purse = match account {
            Account::Group(g) => &mut world.get_mut::<GroupTable>().cash[g as usize],
            Account::Households(n) => world.get_mut::<HouseholdCash>().balance_mut(n as usize),
            _ => unreachable!(),
        };
        *purse = cash;
    }

    #[test]
    fn the_rest_moves_with_the_first_share() {
        let mut sims = [(); 2].map(|()| crate::stats::journal_tests::fixture());
        let nodes = sims[0].world().get::<PurseState>().nation_nodes[0].clone();
        let mut rng = DetRandom::new(7);
        let (mut saved, mut short) = (0, 0);
        for round in 0..600 {
            let weights: Vec<(i32, i64)> = nodes
                .iter()
                .map(|&node| (node, i64::from(rng.next_int_range(0, 5_000))))
                .collect();
            let amount = i64::from(rng.next_int_range(0, 400));
            let cash = i64::from(rng.next_int_range(-5, 600));
            let payer = match round % 5 {
                0 => Account::Households(nodes[0]),
                1 => Account::Households(nodes[1]),
                _ => Account::Group(0),
            };
            let kind = [TransferKind::Loan, TransferKind::Dividend][round % 2];
            let [old, new] = [0, 1].map(|i| {
                let pay = [rest_paid_last, transfer_weighted][i];
                let world = &mut sims[i].context_mut().world;
                set_cash(world, payer, cash);
                let before = world.journal.records().len();
                let paid = pay(world, payer, amount, kind, &weights);
                let rows = world.journal.records().len() - before;
                let cash = world.get::<HouseholdCash>();
                let left = payer.spendable(world);
                (paid, left, cash.cash.clone(), cash.saved_year.clone(), rows)
            });
            assert_eq!(
                (old.0, old.1, &old.2, &old.3),
                (new.0, new.1, &new.2, &new.3)
            );
            assert!(new.4 <= old.4);
            saved += old.4 - new.4;
            short += usize::from(old.0 < amount);
        }
        assert!(saved > 100 && short > 100, "{saved} rows, {short} short");
    }
}
