//! What a group fears of a fall in price on a trip, and the cover a bank sells for it (DEC-099;
//! regional guilds design 8.7, MH1 and MH3).
use super::job::{u, DetailedJob};
use super::job_search::{trip_score, TripSearch};
use crate::agents::price_swing::fall_chance;
use crate::agents::private_banks::lender::cover_seller;
use crate::stats::{Account, TransferKind};
use fes_core::{Fx, QualityGrade};

/// The mean chance (raw) of goods by their value.
#[derive(Default)]
pub(super) struct MeanChance {
    feared: i128,
    value: i128,
}

impl MeanChance {
    pub(super) fn add(&mut self, value: i64, chance_raw: i64) {
        let value = i128::from(value.max(0));
        self.feared += value * i128::from(chance_raw);
        self.value += value;
    }

    pub(super) fn mean(&self) -> i64 {
        (self.feared / self.value.max(1)) as i64
    }
}

/// A load whose price may fall.
struct PriceRisk {
    /// What a bank guarantees and what it takes.
    floor: i64,
    fee: i64,
    /// The fall below the guarantee that the group expects, weighed by its loss aversion.
    fear: i64,
}

impl DetailedJob<'_> {
    /// How likely the price of a good falls (raw) on the way: by its swing in the nation of the
    /// destination, or in the group's own when that lies outside the nations.
    pub(super) fn fall_chance(&self, a: usize, route: i32, good: i32) -> i64 {
        let goods = u(self.r.base_good_count);
        let nations = self.p.swing.len() / goods;
        let ends = [self.p.route_to[u(route)], self.g.home[a]];
        let nation = ends.map(|node| u(self.p.node_float[u(node)]));
        let Some(nation) = nation.into_iter().find(|&nation| nation < nations) else {
            return 0;
        };
        let swing = self.p.swing[nation * goods + u(good) / QualityGrade::COUNT];
        let (factor, most) = (self.r.hedge_swing_factor, self.r.hedge_chance_max_permille);
        let weeks = self.p.route_turns[u(route)];
        fall_chance(Fx::from_raw(swing), weeks, factor, most).raw()
    }

    fn price_risk(&self, a: usize, offer: i64, cost: i64, chance_raw: i64) -> PriceRisk {
        let floor = Fx::mul_int_clamped(offer, self.r.hedge_floor_raw);
        let would_lose = offer - Fx::mul_int_clamped(offer, self.r.hedge_fall_raw) < cost;
        let aversion = i64::from(self.g.traits.loss_aversion[usize::from(self.g.trait_id[a])]);
        PriceRisk {
            floor,
            fee: Fx::mul_int_clamped(offer, self.r.hedge_fee_raw),
            fear: Fx::mul_int_clamped(offer - floor, chance_raw)
                * if would_lose { aversion } else { 1 },
        }
    }

    /// The bank that sells the group cover on the way to `destination`.
    fn cover_bank(&self, a: usize, destination: i32) -> Option<i32> {
        if self.r.hedge_fee_raw <= 0 || self.abroad(a, destination) {
            return None;
        }
        let nation = self.p.node_float[u(self.g.home[a])];
        let &room = self.x.hedge_room.get(u(nation))?;
        cover_seller(self.p.banks.of_nation(nation), room)
    }

    /// A group covers a load when the fall it fears is worth more than the fee (DEC-099).
    pub(super) fn buy_cover(&mut self, a: usize, destination: i32, offer: i64, chance_raw: i64) {
        if self.s.hedge[a] > 0 {
            return;
        }
        let Some(bank) = self.cover_bank(a, destination) else {
            return;
        };
        let risk = self.price_risk(a, offer, self.s.load_cost[a], chance_raw);
        if risk.fee <= 0 || self.s.cash[a] < risk.fee || risk.fear <= risk.fee {
            return;
        }
        let fee = self.pay(
            Self::merchant(a),
            Account::Group(bank),
            risk.fee,
            TransferKind::Premium,
        );
        self.s.hedge[a] = risk.floor;
        self.s.hedge_bank[a] = bank;
        self.x.trip_stats[18] += fee;
    }

    /// The score of the best free load beside a request, whose reward is fixed: its profit less
    /// what the group fears of the price, or the fee where cover is sold and costs less.
    pub(super) fn score_at_risk(&self, a: usize, search: &TripSearch) -> i64 {
        if search.route < 0 {
            return search.score;
        }
        let route = u(search.route);
        let (to, weeks) = (self.p.route_to[route], self.p.route_turns[route]);
        let good = self.p.cell_good[u(search.cell)];
        let worth = |cell: i32| i64::from(self.p.price[u(cell)]) * search.quantity;
        let there = self.find_nearest_cell(to, good);
        let offer = self.earn(a, to, if there < 0 { 0 } else { worth(there) });
        let cost = self.spend(a, search.node, worth(search.cell));
        let chance = self.fall_chance(a, search.route, good);
        let risk = self.price_risk(a, offer, cost, chance);
        let pays = risk.fee > 0 && self.s.cash[a] - cost >= risk.fee;
        let covered = pays && self.cover_bank(a, to).is_some();
        let loss = if covered {
            risk.fear.min(risk.fee)
        } else {
            risk.fear
        };
        trip_score(search.profit - loss, weeks, search.power)
    }
}

#[cfg(test)]
mod tests {
    use super::MeanChance;

    #[test]
    fn goods_count_by_their_value() {
        let mut load = MeanChance::default();
        assert_eq!(load.mean(), 0);
        load.add(300, 60);
        load.add(100, 500);
        load.add(-5, 1_000);
        assert_eq!(load.mean(), (300 * 60 + 100 * 500) / 400);
    }
}
