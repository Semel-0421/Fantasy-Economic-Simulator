//! Contracted aggregate dispatches use a saved shipment clock and the common carriage settlement.
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::intermediation::carriage::{expected_raid_loss, AggregateRoute};
use crate::agents::intermediation::{LoadingState, LossCause, SettlementStatus, Shipment};
use crate::agents::merchants::flow_job::road_loss_raw;
use crate::agents::merchants::job::{u, DetailedJob};
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{Account, TransferKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
enum DispatchKind {
    Original,
    Replacement,
    Reposition,
}

struct DispatchLoad {
    contract: i32,
    kind: DispatchKind,
    units: i32,
}

impl DispatchLoad {
    /// The hold keeps the loads of other contracts, and those on their way, beside this one.
    fn holds(&self, lot: &CargoLot) -> bool {
        let is_replacement = matches!(self.kind, DispatchKind::Replacement);
        self.units > 0
            && lot.contract_id() == Some(self.contract)
            && lot.is_replacement() == is_replacement
    }
}

type Dispatches = BTreeMap<(usize, i32, i32), Vec<DispatchLoad>>;

impl DetailedJob<'_> {
    pub(in crate::agents::merchants) fn step_aggregate_carriage(&mut self) -> BTreeSet<usize> {
        let ids: Vec<_> = self
            .s
            .aggregate_carriage
            .keys()
            .copied()
            .filter(|&id| self.s.carriage_terms[&id].status != SettlementStatus::Closed)
            .collect();
        let mut dispatches = Dispatches::new();
        let mut rows = BTreeSet::new();
        for id in ids {
            let row = u(self.s.carriage_assignments[&id].row);
            rows.insert(row);
            self.collect_rows(row);
            self.observe_deadline(id);
            if !self.progress(id).departed {
                self.queue_original(row, id, &mut dispatches);
                continue;
            }
            if !self.aggregate_at_destination(id) {
                continue;
            }
            let accepted = self.accept_freight(id);
            self.reduce_shipment(id, accepted);
            self.settle_carriage_week(id, accepted);
            if self.s.carriage_terms[&id].status != SettlementStatus::Closed {
                self.queue_replacement(row, id, &mut dispatches);
            }
        }
        for ((row, origin, destination), loads) in dispatches {
            self.send_aggregate_dispatch(row, origin, destination, &loads);
        }
        rows
    }

    fn release_aggregate_agency_origin(&mut self, id: i32) {
        let assignment = &self.s.carriage_assignments[&id];
        let stage = &self.s.aggregate_carriage[&id];
        if stage.source_holder == merchant_holder(assignment.row) {
            let returned = self.accept_freight_at(id, stage.origin);
            self.settle_carriage_week(id, returned);
            return;
        }
        let key = (stage.source_holder, assignment.good);
        let terms = &self.s.carriage_terms[&id];
        let units = terms.signed_units;
        let owner = terms.owner;
        let row = self.cargo_at(key).expect("undispatched agency stock");
        let lots =
            self.s
                .cargo_basis
                .take_carriage(key, &mut self.s.cargo_quantity[row], Some(id), units);
        for lot in lots {
            self.s.cargo_basis.add(
                key,
                self.s.cargo_quantity[row],
                lot.with_delivery_title(owner),
            );
            self.s.cargo_quantity[row] += lot.units;
        }
        let agency = self.s.carriage_agencies[&id];
        self.s.agency_shelf.get_mut(&agency).unwrap().returned += units;
        self.settle_carriage_week(id, (units, 0));
    }

    fn queue_original(&mut self, row: usize, id: i32, dispatches: &mut Dispatches) {
        if self.returning_agency(id) {
            self.release_aggregate_agency_origin(id);
            return;
        }
        let assignment = &self.s.carriage_assignments[&id];
        let origin = self.s.aggregate_carriage[&id].origin;
        let destination = assignment.destination;
        let terms = &self.s.carriage_terms[&id];
        if self.r.turn > terms.deadline_turn {
            self.count_carrier_fault(id);
        }
        if self.g.mode[row] == crate::agents::facilities::MODE_AUTOMATED
            && self.s.destination[row] < 0
            && self.s.node[row] == origin
            && self.s.aggregate_origin_ready.contains(&id)
            && self.carriage_licence(
                row,
                origin,
                destination,
                self.s.carriage_assignments[&id].good,
            )
            && self.aggregate_route(origin, destination).is_some()
        {
            dispatches
                .entry((row, origin, destination))
                .or_default()
                .push(DispatchLoad {
                    contract: id,
                    kind: DispatchKind::Original,
                    units: self.s.carriage_terms[&id].signed_units,
                });
        }
    }

    fn aggregate_at_destination(&mut self, id: i32) -> bool {
        let progress = self.progress(id);
        let dispatch = if progress.replacement_departed {
            progress.replacement_dispatch
        } else {
            progress.dispatch
        };
        let Some(shipment) = self.s.shipments.get(&dispatch) else {
            return true;
        };
        let arrived = self.r.turn >= shipment.arrival_turn;
        let terms = &self.s.carriage_terms[&id];
        if self.r.turn > terms.deadline_turn
            && self.r.turn <= shipment.arrival_turn
            && shipment.units > 0
            && (!progress.replacement_departed
                || terms
                    .replacement
                    .as_ref()
                    .is_some_and(|extra| extra.cause != LossCause::Raid))
        {
            self.count_carrier_fault(id);
        }
        arrived
    }

    fn reduce_shipment(&mut self, id: i32, (original, replacement): (i32, i32)) {
        let progress = self.progress(id);
        let dispatches = [
            (progress.dispatch, original),
            (progress.replacement_dispatch, replacement),
        ];
        let unit_weight = i64::from(self.p.good_weight[u(self.s.carriage_assignments[&id].good)]);
        for (dispatch, accepted) in dispatches {
            if accepted > 0 {
                let shipment = self
                    .s
                    .shipments
                    .get_mut(&dispatch)
                    .expect("accepted aggregate shipment");
                shipment.units -= accepted;
                shipment.reserved_capacity = i64::from(shipment.units) * unit_weight;
            }
        }
    }

    pub(in crate::agents::merchants) fn aggregate_replacement_location(&self, id: i32) -> i32 {
        let assignment = &self.s.carriage_assignments[&id];
        let ready = self.s.aggregate_carriage[&id].replacement_ready;
        self.progress(id)
            .replacement_source
            .filter(|_| ready.is_some_and(|turn| turn <= self.r.turn))
            .unwrap_or(assignment.destination)
    }

    fn queue_replacement(&mut self, row: usize, id: i32, dispatches: &mut Dispatches) {
        if self.s.aggregate_carriage[&id]
            .replacement_ready
            .is_some_and(|turn| turn > self.r.turn)
        {
            return;
        }
        let origin = self.aggregate_replacement_location(id);
        let Some(quote) = self.select_replacement(row, id, origin) else {
            return;
        };
        if quote.node != origin {
            let travel = self
                .aggregate_route(origin, quote.node)
                .expect("reachable replacement market");
            self.s
                .aggregate_carriage
                .get_mut(&id)
                .unwrap()
                .replacement_ready = self.r.turn.checked_add(travel.weeks);
            self.s
                .carriage_progress
                .get_mut(&id)
                .unwrap()
                .replacement_source = Some(quote.node);
            dispatches
                .entry((row, origin, quote.node))
                .or_default()
                .push(DispatchLoad {
                    contract: id,
                    kind: DispatchKind::Reposition,
                    units: 0,
                });
            return;
        }
        let (cause, units) = self.replacement_request(id).expect("quoted replacement");
        if self.buy_replacement(row, id, quote, cause, units) {
            self.s
                .aggregate_carriage
                .get_mut(&id)
                .unwrap()
                .replacement_ready = None;
            let destination = self.s.carriage_assignments[&id].destination;
            dispatches
                .entry((row, origin, destination))
                .or_default()
                .push(DispatchLoad {
                    contract: id,
                    kind: DispatchKind::Replacement,
                    units,
                });
        }
    }

    pub(in crate::agents::merchants) fn aggregate_replacement_room(
        &self,
        row: usize,
        good: i32,
    ) -> i32 {
        let mut used = 0i64;
        let mut same_good = 0i64;
        for index in self.x.rows.iter().map(|&r| u(r)) {
            let cargo_good = self.s.cargo_good[index];
            let units = i64::from(self.s.cargo_quantity[index]);
            used += units * i64::from(self.p.good_weight[u(cargo_good)]);
            if cargo_good == good {
                same_good += units;
            }
        }
        for (&id, stage) in &self.s.aggregate_carriage {
            let assignment = &self.s.carriage_assignments[&id];
            let terms = &self.s.carriage_terms[&id];
            if assignment.row != row as i32
                || stage.source_holder == merchant_holder(row as i32)
                || self.progress(id).departed
                || terms.status == SettlementStatus::Closed
            {
                continue;
            }
            let units = i64::from(terms.signed_units);
            used += units * i64::from(self.p.good_weight[u(assignment.good)]);
            if assignment.good == good {
                same_good += units;
            }
        }
        let capacity = self.capacity(
            row,
            self.g.levels[usize::from(self.g.scale[row])].max_weight,
        );
        let free = capacity.saturating_sub(used).max(0);
        let unit = i64::from(self.p.good_weight[u(good)]);
        let quantity_room = (i64::from(i32::MAX) - same_good).max(0);
        quantity_room.min(if unit > 0 { free / unit } else { quantity_room }) as i32
    }

    /// A signed load finishes, whatever became of its entry.
    fn aggregate_route(&self, origin: i32, destination: i32) -> Option<AggregateRoute> {
        AggregateRoute::under_way(self.p.roads, self.p.routes, origin, destination)
    }

    fn send_aggregate_dispatch(
        &mut self,
        row: usize,
        origin: i32,
        destination: i32,
        loads: &[DispatchLoad],
    ) {
        let route = self
            .aggregate_route(origin, destination)
            .expect("viable aggregate route");
        let links: Vec<_> = loads
            .iter()
            .map(|load| {
                let id = load.contract;
                let progress = self.progress(id);
                (
                    id,
                    match load.kind {
                        DispatchKind::Original => progress.dispatch,
                        DispatchKind::Replacement | DispatchKind::Reposition => {
                            progress.replacement_dispatch
                        }
                    },
                )
            })
            .collect();
        let units = loads.iter().map(|load| i64::from(load.units)).sum();
        let fee = route
            .roads
            .iter()
            .map(|&road| self.route_fee(row, road, units))
            .sum();
        let upkeep = self.upkeep(row).saturating_mul(i64::from(route.weeks));
        let linked = (loads[0].contract, links.as_slice());
        self.x.trip_stats[10] +=
            self.pay_linked_carriage_cost(row, origin, fee, TransferKind::RouteFee, linked);
        self.x.trip_stats[14] +=
            self.pay_linked_carriage_cost(row, origin, upkeep, TransferKind::Upkeep, linked);
        let danger = self.g.vehicle_danger[usize::from(self.g.vehicle[row])];
        let rates = route
            .roads
            .iter()
            .map(|&road| road_loss_raw(self.p.route_expected_loss[u(road)], danger))
            .collect::<Vec<_>>();
        self.x.trip_stats[0] += 1;
        for (load, (_, dispatch)) in loads.iter().zip(links) {
            if load.units > 0 {
                self.load_aggregate_shipment(row, origin, load, dispatch, route.weeks, &rates);
                self.charge_aggregate_tolls(load, &route);
            }
        }
        self.collect_rows(row);
        self.pay_makers(row, (origin, destination), |lot| {
            loads.iter().any(|load| load.holds(lot))
        });
    }

    fn load_aggregate_shipment(
        &mut self,
        row: usize,
        origin: i32,
        load: &DispatchLoad,
        dispatch: i32,
        weeks: i32,
        rates: &[i64],
    ) {
        let id = load.contract;
        let replacement = matches!(load.kind, DispatchKind::Replacement);
        let good = self.s.carriage_assignments[&id].good;
        let holder = if replacement {
            merchant_holder(row as i32)
        } else {
            self.s.aggregate_carriage[&id].source_holder
        };
        let key = (holder, good);
        let index = self
            .cargo_at(key)
            .expect("contracted stock is ready to load");
        let lost = expected_raid_loss(load.units, rates.iter().copied());
        let lost_lots = self.s.cargo_basis.take_carriage(
            key,
            &mut self.s.cargo_quantity[index],
            Some(id),
            lost,
        );
        let lots = self.s.cargo_basis.take_carriage(
            key,
            &mut self.s.cargo_quantity[index],
            Some(id),
            load.units - lost,
        );
        for lot in lots {
            self.add_cargo(row, good, lot.with_dispatch_node(origin));
        }
        self.record_aggregate_loss(id, origin, lost_lots, lost, replacement);
        let progress = self.s.carriage_progress.get_mut(&id).unwrap();
        if replacement {
            progress.replacement_departed = true;
        } else {
            progress.departed = true;
        }
        let terms = self.s.carriage_terms.get_mut(&id).unwrap();
        terms.custodian = Account::Merchant(row as i32);
        let owner = terms
            .replacement
            .as_ref()
            .filter(|_| replacement)
            .map_or(terms.owner, |extra| extra.owner);
        let unit_weight = i64::from(self.p.good_weight[u(good)]);
        let units = load.units - lost;
        let agency = self.s.carriage_agencies.get(&id).copied();
        if let Some(agency) = agency {
            let terms = self.s.agency_terms.get_mut(&agency).unwrap();
            terms.shipment = Some(dispatch);
            terms.loading = LoadingState::Loaded;
        }
        let shipment = Shipment {
            contract: id,
            lot: terms.lot,
            owner,
            facility_title: None,
            agency,
            carrying_row: row as i32,
            weight: i64::from(load.units) * unit_weight,
            dispatch_turn: self.r.turn,
            arrival_turn: self
                .r
                .turn
                .checked_add(weeks)
                .expect("carriage arrival turn"),
            reserved_capacity: i64::from(units) * unit_weight,
            units,
            loss_applied: lost,
        };
        assert!(self.s.shipments.insert(dispatch, shipment).is_none());
    }

    fn charge_aggregate_tolls(&mut self, load: &DispatchLoad, route: &AggregateRoute) {
        let good = self.s.carriage_assignments[&load.contract].good;
        let replacement = matches!(load.kind, DispatchKind::Replacement);
        for &road in &route.roads {
            let tolls: Vec<_> = self.tolls_by(road, good, i64::from(load.units)).collect();
            for (place, due) in tolls {
                let treasury = self.state_account(place);
                self.x.trip_stats[11] +=
                    self.pay_contract_toll(load.contract, replacement, place, treasury, due);
            }
        }
    }

    fn cargo_at(&self, (holder, good): (i32, i32)) -> Option<usize> {
        self.s
            .cargo_holder
            .iter()
            .zip(&self.s.cargo_good)
            .position(|(&owner, &item)| (owner, item) == (holder, good))
    }

    fn record_aggregate_loss(
        &mut self,
        id: i32,
        origin: i32,
        lots: Vec<CargoLot>,
        lost: i32,
        replacement: bool,
    ) {
        if lost == 0 {
            return;
        }
        let good = self.s.carriage_assignments[&id].good;
        for lot in lots {
            let owner = lot.title().expect("aggregate loss has a shipper title");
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
        self.record_carriage_raid(id, replacement, lost);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_core::Fx;

    #[test]
    fn expected_loss_uses_the_existing_one_road_rounding() {
        let raw = Fx::from_permille(200).raw();
        for units in [1, 2, 3, 5, 100, i32::MAX] {
            assert_eq!(
                expected_raid_loss(units, [raw]),
                Fx::mul_int_raw(i64::from(units), raw) as i32
            );
        }
    }

    #[test]
    fn independent_roads_apply_one_loss_to_the_shipment() {
        let rates = [200, 300].map(|rate| Fx::from_permille(rate).raw());
        assert_eq!(expected_raid_loss(100, rates), 44);
        assert_eq!(expected_raid_loss(2, rates), 1);
    }
}
