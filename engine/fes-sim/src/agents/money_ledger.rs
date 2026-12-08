//! Where money goes when it changes hands outside a market (C# `MoneyLedger`, the parts the
//! production system uses, and `PurseState.PayHouseholds`).
mod households;
pub use households::{
    transfer_to_nation_households, transfer_to_nation_town_wages, transfer_to_nation_wages,
};

use super::banks::BankState;
use super::groups::{GroupTable, KIND_PRIVATE_ENTERPRISE};
use super::purses::PurseState;
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::{Fx, WorldLevel};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// A nation's reserve above its target and the player's deposits (C# `StateExcess`).
pub fn state_excess(
    world: &WorldState,
    nodes: &NodeTable,
    banks: &NodeBanks,
    config: &SimulationConfig,
    nation: i32,
) -> i64 {
    let continent = nodes.continent[banks.nation_node(nodes, nation) as usize];
    let nations = (0..banks.nation_count(nodes))
        .filter(|&n| nodes.continent[banks.nation_node(nodes, n) as usize] == continent)
        .count() as i64;
    let bank = world.get::<BankState>();
    let supply = world.get::<CurrencyState>().coin_supply[continent as usize];
    let share = config.bank_initial_reserve_share.mul_int(supply) / nations.max(1);
    bank.reserve[nation as usize]
        - bank.player_deposit[nation as usize]
        - config.state_reserve_target.mul_int(share)
}

pub(super) fn wage_weight(nodes: &NodeTable, config: &SimulationConfig, node: i32) -> Fx {
    config.level_wage_weight[nodes.level[node as usize] as usize]
        * (Fx::ONE
            + Fx::from_int(i64::from(nodes.core_strength[node as usize]))
                * config.core_wage_per_point)
}

/// Recipients of a nation's wages, by population weighted per level (C# `PayNationWages`).
pub(super) fn nation_wage_weights(
    world: &WorldState,
    levels: &NodeTable,
    config: &SimulationConfig,
    nation: i32,
) -> Vec<(i32, i64)> {
    let nodes = &world.get::<PurseState>().nation_nodes[nation as usize];
    let population = &world.get::<HouseholdState>().population;
    nodes
        .iter()
        .filter(|&&n| population[n as usize] > 0)
        .map(|&node| {
            let weight = wage_weight(levels, config, node).mul_int(population[node as usize]);
            (node, weight.max(0))
        })
        .collect()
}

pub fn state_account(nodes: &NodeTable, banks: &NodeBanks, node: i32) -> Account {
    let nation = banks.nation_of(nodes, node);
    if nation >= 0 {
        Account::BankReserve(nation)
    } else {
        Account::InternationalReserve(nodes.continent[node as usize])
    }
}

/// The local households eligible to fund a payment, with the existing population weights.
fn local_households(world: &WorldState, node: i32) -> BTreeMap<i32, i64> {
    let purses = world.get::<PurseState>();
    let nation = purses.node_float[node as usize] as usize;
    if nation >= purses.nation_count {
        return BTreeMap::from([(world.household_account_node(node), 1)]);
    }
    let population = &world.get::<HouseholdState>().population;
    let mut weights = BTreeMap::new();
    for &node in &purses.nation_nodes[nation] {
        if population[node as usize] > 0 {
            *weights
                .entry(world.household_account_node(node))
                .or_default() += population[node as usize];
        }
    }
    weights
}

pub fn group_payment_capacity(world: &WorldState, group: i32, node: i32) -> i64 {
    let group_cash = if group >= 0 {
        world.get::<GroupTable>().cash[group as usize].max(0)
    } else {
        0
    };
    let households = &world.get::<HouseholdCash>().cash;
    local_households(world, node)
        .keys()
        .fold(group_cash, |total, &house| {
            total.saturating_add(households[house as usize].max(0))
        })
}

