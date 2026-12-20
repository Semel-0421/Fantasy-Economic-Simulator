//! Loaded takes (request-board plan, Task 3; switch `request.loaded_takes`, off by default): a
//! group carrying cargo also weighs the visible requests for a good it carries and may deliver its
//! own units instead of carrying them to a sale. No purchase: the lot is held from the start, so
//! the existing lot path delivers it, pays from the escrow and moves the cost basis. The whole
//! cart rides to the poster unsold, so the road is costed on every unit it carries.
use super::job::{u, DetailedJob};
use super::job_requests::{Leg, Refusal, RequestPick};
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
        if self.board_closed(a, search) {
            return None;
        }
        let mut best: Option<RequestPick> = None;
        let visible = self
            .s
            .board
            .visible_from(search.node, self.p.roads, self.r.request_reach);
        for r in visible {
            if self.cargo_of(a, self.s.board.requests()[r].good) <= 0 {
                continue;
            }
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
    /// fees, the per-unit charges and tolls on the whole cart to the poster, the weeks of upkeep
    /// and, when trip costs count, the expected loss of the cart.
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
        let to_poster = self
            .walk(a, search.node, q.node, q.good, &search.reach)
            .ok_or(Refusal::NoRoad)?;
        if self.r.turn + to_poster.turns >= q.deadline {
            return Err(Refusal::NoSource);
        }
        let road = to_poster.fixed + self.cart_road_cost(a, &to_poster);
        if search.budget <= road {
            return Err(Refusal::UnderFixedCost);
        }
        let bond = RequestBoard::bond_for(self.r.bond_permille, q.reward, 1).max(1);
        let lot = carried
            .min(room)
            .min(q.open)
            .min((search.budget - road) / bond);
        if lot <= 0 {
            return Err(Refusal::NoLot);
        }
        let mut profit = q.reward * lot - road - i64::from(to_poster.turns) * self.upkeep(a);
        if self.r.count_trip_costs {
            let worth = self.unit_load_cost(a);
            let value = q.reward * lot + worth * (self.cart_units(a) - lot);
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
            // The group holds the goods: the lot path goes straight to the poster.
            source: -1,
            score: trip_score(profit, to_poster.turns, search.power),
        })
    }

    fn cart_units(&self, a: usize) -> i64 {
        let mut units = 0i64;
        let mut r = self.x.first_row[a];
        while r >= 0 {
            units += i64::from(self.s.cargo_quantity[u(r)]);
            r = self.x.next_row[u(r)];
        }
        units
    }

    /// What a unit of the group's load cost it, on average.
    fn unit_load_cost(&self, a: usize) -> i64 {
        let units = self.cart_units(a);
        if units > 0 {
            self.s.load_cost[a].max(0) / units
        } else {
            0
        }
    }

    /// The per-unit charges and the tolls the whole cart pays down `leg`, as `trip_charges` bills
    /// them at each stop.
    fn cart_road_cost(&self, a: usize, leg: &Leg) -> i64 {
        let mut cost = 0i64;
        let mut r = self.x.first_row[a];
        while r >= 0 {
            let (good, units) = (
                self.s.cargo_good[u(r)],
                i64::from(self.s.cargo_quantity[u(r)]),
            );
            cost += Fx::mul_int_raw(units, leg.unit_raw);
            for &route in &leg.routes {
                cost += self.stop_toll(a, self.p.route_to[u(route)], good, units);
            }
            r = self.x.next_row[u(r)];
        }
        cost
    }

    /// The toll on `units` of `good` arriving at `to`, in the group's coins.
    fn stop_toll(&self, a: usize, to: i32, good: i32, units: i64) -> i64 {
        let cell = self.find_nearest_cell(to, good);
        if cell < 0 {
            return 0;
        }
        let value = units * i64::from(self.p.price[u(cell)]);
        self.spend(a, to, Fx::mul_int_raw(value, self.toll_rate(to, good)))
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
    /// going to make with the cargo; the rest of the cargo rides along to the poster.
    pub(super) fn took_a_loaded_request(&mut self, a: usize, search: &TripSearch) -> bool {
        let Some(pick) = self.weigh_cargo_requests(a, search) else {
            count_tally!(self.s.board.tally(), decide(RequestOutcome::HasCargo));
            return false;
        };
        if pick.score <= self.carry_sale_score(a, search.node, search.power) {
            count_tally!(self.s.board.tally(), decide(RequestOutcome::LostToTrade));
            return false;
        }
        let taken = self.take_request(a, &pick);
        count_tally!(
            self.s.board.tally(),
            decide(if taken {
                RequestOutcome::Taken
            } else {
                RequestOutcome::NoBudget
            })
        );
        taken
    }
}
