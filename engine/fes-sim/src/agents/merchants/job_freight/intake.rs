use super::{u, DetailedJob};
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::intermediation::{agency, CarriageIntake};
use crate::stats::Account;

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
        let lots = self.s.cargo_basis.take_carriage(
            key,
            &mut self.s.cargo_quantity[cargo],
            Some(id),
            units,
        );
        let owner = self.s.carriage_terms[&id].owner;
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
            self.deposit_carriage(id, intake, node, good, owner, lot);
        }
        (original, replacement)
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
                if cell < 0 {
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
                let spill = self.s.input_store.add_with_basis(
                    u(facility),
                    good,
                    i64::from(lot.units),
                    lot.basis,
                );
                assert_eq!(spill, 0);
            }
            CarriageIntake::FacilityWarehouse(facility) => {
                self.deposit_warehouse(facility, good, lot.with_delivery_title(owner));
                if let Some(agency) = self.s.carriage_agencies.get(&id) {
                    self.s.agency_shelf.get_mut(agency).unwrap().returned += lot.units;
                }
            }
            CarriageIntake::MarketShelf => {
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
                    self.s.lots.deposit(
                        cell,
                        owner,
                        lot.units,
                        self.p.price[cell],
                        lot.basis,
                        lot.basis_currency,
                    )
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
