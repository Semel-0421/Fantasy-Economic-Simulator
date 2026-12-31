//! Lookup index over the cargo rows. Derived from the columns; never saved or compared.
use crate::type_map::IntMap;

#[derive(Clone, Debug, Default)]
pub(super) struct CargoIndex {
    rows: IntMap<(i32, i32), u32>,
    /// Row numbers per holder, ascending. A holder without rows may keep an empty list.
    by_holder: IntMap<i32, Vec<u32>>,
}

impl CargoIndex {
    pub(super) fn row(&self, holder: i32, good: i32) -> Option<usize> {
        self.rows.get(&(holder, good)).map(|&row| row as usize)
    }

    pub(super) fn rows_of(&self, holder: i32) -> &[u32] {
        self.by_holder.get(&holder).map_or(&[], Vec::as_slice)
    }

    pub(super) fn rebuild(&mut self, holders: &[i32], goods: &[i32]) {
        self.rows.clear();
        self.by_holder.values_mut().for_each(Vec::clear);
        for (row, (&holder, &good)) in holders.iter().zip(goods).enumerate() {
            self.push(row, holder, good);
        }
    }

    /// Records a row appended at the end of the table.
    pub(super) fn push(&mut self, row: usize, holder: i32, good: i32) {
        let row = u32::try_from(row).expect("cargo row count");
        self.rows.insert((holder, good), row);
        self.by_holder.entry(holder).or_default().push(row);
    }

    /// Mirrors `swap_remove(row)` on the columns: `moved` is the key of the last row
    /// when that row fills the hole.
    pub(super) fn swap_remove(
        &mut self,
        row: usize,
        removed: (i32, i32),
        moved: Option<(i32, i32)>,
    ) {
        let row = row as u32;
        self.rows.remove(&removed);
        let list = self.by_holder.get_mut(&removed.0).expect("indexed holder");
        let at = list.binary_search(&row).expect("indexed row");
        list.remove(at);
        let Some(moved) = moved else {
            return;
        };
        *self.rows.get_mut(&moved).expect("indexed last row") = row;
        let list = self.by_holder.get_mut(&moved.0).expect("indexed holder");
        list.pop();
        let at = list.binary_search(&row).expect_err("hole is free");
        list.insert(at, row);
    }

    /// Whether this index equals one built from scratch over the columns.
    #[cfg(any(test, feature = "testing"))]
    pub(super) fn matches(&self, holders: &[i32], goods: &[i32]) -> bool {
        let mut fresh = Self::default();
        fresh.rebuild(holders, goods);
        let listed: usize = self.by_holder.values().map(Vec::len).sum();
        self.rows == fresh.rows
            && listed == holders.len()
            && holders
                .iter()
                .all(|&holder| self.rows_of(holder) == fresh.rows_of(holder))
    }
}

// These maps are derived from the indexed physical rows.
const _: fn(&CargoIndex) = |CargoIndex {
                                rows: _,
                                by_holder: _,
                            }| {};

#[cfg(test)]
mod tests {
    use super::super::CargoTable;
    use crate::world::Component;
    use fes_core::io::{DotNetReader, DotNetWriter};

    fn rows(cargo: &CargoTable) -> Vec<(i32, i32, i32)> {
        (0..cargo.count())
            .map(|r| (cargo.holders()[r], cargo.goods()[r], cargo.quantities()[r]))
            .collect()
    }

    fn sample() -> CargoTable {
        let mut cargo = CargoTable::default();
        for (holder, good, units) in [(5, 2, 10), (7, 1, 20), (5, 0, 30), (9, 3, 40), (5, 3, 50)] {
            cargo.change(holder, good, units);
        }
        cargo.check_index();
        cargo
    }

