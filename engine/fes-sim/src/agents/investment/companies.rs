use super::{
    family_at_node, founding_cost, is_founded, keeps_out, GroupTable, Investor, Project, Scope,
    KIND_PRIVATE_ENTERPRISE,
};
use crate::agents::companies::{
    founding::{stake_company, Founder},
    Companies, CompanyFounded,
};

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

    pub(super) fn invest_companies(&mut self, node: i32, companies: &[i32], mut left: i32) -> i32 {
        for &group in companies {
            while left > 0 && self.invest_for(group, node, Scope::Town) {
                left -= 1;
            }
        }
        left
    }

    pub(super) fn found_companies(&mut self, node: i32) -> bool {
        let mut founders = self.founders.at(self.world, self.services, node);
        founders.truncate(self.db.config.company.members_max as usize);
        let total: i64 = founders.iter().map(|f| f.spare).sum();
        let Some(mut project) = self.best_new(node, total) else {
            return false;
        };
        // The largest purse rules out all smaller ones. Use the shortest prefix that can pay.
        let mut cash = 0;
        for (i, f) in founders.iter().take(founders.len() - 1).enumerate() {
            cash += f.spare;
            if let Some(smaller) = self.best_new(node, cash) {
                project = smaller;
                founders.truncate(i + 1);
                break;
            }
        }
        self.carry_out(node, &project, &founders).is_some()
    }

    fn best_new(&self, node: i32, mut cash: i64) -> Option<Project> {
        if cash <= 0 {
            return None;
        }
        if family_at_node(self.world, node) < 0 {
            cash -= self.db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
        }
        let mut best = Project {
            facility: -1,
            def: -1,
            ..Project::default()
        };
        self.weigh_new_facilities(node, -1, cash, self.node_full(node), &mut best);
        (best.def >= 0).then_some(best)
    }

    fn carry_out(&mut self, node: i32, project: &Project, founders: &[Founder]) -> Option<i32> {
        let (cost, _) = founding_cost(
            self.world,
            (self.db, self.services),
            &project.founding(node, -1, self.turn),
        )?;
        if cost > founders.iter().map(|f| f.spare).sum::<i64>() {
            return None;
        }
        let group = stake_company(self.world, node, cost, founders, false);
        let facility = self
            .found(node, group, project)
            .expect("the company holds the full price of the workshop");
        self.sys.list_new_groups(self.world.get::<GroupTable>());
        let company = self
            .world
            .get::<Companies>()
            .get(group)
            .expect("a new company");
        self.events.publish(CompanyFounded {
            company: group,
            kind: company.kind,
            node,
            facility: facility as i32,
            owners: company
                .members
                .iter()
                .map(|m| (m.holder, m.stake))
                .collect(),
        });
        Some(group)
    }
}

#[cfg(test)]
#[test]
fn a_private_mine_rechecks_its_first_fee_before_taking_stakes() {
    use super::{cap_tests::with_investor, right_tests::MineSite};
    use crate::stats::Account;
    let mut site = MineSite::new();
    let (node, price) = (site.node, site.building() + site.fee());
    let family = site.investor(price);
    let founders = [Founder {
        purse: Account::Group(family),
        spare: price,
    }];
    let project =
        with_investor(&mut site.sim, &site.db, |i| i.best_new(node, price)).expect("the mine");
    assert_eq!(project.def, site.def);
    let rows = site.sim.world().get::<GroupTable>().count();
    let records = site.sim.world().journal.records().len();
    let fee = site.db.config.mining_right_fee_permille;
    site.configure(|c| c.mining_right_fee_permille = fee + 1);
    let open = |s: &mut MineSite| {
        with_investor(&mut s.sim, &s.db, |i| {
            i.carry_out(node, &project, &founders)
        })
    };
    assert!(open(&mut site).is_none());
    assert_eq!(site.sim.world().get::<GroupTable>().count(), rows);
    assert_eq!(site.sim.world().journal.records().len(), records);
    site.configure(|c| c.mining_right_fee_permille = fee);
    let (company, paid) = site.paid_by(open);
    assert_eq!(company, Some(rows as i32));
    assert_eq!(paid, site.fee());
    let mine = *site.mines().last().unwrap();
    site.assert_digs_from(mine, site.sim.turn() + 1);
}
