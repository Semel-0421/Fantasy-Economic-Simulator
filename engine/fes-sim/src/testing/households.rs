//! What households bought, for tests that run no market.
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::HouseholdCash;
use crate::stats::Account;
use crate::world::WorldState;

/// The purse `node` spends `coins`, all of it for necessities.
pub fn buy_bread(world: &mut WorldState, node: i32, coins: i64) {
    let homes = world.get_mut::<HouseholdCash>();
    homes.reserve_for_consumption(node as usize, coins, 0);
    homes.consumption_sales.push(ConsumptionSale {
        sequence: 0,
        agency: None,
        basis: None,
        basis_currency: None,
        buyer: node,
        seller: Account::Noble(node),
        market: node,
        good: 0,
        quantity: 1,
        needed: 1,
        value: coins,
        named: false,
        exchange: None,
    });
}

/// The week's spending is booked in the year and nobody receives it.
pub fn pay_nobody(world: &mut WorldState) {
    let homes = world.get_mut::<HouseholdCash>();
    homes.consumption_sales.clear();
    for (year, week) in homes.spent_year.iter_mut().zip(&mut homes.spent) {
        *year += std::mem::take(week);
    }
}
