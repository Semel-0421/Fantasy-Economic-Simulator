//! Rows on each employer group's payroll, fixed for one payment pass.
use super::payroll_employer;
use crate::agents::AgentTable;
use crate::world::WorldState;
use std::collections::BTreeMap;

/// A payment pass moves only cash, so employment, ownership and group kinds stay as built.
pub(crate) struct EmployerRows(BTreeMap<i32, Vec<i32>>);

impl EmployerRows {
    pub(crate) fn build(world: &WorldState) -> Self {
        let mut rows = BTreeMap::<i32, Vec<i32>>::new();
        let count = world.try_get::<AgentTable>().map_or(0, AgentTable::count);
        for row in 0..count as i32 {
            if let Some(group) = payroll_employer(world, row) {
                rows.entry(group).or_default().push(row);
            }
        }
        Self(rows)
    }

    /// The group's payroll rows in ascending row order.
    pub(crate) fn of<'a>(&'a self, world: &WorldState, group: i32) -> &'a [i32] {
        let rows = self.0.get(&group).map_or(&[][..], Vec::as_slice);
        #[cfg(feature = "testing")]
        assert!(
            Self::scan(world, group).eq(rows.iter().copied()),
            "stale payroll rows of group {group}"
        );
        #[cfg(not(feature = "testing"))]
        let _ = world;
        rows
    }

    #[cfg(feature = "testing")]
    fn scan(world: &WorldState, group: i32) -> impl Iterator<Item = i32> + '_ {
        (0..world.get::<AgentTable>().count() as i32)
            .filter(move |&row| payroll_employer(world, row) == Some(group))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rig;
    use super::super::{fund_group_cash, fund_group_cash_from};
    use super::*;
    use crate::agents::groups::{KIND_COMPANY, KIND_TRADING_COMPANY};
    use crate::agents::intermediation::Employment;
    use crate::agents::{ContractTable, GroupTable};
    use crate::world::node_currency;

    fn hire(world: &mut WorldState, row: i32, employer: i32) {
        let employment = Employment {
            employer,
            pre_hire_group: None,
        };
        let state = &mut world.get_mut::<ContractTable>().intermediation;
        state.employment.insert(row, employment);
    }

    fn mixed() -> (WorldState, crate::world::NodeTable, i32) {
        let (mut world, nodes, home) = rig(KIND_TRADING_COMPANY, 1, &[2, 3, 5, 7, 11]);
        let facility = world
            .get_mut::<GroupTable>()
            .add(KIND_COMPANY, home, -1, 0, false);
        hire(&mut world, 1, facility);
        hire(&mut world, 3, facility);
        let currency = node_currency(&nodes, home);
        (world, nodes, currency)
    }

    #[test]
    fn rows_follow_employment_first_and_keep_row_order() {
        let (world, ..) = mixed();
        let rows = EmployerRows::build(&world);
        assert_eq!(rows.of(&world, 0), [0, 2, 4]);
        assert_eq!(rows.of(&world, 1), [1, 3]);
        assert!(rows.of(&world, 2).is_empty());
    }

    #[test]
    fn indexed_funding_posts_the_same_transfers_as_the_full_scan() {
        for due in [0, 1, 4, 9, 30] {
            let (mut scanned, nodes, currency) = mixed();
            let (mut indexed, ..) = mixed();
            let rows = EmployerRows::build(&indexed);
            let want = fund_group_cash(&mut scanned, &nodes, 0, currency, due);
            let args = (0, currency, due);
            let got = fund_group_cash_from(&mut indexed, &nodes, Some(&rows), args);
            assert_eq!(got, want);
            assert_eq!(indexed.journal.records(), scanned.journal.records());
            let cash = |world: &WorldState| world.get::<AgentTable>().cash.clone();
            assert_eq!(cash(&indexed), cash(&scanned));
        }
    }

    #[test]
    #[should_panic(expected = "stale payroll rows")]
    fn a_hiring_change_after_the_build_is_caught() {
        let (mut world, ..) = mixed();
        let rows = EmployerRows::build(&world);
        hire(&mut world, 0, 1);
        rows.of(&world, 0);
    }
}