/// Pay from the group first and then local households. Returns the actual payment.
pub fn pay_from_group(
    world: &mut WorldState,
    group: i32,
    node: i32,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let mut paid = if group >= 0 {
        transfer(world, Account::Group(group), payee, amount, kind)
    } else {
        0
    };
    let remainder = amount - paid;
    if remainder <= 0 {
        return paid;
    }
    let weights = local_households(world, node);
    let total: i128 = weights.values().map(|&weight| i128::from(weight)).sum();
    if total == 0 {
        return paid;
    }
    let shares: Vec<_> = weights
        .iter()
        .map(|(&house, &weight)| {
            (
                house,
                (i128::from(remainder) * i128::from(weight) / total) as i64,
            )
        })
        .collect();
    let rounding = remainder - shares.iter().map(|(_, share)| share).sum::<i64>();
    for (index, &(house, share)) in shares.iter().enumerate() {
        paid += transfer(
            world,
            Account::Households(house),
            payee,
            share + if index == 0 { rounding } else { 0 },
            kind,
        );
    }
    // Households with spare cash can cover another household's unpaid share.
    for &house in weights.keys() {
        if paid >= amount {
            break;
        }
        paid += transfer(
            world,
            Account::Households(house),
            payee,
            amount - paid,
            kind,
        );
    }
    paid
}

/// Return the outgoing operator's cash and fully fund the replacement.
pub fn fund_new_operator(
    world: &mut WorldState,
    group: i32,
    node: i32,
    operator: Account,
    old_cash: i64,
    cash: i64,
) {
    if old_cash > 0 {
        let mut weights = local_households(world, node);
        if weights.is_empty() {
            weights.insert(world.household_account_node(node), 1);
        }
        let total: i128 = weights.values().map(|&weight| i128::from(weight)).sum();
        let mut paid = 0;
        for (&house, &weight) in &weights {
            let share = (i128::from(old_cash) * i128::from(weight) / total) as i64;
            paid += transfer(
                world,
                operator,
                Account::Households(house),
                share,
                TransferKind::Transfer,
            );
        }
        let first = *weights.first_key_value().expect("at least one household").0;
        transfer(
            world,
            operator,
            Account::Households(first),
            old_cash - paid,
            TransferKind::Transfer,
        );
    }
    let amount = cash.saturating_add(old_cash.saturating_neg().max(0));
    let paid = pay_from_group(world, group, node, operator, amount, TransferKind::Transfer);
    debug_assert_eq!(paid, amount);
}

pub fn family_at_node(world: &WorldState, node: i32) -> i32 {
    let groups = world.get::<GroupTable>();
    (0..groups.count())
        .rfind(|&group| groups.kind[group] == KIND_PRIVATE_ENTERPRISE && groups.node[group] == node)
        .map_or(-1, |group| group as i32)
}

/// The family at a node, seeded by local households when founded.
pub fn family_at(world: &mut WorldState, config: &SimulationConfig, node: i32) -> i32 {
    let family = family_at_node(world, node);
    if family >= 0 {
        return family;
    }
    let family = world
        .get_mut::<GroupTable>()
        .add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
    let cash = config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
    let stake = pay_from_group(
        world,
        -1,
        node,
        Account::Group(family),
        cash,
        TransferKind::Transfer,
    );
    world
        .group_statements
        .record_founding(family as usize, stake, TransferKind::Transfer);
    family
}

/// Where a merchant group's dues are settled: where it is, or its home while abroad (C#
/// `MerchantSettlesAt`).
pub fn merchant_settles_at(nodes: &NodeTable, node: i32, home: i32) -> i32 {
    if nodes.continent[node as usize] == nodes.continent[home as usize] {
        node
    } else {
        home
    }
}

/// How far a town's weekly budget falls short of the necessities it would buy (C# `TownShortfall`).
pub fn town_shortfall(
    levels: &NodeTable,
    households: &HouseholdCash,
    config: &SimulationConfig,
    node: i32,
) -> i64 {
    if levels.level_of(node) == WorldLevel::Village {
        return 0;
    }
    let n = node as usize;
    households.desired_necessity[n]
        - households.cash[n].max(0) / i64::from(config.household_budget_weeks.max(1))
}
