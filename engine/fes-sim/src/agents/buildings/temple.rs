//! What a temple does for its place (building race design BK2): it calms, and it keeps a chest for the
//! poor.
//!
//! The chest is that of a purse: villages that share one have one chest, and the levels of their
//! temples add up. A week has three steps. The chest adds to the bread that was bought what own
//! coins and alms did not cover; the top fifth puts in what its alms left of their limit, up to
//! `temple.gift_permille` of what it holds; what is over the room goes to the poor.
use super::BuildingState;
use crate::context::SimContext;
use crate::economy::household_cash::{BreadMoney, QUINTILES};
use crate::economy::HouseholdCash;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{TileWorks, WorkKind, WorldState};
use fes_data::config::SimulationConfig;
use std::collections::BTreeMap;

/// The levels that count for one chest, in permille.
const MOST_LEVELS: i64 = 3_000;

/// The figure the causes push to, with so much of it taken off by each whole level.
pub fn calmed(target: i32, strength: i64, calm_permille: i64) -> i32 {
    const WHOLE: i64 = 1_000_000;
    let left = (WHOLE - calm_permille * strength).max(0);
    (i64::from(target) * left / WHOLE) as i32
}

/// The coins a chest holds at most: so many weeks of the poor for each whole level.
pub fn room(levels: i64, week_of_the_poor: i64, weeks: i64) -> i64 {
    let whole = i128::from(week_of_the_poor * weeks) * i128::from(levels.min(MOST_LEVELS));
    (whole / 1000) as i64
}

/// What the top fifth, which holds `top`, puts into the chest this week.
pub fn gift(top: i64, alms_limit: i64, alms_used: i64, gift_permille: i64, room_left: i64) -> i64 {
    let most = top.max(0) * gift_permille / 1000;
    most.min(alms_limit - alms_used).min(room_left).max(0)
}

/// The coins of the chest for the poor that the households of `node` share.
pub(crate) fn chest_of(world: &WorldState, node: i32) -> i64 {
    Account::PoorChest(node).spendable(world).unwrap_or(0)
}

/// What the chest of the households of `node` holds and may hold. `None` without a temple.
pub(crate) fn chest_and_room(
    world: &WorldState,
    config: &SimulationConfig,
    node: i32,
) -> Option<(i64, i64)> {
    let purse = world.household_account_node(node);
    let mut parishes = Parish::all(world, config).into_iter();
    let parish = parishes.find(|parish| parish.node == purse && parish.levels > 0)?;
    Some((chest_of(world, purse), parish.room(world, config)))
}

/// How many of the `wanted` units a purse can pay for at `price`: all from its own `coins`, and with
/// its `chest` only those that are needed, which come first.
pub(crate) fn payable(
    coins: i64,
    chest: impl FnOnce() -> i64,
    price: i64,
    (wanted, needed): (i64, i64),
) -> i64 {
    let (own, needed) = (wanted.min(coins.max(0) / price), needed.min(wanted));
    if own >= needed {
        return own;
    }
    own.max(needed.min((coins + chest()).max(0) / price))
}

/// Whether every chest stands at a purse and none is short of coins.
pub(crate) fn chests_fit(world: &WorldState) -> bool {
    Account::chest_balances(world)
        .all(|(chest, coins)| coins > 0 && chest.canonical(world) == chest)
}

/// A purse with a temple or a chest, in the week its households have just bought for.
struct Parish {
    node: i32,
    levels: i64,
    money: BreadMoney,
    /// The coins that the necessities it bought cost.
    bread: i64,
}

impl Parish {
    /// Those of all temples, by purse.
    fn all(world: &WorldState, config: &SimulationConfig) -> Vec<Self> {
        let Some(state) = world.try_get::<BuildingState>() else {
            return Vec::new();
        };
        let chests = (0..).zip(&state.chest).filter(|(_, &coins)| coins > 0);
        let mut levels: BTreeMap<i32, i64> = chests.map(|(node, _)| (node, 0)).collect();
        let works = world.try_get::<TileWorks>().into_iter();
        let temples = works.flat_map(TileWorks::iter);
        for work in temples.filter(|work| work.finished && work.kind == WorkKind::Temple) {
            let purse = world.household_account_node(work.from);
            *levels.entry(purse).or_default() += i64::from(work.condition);
        }
        if levels.is_empty() {
            return Vec::new();
        }
        let mut bread = BTreeMap::<i32, i64>::new();
        for sale in &world.get::<HouseholdCash>().consumption_sales {
            let purse = world.household_account_node(sale.buyer);
            *bread.entry(purse).or_default() += sale.value_of_needed();
        }
        let of = |(node, levels)| {
            let bread = bread.get(&node).copied().unwrap_or(0);
            Self::of(world, config, (node, levels), bread)
        };
        levels.into_iter().map(of).collect()
    }

