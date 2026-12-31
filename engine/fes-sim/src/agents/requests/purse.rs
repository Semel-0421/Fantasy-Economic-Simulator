//! Who pays for the orders of a place (regional guilds design 8.3, RB4): its households first, from
//! the coins they hold beyond the week's wants, then for a necessity the chest for the poor
//! (building race design BK2) and the noble house. The account of an entry notes the parts of the
//! households and of the chest, and all are paid back by their parts.
use super::town::is_necessity;
use super::{Poster, Refund, Request};
use crate::agents::buildings::{temple::chest_of, BuildingState};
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

/// Shares `coins` of an account out between those who paid its `parts` into it, in proportion: the
/// households, the chest for the poor and the lord. The coins that do not divide go one each to the
/// first of them whose share is not whole. An empty account is the lord's.
pub fn split_back(coins: i64, parts: [i64; 3]) -> [i64; 3] {
    let account = parts.iter().map(|&part| i128::from(part)).sum::<i128>();
    if account <= 0 {
        return [0, 0, coins];
    }
    let whole = parts.map(|part| i128::from(coins) * i128::from(part));
    let mut shares = whole.map(|coins| (coins / account) as i64);
    let mut left = coins - shares.iter().sum::<i64>();
    for (share, whole) in shares.iter_mut().zip(whole) {
        let one = i64::from(left > 0 && whole % account != 0);
        *share += one;
        left -= one;
    }
    shares
}

/// What the households and the chest of each purse can still lay into orders this week. Rises, more
/// units and new orders draw on the same coins.
#[derive(Default)]
pub(super) struct OrderPurses {
    left: BTreeMap<i32, [i64; 2]>,
}

impl OrderPurses {
    /// Who can pay for an order at `node` and how much, in the order they pay: the households,
    /// then for a `necessity` the chest for the poor and `house`.
    pub fn payers(
        &mut self,
        ctx: &SimContext,
        (node, necessity): (i32, bool),
        house: Option<i32>,
    ) -> Vec<(Account, i64)> {
        let world = &ctx.world;
        let home = world.household_account_node(node);
        let [homes, chest] = *self.left.entry(home).or_insert_with(|| {
            let (homes, n) = (world.get::<HouseholdCash>(), home as usize);
            let config = &ctx.services.database.config;
            let permille = config.regional.order_purse_permille;
            [
                order_coins(homes.cash[n], homes.desired[n], permille),
                chest_of(world, home) * config.buildings.temple_order_permille / 1000,
            ]
        });
        let nobles = world.get::<NobleState>();
        let house = house.map(|n| (Account::Noble(n), nobles.cash[n as usize].max(0)));
        let chest = (necessity && chest > 0).then_some((Account::PoorChest(home), chest));
        let households = (Account::Households(home), homes);
        [households].into_iter().chain(chest).chain(house).collect()
    }

    /// `coins` went into an order at `node`: the households paid as far as they could, then the
    /// chest.
    pub fn laid_in(&mut self, world: &WorldState, node: i32, mut coins: i64) {
        let home = world.household_account_node(node);
        for left in self.left.get_mut(&home).expect("asked for its payers") {
            let part = coins.min(*left);
            *left -= part;
            coins -= part;
        }
    }
}

/// Coins households or their chest lay into an order are spent on goods; a refund (below zero)
/// takes that back.
pub(super) fn note_spent(world: &mut WorldState, payer: Account, coins: i64) {
    if coins == 0 {
        return;
    }
    match payer.canonical(world) {
        Account::Households(node) => {
            world.get_mut::<HouseholdCash>().spent_year[node as usize] += coins;
        }
        Account::PoorChest(node) => {
            world.get_mut::<BuildingState>().chest_paid[node as usize] += coins;
        }
        _ => {}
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
            Account::PoorChest(_) => self.chest_part += coins,
            Account::Noble(house) if !self.is_of_site() => self.payer = house,
            _ => {}
        }
    }

    /// The parts of the account: of the households, of the chest for the poor and of the other.
    pub(super) fn parts(&self) -> [i64; 3] {
        let (homes, chest) = (self.purse_part, self.chest_part);
        [homes, chest, self.escrow - homes - chest]
    }

    /// The luxury tax in `coins` that the account pays for goods, and who gets it: on the part of
    /// the households, as in a shop, unless the good is a necessity. Asked before the coins leave.
    pub(crate) fn luxury_tax(
        &self,
        world: &WorldState,
        services: &Services,
        coins: i64,
    ) -> (i64, Account) {
        let [spent, ..] = split_back(coins, self.parts());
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

    /// Takes `coins` out of the account from all its parts; returns what each gave.
    pub(super) fn take_out(&mut self, coins: i64) -> [i64; 3] {
        let given = split_back(coins, self.parts());
        self.purse_part -= given[0];
        self.chest_part -= given[1];
        self.escrow -= coins;
        given
    }

    /// Takes `coins` out of the account for those who paid them in.
    pub(super) fn give_back(&mut self, coins: i64) -> Refund {
        let [purse_part, chest_part, _] = self.take_out(coins);
        Refund {
            poster: self.poster,
            payer: self.payer,
            node: self.node,
            good: self.good,
            coins,
            purse_part,
            chest_part,
            units: 0,
            player_lot: None,
        }
    }
}
