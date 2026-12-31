use super::{u, DetailedJob};
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::contract_system::{SupplyArrival, SupplyPayment};
use crate::agents::input_store::InputLot;
use crate::agents::intermediation::{agency, CarriageIntake, SettlementStatus};
use crate::economy::settlement::{exchange::ExchangeLedger, funded_units};
use crate::stats::{Account, TransferKind};
use fes_core::Fx;

impl DetailedJob<'_> {
    pub(in crate::agents::merchants) fn original_held(&self, id: i32) -> i32 {
        self.held_on_leg(id, false)
    }

    pub(in crate::agents::merchants) fn replacement_held(&self, id: i32) -> i32 {
        self.held_on_leg(id, true)
    }

    fn held_on_leg(&self, id: i32, replacement: bool) -> i32 {
        let Some(cargo) = self.carriage_cargo_row(id) else {
            return 0;
        };
        let key = (self.s.cargo_holder[cargo], self.s.cargo_good[cargo]);
        self.s
            .cargo_basis
            .lots(key, self.s.cargo_quantity[cargo])
            .filter(|lot| lot.contract_id() == Some(id) && lot.is_replacement() == replacement)
            .map(|lot| lot.units)
            .sum()
    }

    fn carriage_cargo_row(&self, id: i32) -> Option<usize> {
        let assignment = &self.s.carriage_assignments[&id];
        let mut row = self.x.first_row[u(assignment.row)];
        while row >= 0 {
            if self.s.cargo_good[u(row)] == assignment.good {
                return Some(u(row));
            }
            row = self.x.next_row[u(row)];
        }
        None
    }

    pub(in crate::agents::merchants) fn accept_freight(&mut self, id: i32) -> (i32, i32) {
        self.accept_freight_at(id, self.s.carriage_assignments[&id].destination)
    }

    pub(in crate::agents::merchants) fn accept_freight_at(
        &mut self,
        id: i32,
        node: i32,
    ) -> (i32, i32) {
        let Some(cargo) = self.carriage_cargo_row(id) else {
            return (0, 0);
        };
        let good = self.s.carriage_assignments[&id].good;
        let intake = if self.returning_agency(id) && self.find_cell(node, good) < 0 {
            let Some(facility) = self.return_warehouse(node, good) else {
                return (0, 0);
            };
            CarriageIntake::FacilityWarehouse(facility)
        } else {
            self.progress(id).intake
        };
        let key = (self.s.cargo_holder[cargo], good);
        let units = (self.original_held(id) + self.replacement_held(id))
            .min(self.intake_room(id, intake, node, good));
        if units <= 0 {
            return (0, 0);
        }
        let owner = self.s.carriage_terms[&id].owner;
        let mut supply = (intake == CarriageIntake::MarketShelf
            && self.s.supply_legs.get(&id) == Some(&true))
        .then(|| self.supply_arrival(id, node, u(self.find_cell(node, good)), owner, units));
        let units = supply.as_ref().map_or(units, |arrival| arrival.units);
        if units == 0 {
            return (0, 0);
        }
        let lots = self.s.cargo_basis.take_carriage(
            key,
            &mut self.s.cargo_quantity[cargo],
            Some(id),
            units,
        );
        let mut original = 0;
        let mut replacement = 0;
        for lot in lots {
            let delivered = if lot.is_replacement() {
                &mut replacement
            } else {
                &mut original
            };
            let lot = self.carriage_tax_basis(id, lot, *delivered);
            *delivered += lot.units;
            self.observe_unload(node, good, lot);
            if let Some(arrival) = &mut supply {
                arrival.lots.push(lot);
            } else {
                self.deposit_carriage(id, intake, node, good, owner, lot);
            }
        }
        if let Some(arrival) = supply {
            self.s.lots.reserve_intake_room(arrival.cell, units);
            self.s.supply_arrivals.push(arrival);
        }
        (original, replacement)
    }

    fn supply_arrival(
        &mut self,
        id: i32,
        node: i32,
        cell: usize,
        owner: Account,
        units: i32,
    ) -> SupplyArrival {
        let mut arrival = SupplyArrival::new(id, cell, owner, units);
        let Some(&row_id) = self.s.supply_intake.legs.get(&id) else {
            return arrival;
        };
        arrival.row = Some(row_id);
        let row = &self.s.supply_intake.rows[&row_id];
        if row.stopped {
            return arrival;
        }
        let consign_reserve = self.r.turn >= row.expiry
            && !row
                .legs
                .iter()
                .any(|&leg| leg != id && self.supply_leg_travelling(leg));
        let share = self.s.supply_intake.deposit_share;
        let (seller, buyer, unit) = (row.seller, row.buyer, row.unit);
        let draw = row.draw(share);
        let currency = self.p.continent[u(node)];
        let from = self.carriage_currency(buyer);
        let to = self.carriage_currency(seller);
        let payment = SupplyPayment::from_rates(
            buyer,
            seller,
            (from, to),
            self.rate(currency, from),
            self.rate(currency, to),
            Fx::from_raw(self.r.exchange_fee_raw),
        );
        let due = |qty| qty * unit - draw(qty);
        let funds = self.s.balance(buyer).unwrap_or(0).max(0);
        let cash_units = funded_units(i64::from(units), |qty| {
            payment.affordable_amount(due(qty), funds)
        });
        let mut budget = self
            .s
            .exchange
            .take()
            .expect("the job holds the turn FX budget");
        let purchased = funded_units(cash_units, |qty| {
            payment.fits_in(&mut *self.s, &budget, due(qty), funds)
        });
        let purchased = if payment.has_principals(due(purchased)) {
            purchased
        } else {
            funded_units(purchased, |qty| due(qty) == 0)
        };
        arrival.payment = due(purchased);
        payment.post_in(
            &mut *self.s,
            &mut budget,
            arrival.payment,
            self.r.turn,
            TransferKind::Purchase,
        );
        self.s.exchange = Some(budget);
        arrival.purchased = purchased as i32;
        arrival.draw = draw(purchased);
        let unfunded = units - cash_units as i32;
        if unfunded > 0 {
            arrival.breach = Some((unfunded, due(i64::from(units)) - due(cash_units)));
        }
        if !consign_reserve {
            arrival.units = arrival.purchased + unfunded;
        }
        let row = self.s.supply_intake.rows.get_mut(&row_id).unwrap();
        row.prepaid -= arrival.draw;
        row.stopped |= arrival.breach.is_some();
        arrival
    }

    fn supply_leg_travelling(&self, id: i32) -> bool {
        let terms = &self.s.carriage_terms[&id];
        if terms.status == SettlementStatus::Closed
            || terms.delivered_units + terms.losses.iter().map(|loss| loss.units).sum::<i32>()
                >= terms.signed_units
        {
            return false;
        }
        let progress = self.progress(id);
        if !progress.departed {
            return true;
        }
        if self.s.aggregate_carriage.contains_key(&id) {
            return self.s.shipments[&progress.dispatch].arrival_turn > self.r.turn;
        }
        let assignment = &self.s.carriage_assignments[&id];
        let row = u(assignment.row);
        self.s.node[row] != assignment.destination
            && (self.s.destination[row] != assignment.destination
                || self.s.arrival_turn[row] > self.r.turn)
    }

    fn intake_room(&self, id: i32, intake: CarriageIntake, node: i32, good: i32) -> i32 {
        if !self.intake_is_at_destination(intake, node) {
            return 0;
        }
        match intake {
            CarriageIntake::FacilityInput(facility) => {
                let store = &self.s.input_store;
                (store.cap(u(facility), good) - store.held(u(facility), good))
                    .clamp(0, i64::from(i32::MAX)) as i32
            }
            CarriageIntake::FacilityWarehouse(facility) => self.warehouse_room(facility, good),
            CarriageIntake::MarketShelf => {
                let cell = self.find_cell(node, good);
                if cell < 0 || self.p.price[u(cell)] < 0 {
                    0
                } else if self
                    .s
                    .carriage_agencies
                    .get(&id)
                    .is_some_and(|agency| self.s.agency_terms[agency].closed_turn.is_none())
                {
                    self.s.lots.agency_room(u(cell))
                } else {
                    self.s.lots.consign_room(u(cell))
                }
            }
        }
    }

    fn return_warehouse(&self, node: i32, good: i32) -> Option<i32> {
        self.g
            .facility_nodes
            .iter()
            .zip(self.g.facility_levels)
            .enumerate()
            .find_map(|(facility, (&at, &level))| {
                (at == node && level > 0 && self.warehouse_room(facility as i32, good) > 0)
                    .then_some(facility as i32)
            })
    }

    fn intake_is_at_destination(&self, intake: CarriageIntake, destination: i32) -> bool {
        match intake {
            CarriageIntake::FacilityInput(facility)
            | CarriageIntake::FacilityWarehouse(facility) => {
                self.g.facility_nodes.get(u(facility)) == Some(&destination)
            }
            CarriageIntake::MarketShelf => true,
        }
    }

    fn warehouse_room(&self, facility: i32, good: i32) -> i32 {
        let holder = warehouse_holder(facility);
        let mut load = (0i64, 0i64);
        let mut held = 0;
        for (row, &id) in self.s.cargo_holder.iter().enumerate() {
            if id != holder {
                continue;
            }
            let item = self.s.cargo_good[row];
            let units = self.s.cargo_quantity[row];
            load.0 += i64::from(units) * i64::from(self.p.good_weight[u(item)]);
            load.1 += i64::from(units) * i64::from(self.p.good_size[u(item)]);
            if item == good {
                held = units;
            }
        }
        self.r
            .warehouse_capacity
            .max_additional(load, self.p.good_weight[u(good)], self.p.good_size[u(good)])
            .min(i32::MAX - held)
    }

    fn deposit_carriage(
        &mut self,
        id: i32,
        intake: CarriageIntake,
        node: i32,
        good: i32,
        owner: Account,
        lot: CargoLot,
    ) {
        match intake {
            CarriageIntake::FacilityInput(facility) => {
                let input = InputLot {
                    mark: lot.mark,
                    ..InputLot::new(i64::from(lot.units), lot.basis)
                };
                let spill = self.s.input_store.add_lot(u(facility), good, input);
                assert_eq!(spill, 0);
            }
            CarriageIntake::FacilityWarehouse(facility) => {
                self.deposit_warehouse(facility, good, lot.with_delivery_title(owner));
                if let Some(agency) = self.s.carriage_agencies.get(&id) {
                    self.s.agency_shelf.get_mut(agency).unwrap().returned += lot.units;
                }
            }
            CarriageIntake::MarketShelf => {
                let own = !self.s.carriage_agencies.contains_key(&id);
                let left = match own {
                    true => self.fill_orders_with((node, good), owner, lot),
                    false => Some(lot),
                };
                let Some(lot) = left else {
                    return;
                };
                let cell = u(self.find_cell(node, good));
                let accepted = if let Some(&agency) = self.s.carriage_agencies.get(&id) {
                    agency::deposit_arrival(
                        &mut self.s.lots,
                        self.s.agency_terms.get_mut(&agency).unwrap(),
                        self.s.agency_shelf.get_mut(&agency).unwrap(),
                        agency,
                        (cell, self.p.price[cell], self.r.turn),
                        lot,
                    )
                } else {
                    let price = self.p.price[cell];
                    let (basis, currency) = (lot.basis, lot.basis_currency);
                    let lots = &mut self.s.lots;
                    let accepted = lots.deposit(cell, owner, lot.units, price, basis, currency);
                    lots.seal_last(cell, lot.mark);
                    accepted
                };
                assert!(accepted, "carriage intake room was checked");
                self.s.deposited_owned[cell] =
                    self.s.deposited_owned[cell].saturating_add(lot.units);
                if self.carriage_currency(owner) != self.p.continent[u(node)] {
                    self.s.lots.reserve_for_foreign_settlement(cell, owner);
                }
            }
        }
    }

    fn deposit_warehouse(&mut self, facility: i32, good: i32, lot: CargoLot) {
        let holder = warehouse_holder(facility);
        let key = (holder, good);
        let row = self
            .s
            .cargo_holder
            .iter()
            .zip(&self.s.cargo_good)
            .position(|(&h, &g)| (h, g) == key);
        if let Some(row) = row {
            let previous = self.s.cargo_quantity[row];
            self.s.cargo_quantity[row] += lot.units;
            self.s.cargo_basis.add(key, previous, lot);
        } else {
            self.s.cargo_holder.push(holder);
            self.s.cargo_good.push(good);
            self.s.cargo_quantity.push(lot.units);
            self.slot_warehouse_lot(key, lot);
        }
    }

    fn slot_warehouse_lot(&mut self, key: (i32, i32), lot: CargoLot) {
        self.x.next_row.push(-1);
        self.s.cargo_basis.add(key, 0, lot);
    }
}