    fn of(
        world: &WorldState,
        config: &SimulationConfig,
        (node, levels): (i32, i64),
        bread: i64,
    ) -> Self {
        let homes = world.get::<HouseholdCash>();
        let (n, alms) = (node as usize, config.household_alms_share.raw());
        Self {
            node,
            levels,
            money: homes.bread_money(n, config.household_budget_weeks, alms),
            bread,
        }
    }

    fn accounts(&self) -> (Account, Account) {
        (
            Account::Households(self.node),
            Account::PoorChest(self.node),
        )
    }

    /// What own coins and alms left unpaid of the bread, and at least what the purse is short of.
    fn help(&self, world: &mut WorldState, config: &SimulationConfig) {
        let owed = -world.get::<HouseholdCash>().cash[self.node as usize];
        let chest = chest_of(world, self.node);
        let part = self.money.added(self.bread, chest).1.max(owed);
        self.give_to_the_poor(world, config, part.min(chest));
    }

    fn give_to_the_poor(&self, world: &mut WorldState, config: &SimulationConfig, coins: i64) {
        let (homes, chest) = self.accounts();
        let coins = transfer(world, chest, homes, coins, TransferKind::Transfer);
        let n = self.node as usize;
        let homes = world.get_mut::<HouseholdCash>();
        homes.give_to_short(n, coins, config.household_budget_weeks);
        homes.saved_year[n] -= coins;
        world.get_mut::<BuildingState>().chest_paid[n] += coins;
    }

    fn collect(&self, world: &mut WorldState, config: &SimulationConfig, room: i64) {
        let homes = world.get::<HouseholdCash>();
        let n = self.node as usize;
        let top = homes.quintile_cash[n * QUINTILES + QUINTILES - 1];
        let left = room - chest_of(world, self.node);
        let permille = config.buildings.temple_gift_permille;
        let (alms, _) = self.money.added(self.bread, 0);
        let coins = gift(top, self.money.alms_limit, alms, permille, left);
        let coins = coins.min(homes.cash[n].max(0));
        let (homes, chest) = self.accounts();
        let coins = transfer(world, homes, chest, coins, TransferKind::Transfer);
        // Like a hoard, a gift is no income lost and a help is none earned.
        let homes = world.get_mut::<HouseholdCash>();
        homes.take_from_top(n, coins);
        homes.saved_year[n] += coins;
        world.get_mut::<BuildingState>().chest_given[n] += coins;
    }

    fn room(&self, world: &WorldState, config: &SimulationConfig) -> i64 {
        let week = world.get::<HouseholdCash>().necessity_at_base[self.node as usize];
        let poor = week * (QUINTILES as i64 - 1) / QUINTILES as i64;
        room(self.levels, poor, config.buildings.temple_chest_weeks)
    }

    /// The gift of the week, then what is over the room to the poor.
    fn close(&self, world: &mut WorldState, config: &SimulationConfig) {
        let room = self.room(world, config);
        self.collect(world, config, room);
        let over = chest_of(world, self.node) - room;
        self.give_to_the_poor(world, config, over.max(0));
    }
}

/// Runs `pay`, which pays the sellers of the week, between the help of the chests and their gifts.
pub fn around_the_market(ctx: &mut SimContext, pay: impl FnOnce(&mut SimContext)) {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let parishes = Parish::all(&ctx.world, &db.config);
    for parish in &parishes {
        parish.help(&mut ctx.world, &db.config);
    }
    pay(ctx);
    for parish in &parishes {
        parish.close(&mut ctx.world, &db.config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Work, WorkHolder};

    #[test]
    fn villages_with_one_purse_have_one_chest() {
        let mut sim = crate::stats::journal_tests::fixture();
        let config = sim.context().services.database.config.clone();
        let (village, core) = (0, 1);
        let world = &mut sim.context_mut().world;
        world.join_households(village, core);
        for place in [core, village, core, village] {
            world.get_mut::<TileWorks>().begin(Work {
                kind: WorkKind::Temple,
                tiles: vec![0],
                granted_by: vec![0],
                holder: WorkHolder::Nation(0),
                from: place,
                to: place,
                finished_by: 0,
                finished: true,
                condition: 900,
                site: None,
                facility: -1,
            });
        }
        let parishes = Parish::all(world, &config);
        let levels: Vec<_> = parishes.iter().map(|p| (p.node, p.levels)).collect();
        assert_eq!(levels, [(core, 3_600)]);
        assert_eq!(room(3_600, 1_000, 4), 12_000, "three levels of four");

        world.get_mut::<BuildingState>().chest[core as usize] = 70;
        assert_eq!([chest_of(world, core), chest_of(world, village)], [70; 2]);
        let shown = [core, village].map(|node| chest_and_room(world, &config, node));
        assert_eq!(shown[0], shown[1]);
        assert_eq!(shown[0].map(|(coins, _)| coins), Some(70));
        assert_eq!(Account::chest_balances(world).count(), 1);
    }
}
