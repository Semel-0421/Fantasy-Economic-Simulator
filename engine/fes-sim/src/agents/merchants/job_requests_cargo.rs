//! Loaded takes (request-board plan, Task 3; switch `request.loaded_takes`, off by default): a
//! group carrying cargo also weighs the visible requests for a good it carries and may deliver its
//! own units instead of carrying them to a sale. No purchase: the lot is held from the start, so
//! the existing lot path delivers it, pays from the escrow and moves the cost basis.
use super::job::{u, DetailedJob};
use super::job_requests::{Refusal, RequestPick};
use super::job_search::{trip_score, TripSearch};
#[cfg(feature = "testing")]
use crate::agents::requests::tally::RequestOutcome;
use crate::agents::requests::{count_tally, RequestBoard};
use fes_core::Fx;

impl DetailedJob<'_> {
    /// The best request this group could fill from its own cargo, by `trip_score` over the trip.
    pub(super) fn weigh_cargo_requests(
        &self,
        a: usize,
        search: &TripSearch,
    ) -> Option<RequestPick> {
        let node = search.node;
        if search.budget <= 0 || self.abroad(a, node) || self.s.board.is_empty() {
            return None;
        }
        let mut best: Option<RequestPick> = None;
        let visible = self
            .s
            .board
            .visible_from(node, self.p.roads, self.r.request_reach);
        for r in visible {
            let weighed = self.weigh_cargo_request(a, r, search);
            count_tally!(
                self.s.board.tally(),
                weighed(weighed.err().map(RequestOutcome::from))
            );
            let Ok(pick) = weighed else {
                continue;
            };
            if best.is_none_or(|b| pick.score > b.score) {
                best = Some(pick);
            }
        }
        best
    }

    /// The same terms as `weigh_source` without the purchase: the reward of the lot less the road's
    /// fees, per-unit charges and tolls to the poster, the weeks of upkeep and, when trip costs
    /// count, the expected cargo loss.
    fn weigh_cargo_request(
        &self,
        a: usize,
        r: usize,
        search: &TripSearch,
    ) -> Result<RequestPick, Refusal> {
        let q = self.s.board.requests()[r];
        if self.barred(a, &q, search) {
            return Err(Refusal::Barred);
        }
        let room = self.poster_room(&q).ok_or(Refusal::PosterFull)?;
        let carried = self.cargo_of(a, q.good);
        if carried <= 0 {
            return Err(Refusal::NoSource);
        }
        let to_poster = self
            .walk(a, search.node, q.node, q.good, &search.reach)
            .ok_or(Refusal::NoRoad)?;
        if self.r.turn + to_poster.turns >= q.deadline {
            return Err(Refusal::NoSource);
        }
        if search.budget <= to_poster.fixed {
            return Err(Refusal::UnderFixedCost);
        }
        let worth = self.unit_load_cost(a);
        let bond = RequestBoard::bond_for(self.r.bond_permille, q.reward, 1);
        let unit_cost = (bond
            + Fx::mul_int_raw(1, to_poster.unit_raw)
            + Fx::mul_int_raw(worth, to_poster.toll_raw))
        .max(1);
        let lot = carried
            .min(room)
            .min(q.open)
            .min((search.budget - to_poster.fixed) / unit_cost);
        if lot <= 0 {
            return Err(Refusal::NoLot);
        }
        let mut profit = q.reward * lot
            - to_poster.fixed
            - Fx::mul_int_raw(lot, to_poster.unit_raw)
            - Fx::mul_int_raw(worth * lot, to_poster.toll_raw)
            - i64::from(to_poster.turns) * self.upkeep(a);
        if self.r.count_trip_costs {
            let value = q.reward * lot;
            for &route in &to_poster.routes {
                let chance = self.encounter_chance(a, route, value);
                profit -=
                    Fx::mul_int_raw(Fx::mul_int_raw(value, self.r.cargo_loss_raw), chance) / 2;
            }
        }
        if profit <= 0 {
            return Err(Refusal::NoProfit);
        }
        Ok(RequestPick {
            request: r,
            lot,
            source_cell: self.find_cell(search.node, q.good),
            // The group holds the goods: the lot path goes straight to the poster.
            source: -1,
            score: trip_score(profit, to_poster.turns, search.power),
        })
    }

    /// What a unit of the group's load cost it, on average.
    fn unit_load_cost(&self, a: usize) -> i64 {
        let mut units = 0i64;
        let mut r = self.x.first_row[a];
        while r >= 0 {
            units += i64::from(self.s.cargo_quantity[u(r)]);
            r = self.x.next_row[u(r)];
        }
        if units > 0 {
            self.s.load_cost[a].max(0) / units
        } else {
            0
        }
    }

    /// The score of the sale the group would make with its cargo: carrying it to where it sells
    /// for most (`start_selling_trip`), or nothing when no route pays.
    fn carry_sale_score(&mut self, a: usize, node: i32, power: i32) -> i64 {
        self.collect_rows(a);
        let (route, net, _) = self.best_carry(a, node);
        if route < 0 {
            return 0;
        }
        trip_score(net, self.p.route_turns[u(route)], power)
    }

    /// A loaded group takes its best request for goods it carries when that beats the sale it was
    /// going to make with the cargo; the rest of the cargo goes along unchanged.
    pub(super) fn took_a_loaded_request(&mut self, a: usize, search: &TripSearch) -> bool {
        // Units carried for a client are not the group's to deliver.
        if self.has_client_cargo(a) {
            return false;
        }
        let Some(pick) = self.weigh_cargo_requests(a, search) else {
            return false;
        };
        if pick.score <= self.carry_sale_score(a, search.node, search.power) {
            return false;
        }
        self.take_request(a, &pick)
    }
}
