//! Advance facility-title direct shipments, reusing the ordinary arrival intake.
use super::flow_job::road_loss_raw;
use super::job::{u, DetailedJob};
use crate::agents::intermediation::carriage::{expected_raid_loss, AggregateRoute};
use crate::agents::intermediation::Shipment;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{Account, TransferKind};
use std::collections::BTreeSet;

impl DetailedJob<'_> {
    pub(super) fn step_facility_shipments(&mut self) -> BTreeSet<usize> {
        let shipments: Vec<_> = self
            .s
            .shipments
            .iter()
            .filter_map(|(&id, shipment)| {
                shipment.direct_facility().map(|_| (id, shipment.clone()))
            })
            .collect();
        let mut rows = BTreeSet::new();
        for (id, shipment) in shipments {
            let row = u(shipment.carrying_row);
            rows.insert(row);
            if self.r.turn > shipment.dispatch_turn {
                self.step_facility_shipment(id, row, &shipment);
            }
        }
        rows
    }

    fn step_facility_shipment(&mut self, id: i32, row: usize, shipment: &Shipment) {
        let scheduled = self.s.arrival_turn[row];
        if self.r.turn < scheduled {
            self.pay_upkeep(row);
            return;
        }
        let destination = self.s.destination[row];
        let origin = self.s.node[row];
        if scheduled >= shipment.arrival_turn {
            if let Some(arrived) = self.arrive(row) {
                self.hold_arrival(row, arrived);
                self.update_facility_shipment(id, row, false);
            } else {
                self.s.shipments.remove(&id);
            }
            if self.is_detailed(row) {
                self.pay_upkeep(row);
            }
            return;
        }
        // Without a way it waits where it is and asks again next week.
        if self.send_on(id, row, shipment, (origin, destination)) {
            self.update_facility_shipment(id, row, true);
        }
        self.pay_upkeep(row);
    }

    fn send_on(
        &mut self,
        id: i32,
        row: usize,
        shipment: &Shipment,
        (origin, destination): (i32, i32),
    ) -> bool {
        let scheduled = self.s.arrival_turn[row];
        let first = scheduled <= shipment.dispatch_turn + 1;
        let (roads, routes) = (self.p.roads, self.p.routes);
        if first && scheduled > shipment.dispatch_turn {
            let Some(route) = AggregateRoute::under_way(roads, routes, origin, destination) else {
                return false;
            };
            self.send_aggregate_facility(row, origin, shipment.owner, &route);
            let arrival = self.r.turn + route.weeks;
            self.s.shipments.get_mut(&id).unwrap().arrival_turn = arrival;
            self.s.arrival_turn[row] = arrival;
            return true;
        }
        let left = match first {
            true => roads.turns(origin, destination).unwrap_or(0),
            false => shipment.arrival_turn - self.r.turn,
        };
        let route = roads.path_under_way(routes, origin, destination, left);
        let Some(route) = route.filter(|route| !route.is_empty()) else {
            return false;
        };
        let weeks = |&road: &i32| self.p.route_turns[u(road)].max(1);
        let final_arrival = self.r.turn + route.iter().map(weeks).sum::<i32>();
        let arrival = self.r.turn + weeks(&route[0]);
        self.depart_facility(row, origin, route[0], shipment.owner);
        self.s.shipments.get_mut(&id).unwrap().arrival_turn = final_arrival;
        // Keep the receiving market in the row. The clock tracks the current hop, and the node
        // is already the next stop: the tables may be built again before the row gets there.
        self.s.destination[row] = destination;
        self.s.node[row] = self.p.route_to[u(route[0])];
        self.s.arrival_turn[row] = arrival;
        true
    }

    fn update_facility_shipment(&mut self, id: i32, row: usize, on_road: bool) {
        self.collect_rows(row);
        let (units, weight) = self
            .x
            .rows
            .iter()
            .map(|&index| {
                let quantity = self.s.cargo_quantity[u(index)];
                let good = self.s.cargo_good[u(index)];
                (
                    quantity,
                    i64::from(quantity) * i64::from(self.p.good_weight[u(good)]),
                )
            })
            .fold((0, 0), |(units, weight), (count, mass)| {
                (units + count, weight + mass)
            });
        let shipment = self.s.shipments.get_mut(&id).unwrap();
        if on_road {
            shipment.loss_applied += shipment.units - units;
        }
        shipment.units = units;
        shipment.reserved_capacity = weight;
    }

    fn send_aggregate_facility(
        &mut self,
        row: usize,
        origin: i32,
        owner: Account,
        route: &AggregateRoute,
    ) {
        self.collect_rows(row);
        let index = u(self.x.rows[0]);
        let good = self.s.cargo_good[index];
        let units = self.s.cargo_quantity[index];
        let fee = route
            .roads
            .iter()
            .map(|&road| self.route_fee(row, road, i64::from(units)))
            .sum();
        self.x.trip_stats[10] += self.facility_route_fee(row, origin, fee);
        for &road in &route.roads {
            self.x.trip_stats[11] += self.pay_facility_load_toll(owner, road, good, units);
        }
        self.mark_cargo_dispatched(row);
        let danger = self.g.vehicle_danger[usize::from(self.g.vehicle[row])];
        let rates = route
            .roads
            .iter()
            .map(|&road| road_loss_raw(self.p.route_expected_loss[u(road)], danger));
        let lost = expected_raid_loss(units, rates);
        let key = (self.s.cargo_holder[index], good);
        let lots =
            self.s
                .cargo_basis
                .take_carriage(key, &mut self.s.cargo_quantity[index], None, lost);
        for lot in lots {
            self.s.cargo_losses.push((
                CarryingLossKey {
                    node: origin,
                    good,
                    owner,
                    group: self.group_of(owner),
                    currency: lot.basis_currency.unwrap_or(self.p.continent[u(origin)]),
                    cause: CarryingLossCause::RoadTheft,
                },
                lot,
            ));
        }
        self.x.trip_stats[0] += 1;
    }

    pub(super) fn facility_route_fee(&mut self, row: usize, origin: i32, fee: i64) -> i64 {
        if let Some(&employer) = self.s.intermediation_rows.get(&row) {
            return self.pay_employer_operating_cost(
                row,
                origin,
                fee,
                TransferKind::RouteFee,
                (employer, &[]),
            );
        }
        self.pay_own_operating_cost(row, origin, fee, TransferKind::RouteFee)
    }

    pub(super) fn pay_facility_load_toll(
        &mut self,
        owner: Account,
        road: i32,
        good: i32,
        units: i32,
    ) -> i64 {
        self.note_untolled(road, good, i64::from(units));
        let tolls: Vec<_> = self.tolls_by(road, good, i64::from(units)).collect();
        let pay = |(place, due)| self.pay_facility_toll(owner, place, due);
        tolls.into_iter().map(pay).sum()
    }
}
