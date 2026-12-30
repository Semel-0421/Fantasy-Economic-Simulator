//! Who pays for the orders of a place (regional guilds design 8.3, RB4): its households first, from
//! the coins they hold beyond the week's wants, then for a necessity the noble house. The account
//! of an entry notes the part of the households, and both are paid back by their parts.
use super::town::is_necessity;
use super::{Poster, Refund, Request};
use crate::agents::nobles::NobleState;
use crate::agents::purses_systems::luxury_tax;
use crate::context::{Services, SimContext};
use crate::economy::HouseholdCash;
use crate::stats::Account;
use crate::world::WorldState;
use std::collections::BTreeMap;

/// What households may lay into orders this week: the part `permille` of the coins they hold
/// beyond the week's wants.
pub fn order_coins(cash: i64, desired: i64, permille: i64) -> i64 {
    (cash - desired).max(0) * permille / 1000
}

/// Shares `coins` of an account out between the two who paid into it, in proportion: the
/// households, who paid `purse_part` of `account`, and the lord, who gets the coin that does not
/// divide.
pub fn split_back(coins: i64, purse_part: i64, account: i64) -> (i64, i64) {
    if account <= 0 {
        return (0, coins);
    }
    let households = i128::from(coins) * i128::from(purse_part) / i128::from(account);
    (households as i64, coins - households as i64)
}

/// What the households of each purse can still lay into orders this week. Rises, more units and
/// new orders draw on the same coins.
#[derive(Default)]
pub(super) struct OrderPurses {
    left: BTreeMap<i32, i64>,
}

impl OrderPurses {
    /// Who can pay for an order at `node` and how much, in the order they pay: the households,
    /// then `house`.
    pub fn payers(
        &mut self,
        ctx: &SimContext,
        node: i32,
        house: Option<i32>,
    ) -> Vec<(Account, i64)> {
        let world = &ctx.world;
        let home = world.household_account_node(node);
        let left = self.left.entry(home).or_insert_with(|| {
            let (homes, n) = (world.get::<HouseholdCash>(), home as usize);
            let rules = &ctx.services.database.config.regional;
            order_coins(homes.cash[n], homes.desired[n], rules.order_purse_permille)
        });
        let nobles = world.get::<NobleState>();
        let house = house.map(|n| (Account::Noble(n), nobles.cash[n as usize].max(0)));
        let households = (Account::Households(home), *left);
        [households].into_iter().chain(house).collect()
    }

    /// `coins` went into an order at `node`: the households paid as far as they could.
    pub fn laid_in(&mut self, world: &WorldState, node: i32, coins: i64) {
        let home = world.household_account_node(node);
        let left = self.left.get_mut(&home).expect("asked for its payers");
        *left -= coins.min(*left);
    }
}

/// Coins households lay into an order are spent on goods; a refund (below zero) takes that back.
pub(super) fn note_spent(world: &mut WorldState, payer: Account, coins: i64) {
    if let Account::Households(node) = payer.canonical(world) {
        world.get_mut::<HouseholdCash>().spent_year[node as usize] += coins;
    }
}

impl Request {
    pub(super) fn is_of_site(&self) -> bool {
        matches!(self.poster, Poster::Site(_))
    }

    /// Notes whose coins came into the account. Who builds a site stands in its row.
    pub(super) fn note_payer(&mut self, payer: Account, coins: i64) {
        match payer {
            Account::Households(_) => self.purse_part += coins,
            Account::Noble(house) if !self.is_of_site() => self.payer = house,
            _ => {}
        }
    }

    /// What each part of the account gives of `coins`: the households', then the other.
    fn parts_of(&self, coins: i64) -> (i64, i64) {
        split_back(coins, self.purse_part, self.escrow)
    }

    /// The luxury tax in `coins` that the account pays for goods, and who gets it: on the part of
    /// the households, as in a shop, unless the good is a necessity. Asked before the coins leave.
    pub(crate) fn luxury_tax(
        &self,
        world: &WorldState,
        services: &Services,
        coins: i64,
    ) -> (i64, Account) {
        let spent = self.parts_of(coins).0;
        let necessity = if is_necessity(&services.database, self.good) {
            spent
        } else {
            0
        };
        let node = world.household_account_node(self.node);
        luxury_tax(world, services, node, spent, necessity)
    }

    /// The luxury tax to weigh a unit by, in whole coins: no lot of the open units bears more a
    /// unit. The tax of a lot is rounded by less than three coins, so one eight times as large as
    /// the largest hides none of them.
    pub(crate) fn tax_of_unit(&self, world: &WorldState, services: &Services) -> i64 {
        let units = 8 * self.open.max(1);
        let tax = self.luxury_tax(world, services, units * self.reward).0;
        (tax + units - 1) / units
    }

    /// Takes `coins` out of the account from both parts; returns what each gave.
    pub(super) fn take_out(&mut self, coins: i64) -> (i64, i64) {
        let parts = self.parts_of(coins);
        self.purse_part -= parts.0;
        self.escrow -= coins;
        parts
    }

    /// Takes `coins` out of the account for those who paid them in.
    pub(super) fn give_back(&mut self, coins: i64) -> Refund {
        Refund {
            poster: self.poster,
            payer: self.payer,
            node: self.node,
            good: self.good,
            coins,
            purse_part: self.take_out(coins).0,
            units: 0,
        }
    }
}
