use super::{is_founded, keeps_out, GroupTable, Investor, Scope};

impl Investor<'_> {
    /// Snapshot in group order before this town can found any more companies.
    pub(super) fn companies_at(&mut self, node: i32) -> Vec<i32> {
        self.sys.list_new_groups(self.world.get::<GroupTable>());
        self.sys.groups_at[node as usize]
            .iter()
            .copied()
            .filter(|&g| is_founded(self.world, g) && !keeps_out(self.world, g))
            .collect()
    }

    pub(super) fn invest_companies(&mut self, node: i32, companies: &[i32], mut left: i32) {
        for &group in companies {
            while left > 0 && self.invest_for(group, node, Scope::Town) {
                left -= 1;
            }
        }
    }
}
