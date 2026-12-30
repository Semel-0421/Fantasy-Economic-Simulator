use super::{merchant_holder, warehouse_holder, CargoBasis, CargoLot, CargoTable};
#[cfg(test)]
use super::{LotMark, PLAYER_CART};
use crate::agents::facilities::rows::mark;
use crate::stats::Account;

fn warehouse_facility(holder: i32) -> Option<i32> {
    (warehouse_holder(0)..merchant_holder(0))
        .contains(&holder)
        .then(|| holder - warehouse_holder(0))
}

fn lot_facilities(lot: &CargoLot) -> [Option<i32>; 2] {
    let CargoLot {
        units: _,
        basis: _,
        basis_currency: _,
        origin: _,
        title,
        replacement: _,
        receipt: _,
        on_order: _,
        mark,
    } = lot;
    let title = match title {
        Some((Account::Facility(f), _)) => Some(*f),
        _ => None,
    };
    [title, mark.map(|seal| seal.maker)]
}

impl CargoTable {
    fn cargo_facilities(&self) -> impl Iterator<Item = i32> + '_ {
        let Self {
            holder,
            good: _,
            quantity,
            basis: CargoBasis(lots),
            index: _,
            basis_log: _,
        } = self;
        let warehouses = holder
            .iter()
            .zip(quantity)
            .filter(|&(_, &units)| units > 0)
            .filter_map(|(&holder, _)| warehouse_facility(holder));
        let named_lots = lots.values().flatten().flat_map(lot_facilities).flatten();
        warehouses.chain(named_lots)
    }

    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        self.cargo_facilities().for_each(|f| mark(used, f));
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let f = f as i32;
        debug_assert!(
            self.cargo_facilities().all(|n| n != f),
            "cargo is still held by, titled to or marked by facility {f}"
        );
        // Older saves may contain empty rows that normal cargo changes would have removed.
        let holder = warehouse_holder(f);
        while let Some(&row) = self.index.rows_of(holder).last() {
            self.remove_row_swap_back(row as usize);
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        use std::fmt::Write;

        let f = f as i32;
        let warehouse = warehouse_holder(f);
        let mut dump = String::new();
        for (good, units) in self.collect(warehouse) {
            writeln!(dump, "warehouse f good {good}: {units}").unwrap();
        }
        let CargoBasis(lots) = &self.basis;
        for (&(holder, good), lots) in lots {
            let label = if holder == warehouse {
                "warehouse f".to_owned()
            } else {
                holder.to_string()
            };
            for (position, lot) in lots
                .iter()
                .enumerate()
                .filter(|(_, lot)| holder == warehouse || lot_facilities(lot).contains(&Some(f)))
            {
                let lot = format!("{lot:?}")
                    .replace(&format!("Facility({f})"), "Facility(f)")
                    .replace(&format!("maker: {f} }}"), "maker: f }");
                writeln!(dump, "{label} good {good} lot {position}: {lot}").unwrap();
            }
        }
        dump
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_keeps_the_holder_and_the_title_until_the_lot_leaves() {
        let mut cargo = CargoTable::default();
        let warehouse = warehouse_holder(1);
        cargo.change(warehouse, 0, 1);
        cargo.add_titled_lot(
            PLAYER_CART,
            0,
            Account::Facility(2),
            None,
            CargoLot::new(1, None),
        );
        cargo.change(merchant_holder(3), 0, 1);

        let mut used = [false; 4];
        cargo.referred_facilities(&mut used);
        assert_eq!(used, [false, true, true, false]);
        assert_ne!(cargo.facility_dump(1), cargo.facility_dump(3));
        assert_ne!(cargo.facility_dump(2), cargo.facility_dump(3));

        cargo.change(warehouse, 0, -1);
        cargo.take_for_owner(PLAYER_CART, 0, Account::Facility(2), 1);
        for f in [1, 2] {
            cargo.clear_facility(f);
            assert_eq!(
                cargo.facility_dump(f),
                CargoTable::default().facility_dump(f)
            );
        }
    }

    #[test]
    fn an_empty_warehouse_from_an_older_save_can_be_reused() {
        let mut cargo = CargoTable::default();
        let warehouse = warehouse_holder(1);
        cargo.holder.push(warehouse);
        cargo.good.push(0);
        cargo.quantity.push(0);
        cargo.index.rebuild(&cargo.holder, &cargo.good);

        let mut used = [false; 2];
        cargo.referred_facilities(&mut used);
        assert_eq!(used, [false; 2]);
        cargo.clear_facility(1);
        assert_eq!(
            cargo.facility_dump(1),
            CargoTable::default().facility_dump(1)
        );
        assert_eq!(cargo.count(), 0);
    }

    #[test]
    fn a_protected_name_still_names_the_maker_in_someone_elses_cargo() {
        let mut cargo = CargoTable::default();
        cargo.add_lot(
            PLAYER_CART,
            0,
            CargoLot::new(1, None).sealed(Some(LotMark { name: 0, maker: 1 })),
        );
        let mut used = [false; 2];
        cargo.referred_facilities(&mut used);
        assert_eq!(used, [false, true]);
    }
}
