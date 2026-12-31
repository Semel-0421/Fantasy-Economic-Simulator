//! The use of a right abroad: an owner in a nation without the node buys it from a holder that
//! sells (era change R14).
use super::{Purse, Research, RoyaltyYear};
use crate::clock::SimClock;
use crate::context::Services;
use crate::economy::metals_math::permille_of;
use crate::economy::settlement::across::{CoinRoute, Exact};
use crate::stats::{Account, TransferKind};
use crate::world::WorldState;
use fes_data::config::ResearchRules;
use fes_data::research::TechId;

/// What the use of a node costs an owner this week, from one seller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// Whose right it is.
    pub nation: i32,
    pub tech: TechId,
    /// What the seller gets, in its coin.
    pub fee: i64,
    /// What that takes from the buyer, in its coin: the exchange's part too.
    pub cost: i64,
    /// What a workshop of the buyer then owes until the right ends, in the buyer's coin.
    pub royalties: i64,
    pub is_one_coin: bool,
}

impl Offer {
    /// What `group` pays for the use of the right of `nation` if it makes goods worth
    /// `value_a_week` by it; `None` where it is not for sale, or while the exchange cannot change
    /// the whole fee. A group that uses the right free of charge does so abroad as well.
    pub(crate) fn of(
        world: &WorldState,
        services: &Services,
        group: i32,
        (nation, tech): (i32, TechId),
        value_a_week: i64,
    ) -> Option<Self> {
        let (db, rights) = (&services.database, &world.get::<Research>().rights);
        let (right, rules) = (rights.rows.get(&(nation, tech))?, &db.config.research);
        if group < 0 || rules.points_a_week == 0 {
            return None;
        }
        if right.is_free_for(group) {
            return Some(Self {
                nation,
                tech,
                fee: 0,
                cost: 0,
                royalties: 0,
                is_one_coin: true,
            });
        }
        let ends = (Account::Group(group), right.holder.account(nation));
        let route = CoinRoute::between(world, (services.get(), &db.config), ends)?;
        let fee = entry_fee(rules, db.techs()[usize::from(tech)].points);
        let a_week = permille_of(value_a_week, rules.royalty_permille);
        let weeks = i64::from(right.until - world.get::<SimClock>().turn).max(0);
        (!right.kept && route.reaches(world, fee)).then(|| Self {
            nation,
            tech,
            fee,
            cost: route.cost(fee),
            royalties: route.with_fee(a_week).saturating_mul(weeks),
            is_one_coin: route.is_one_coin(),
        })
    }

    /// The offer of the seller where fee and royalties together cost least; then one with the
    /// same coin, then the lower number.
    pub(crate) fn best(
        world: &WorldState,
        services: &Services,
        group: i32,
        tech: TechId,
        value_a_week: i64,
    ) -> Option<Self> {
        let nations = 0..world.get::<Research>().tree.nations();
        let of = |nation| Self::of(world, services, group, (nation, tech), value_a_week);
        let order = |offer: &Self| {
            let all = offer.cost.saturating_add(offer.royalties);
            (all, !offer.is_one_coin, offer.nation)
        };
        nations.filter_map(of).min_by_key(order)
    }

    /// `group` pays the whole fee and has the use for good; false, and nothing moves, when it
    /// cannot.
    pub(crate) fn buy(self, world: &mut WorldState, services: &Services, group: i32) -> bool {
        let rights = &world.get::<Research>().rights;
        let holder = rights.rows[&(self.nation, self.tech)].holder;
        let (config, seller) = (&services.database.config, holder.account(self.nation));
        if self.fee > 0 {
            let ends = (Account::Group(group), seller);
            let Some(route) = CoinRoute::between(world, (services.get(), config), ends) else {
                return false;
            };
            let fill = route.pay(world, (self.fee, TransferKind::Royalty), Exact::Whole);
            if fill.destination < self.fee {
                return false;
            }
            world.note_era(crate::agents::eras::EraPosting::EntryFee {
                nation: self.nation,
                tech: self.tech,
                holder,
                received: fill.destination,
            });
            let year = world.get::<SimClock>().year();
            let books = &mut world.get_mut::<Research>().rights.books;
            let paid = RoyaltyYear::paid(fill.source + fill.fee);
            books.book(year, Purse::Group(group), paid);
            if let Account::Group(holder) = seller {
                books.book(year, Purse::Group(holder), RoyaltyYear::got(self.fee));
            }
        }
        let uses = &mut world.get_mut::<Research>().rights.abroad;
        uses.insert((group, self.tech), self.nation);
        true
    }
}

/// The part of what so many points cost, divided once.
fn entry_fee(rules: &ResearchRules, points: i64) -> i64 {
    let part = i128::from(rules.pay_a_week) * i128::from(rules.entry_fee_permille);
    let coins = i128::from(points) * part / (i128::from(rules.points_a_week) * 1000);
    i64::try_from(coins).unwrap_or(i64::MAX)
}

impl Research {
    /// The nation whose right counts for the workshops of `group` in `nation`: this one once it
    /// has finished the node, else the one where the group bought the use.
    pub(super) fn right_for(&self, group: i32, nation: i32, tech: TechId) -> Option<i32> {
        if self.tree.finished(nation, tech) {
            return Some(nation);
        }
        self.rights.abroad.get(&(group, tech)).copied()
    }

    /// Drops the uses of what every nation has finished: nobody can ask for them any more.
    pub(super) fn forget_uses(&mut self) {
        let tree = &self.tree;
        let uses = &mut self.rights.abroad;
        uses.retain(|&(_, tech), _| !tree.finished(-1, tech));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tenth_of_a_node_is_divided_once() {
        let fee = |pay_a_week, points_a_week, points| {
            let rules = ResearchRules {
                pay_a_week,
                points_a_week,
                ..ResearchRules::default()
            };
            entry_fee(&rules, points)
        };
        assert_eq!(fee(20_000, 100, 25_000), 500_000);
        // 285.7 coins for the points, 28.57 for the use.
        assert_eq!(fee(20, 7, 100), 28);
        assert_eq!(fee(199, 10, 5), 9, "9.95 of 99.5 coins");
        assert_eq!(fee(i64::from(i32::MAX), 1, i64::MAX), i64::MAX);
    }
}
