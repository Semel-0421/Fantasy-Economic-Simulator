//! The starting split of each continent's coin supply (C# `MoneyLedger.Seed`, DEC-061).
use super::banks::BankState;
use super::purses::PurseState;
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::Account;
use crate::world::NodeTable;
use fes_data::SimulationConfig;

/// What `seed` reads besides the tables it fills.
pub struct SeedInputs<'a> {
    pub nodes: &'a NodeTable,
    pub config: &'a SimulationConfig,
    pub currency: &'a CurrencyState,
    /// Per node: the households' population.
    pub population: &'a [i64],
    /// Per continent: the coins of the player, facilities, merchant groups, interest groups, ventures
    /// and noble houses on it (the parts of C# `MoneyLedger.ContinentMoney` outside the tables above).
    pub other_money: &'a [i64],
}

/// Issue the named holders' opening balances. The historical float share stays unissued.
pub fn seed(
    inputs: &SeedInputs,
    purses: &PurseState,
    bank: &BankState,
    households: &HouseholdCash,
) -> Vec<(Account, i64)> {
    let mut payments = Vec::new();
    let nodes = inputs.nodes;
    for c in 0..inputs.currency.continent_count() {
        let supply = inputs.currency.coin_supply[c];
        let international = inputs
            .config
            .international_bank_reserve_share
            .mul_int(supply);
        let existing = continent_money(inputs, purses, bank, households, c);
        let rest = supply - existing - international;
        let unissued = inputs.config.trader_float_share.mul_int(rest);
        let continent = c as i32;
        payments.push((Account::InternationalReserve(continent), international));
        split(
            rest - unissued,
            households.cash.len(),
            &mut payments,
            Account::Households,
            |node| {
                if nodes.continent[node] == continent {
                    inputs.population[node]
                } else {
                    0
                }
            },
        );
    }
    payments
}

/// C# `MoneyLedger.ContinentMoney`, with the parts held outside the filled tables given in
/// `other_money`.
fn continent_money(
    inputs: &SeedInputs,
    purses: &PurseState,
    bank: &BankState,
    households: &HouseholdCash,
    c: usize,
) -> i64 {
    let continent = c as i32;
    let mut money = inputs.other_money[c] + bank.international_reserve[c];
    for n in 0..purses.nation_count {
        if purses.continent_of(n) == continent {
            money += bank.reserve[n];
        }
    }
    for p in 0..purses.count() {
        if purses.continent_of(p) == continent {
            money += purses.float[p];
        }
    }
    for node in 0..inputs.nodes.count() {
        if inputs.nodes.continent[node] == continent {
            money += households.cash[node] + households.spent[node];
        }
    }
    money
}

/// Adds `amount` over the entries with weight, in proportion; the rounding remainder goes to the first.
fn split(
    amount: i64,
    count: usize,
    into: &mut Vec<(Account, i64)>,
    account: impl Fn(i32) -> Account,
    weight: impl Fn(usize) -> i64,
) {
    let weights: Vec<i64> = (0..count).map(weight).collect();
    let total: i128 = weights
        .iter()
        .copied()
        .filter(|&w| w > 0)
        .map(i128::from)
        .sum();
    let Some(first) = weights.iter().position(|w| *w > 0) else {
        return;
    };
    let mut given = 0i64;
    for (slot, &w) in weights.iter().enumerate().filter(|(_, w)| **w > 0) {
        let share = (i128::from(amount) * i128::from(w) / total) as i64;
        into.push((account(slot as i32), share));
        given += share;
    }
    into.push((account(first as i32), amount - given));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_opening_balances_keep_the_exact_population_split() {
        let mut payments = Vec::new();
        split(
            10_000_000_000_000_001,
            2,
            &mut payments,
            Account::Households,
            |_| 1000,
        );
        assert_eq!(
            payments,
            [
                (Account::Households(0), 5_000_000_000_000_000),
                (Account::Households(1), 5_000_000_000_000_000),
                (Account::Households(0), 1),
            ]
        );
    }
}