    #[test]
    fn index_follows_swap_back_removal() {
        let mut cargo = sample();
        cargo.change(7, 1, -20);
        cargo.check_index();
        assert_eq!(
            rows(&cargo),
            [(5, 2, 10), (5, 3, 50), (5, 0, 30), (9, 3, 40)]
        );
        assert_eq!(cargo.quantity_of(7, 1), 0);
        assert_eq!(cargo.quantity_of(5, 3), 50);
        assert_eq!(cargo.collect(5), [(0, 30), (2, 10), (3, 50)]);
        cargo.change(5, 2, -10);
        cargo.check_index();
        assert_eq!(rows(&cargo), [(9, 3, 40), (5, 3, 50), (5, 0, 30)]);
        assert_eq!(cargo.collect(9), [(3, 40)]);
        assert_eq!(cargo.collect(5), [(0, 30), (3, 50)]);
    }

    #[test]
    fn index_follows_last_row_removal_and_reuse() {
        let mut cargo = sample();
        cargo.change(5, 3, -50);
        cargo.check_index();
        assert_eq!(cargo.count(), 4);
        assert_eq!(cargo.quantity_of(5, 3), 0);
        assert_eq!(cargo.quantity_of(9, 3), 40);
        cargo.change(5, 3, 6);
        cargo.check_index();
        assert_eq!(rows(&cargo)[4], (5, 3, 6));
        for (holder, good, units) in rows(&cargo) {
            cargo.change(holder, good, -units);
            cargo.check_index();
        }
        assert_eq!(cargo.count(), 0);
        assert!(cargo.collect(5).is_empty());
    }

    #[test]
    fn index_separates_goods_of_one_holder() {
        let cargo = sample();
        assert_eq!(cargo.quantity_of(5, 2), 10);
        assert_eq!(cargo.quantity_of(5, 0), 30);
        assert_eq!(cargo.quantity_of(5, 3), 50);
        assert_eq!(cargo.quantity_of(5, 1), 0);
        assert_eq!(cargo.quantity_of(9, 2), 0);
        assert_eq!(cargo.collect(5), [(0, 30), (2, 10), (3, 50)]);
        assert_eq!(cargo.load_of(5, &[1, 1, 1, 2], &[3, 0, 1, 1]), (140, 150));
        assert_eq!(cargo.collect_holders(), [5, 7, 9]);
    }

    #[test]
    fn read_rebuilds_index_and_write_ignores_it() {
        let mut cargo = sample();
        cargo.change(7, 1, -20);
        let mut w = DotNetWriter::new(Vec::new());
        cargo.write(&mut w);
        let bytes = w.into_inner();
        let mut loaded = sample();
        loaded.change(9, 9, 1);
        loaded
            .read(&mut DotNetReader::new(&bytes), cargo.version())
            .unwrap();
        loaded.check_index();
        assert_eq!(loaded, cargo);
        assert_eq!(rows(&loaded), rows(&cargo));
        assert_eq!(loaded.quantity_of(9, 9), 0);
        assert_eq!(loaded.quantity_of(5, 3), 50);
        let mut again = DotNetWriter::new(Vec::new());
        loaded.write(&mut again);
        assert_eq!(again.into_inner(), bytes);
    }

    #[test]
    fn clear_and_detached_rows_keep_index_current() {
        let mut cargo = sample();
        cargo.clear(5);
        cargo.check_index();
        assert_eq!(rows(&cargo), [(9, 3, 40), (7, 1, 20)]);
        assert!(cargo.collect(5).is_empty());
        let (mut holder, mut good, mut quantity) = cargo.take_rows();
        cargo.check_index();
        assert_eq!(cargo.quantity_of(9, 3), 0);
        holder.swap_remove(0);
        good.swap_remove(0);
        quantity.swap_remove(0);
        holder.push(4);
        good.push(2);
        quantity.push(8);
        cargo.restore_rows(holder, good, quantity);
        cargo.check_index();
        assert_eq!(rows(&cargo), [(7, 1, 20), (4, 2, 8)]);
        assert_eq!(cargo.quantity_of(4, 2), 8);
        assert_eq!(cargo.quantity_of(9, 3), 0);
    }
}
