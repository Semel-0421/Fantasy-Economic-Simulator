use super::{
    family_at_node, founding_cost, is_founded, keeps_out, GroupTable, Investor, Project, Scope,
    KIND_PRIVATE_ENTERPRISE,
};
use crate::agents::bond_desk::{allotment, raise};
use crate::agents::companies::shares::{joint, Subscription};
use crate::agents::companies::{
    founding::{market_budget, plan_offer, stake_company, stock_company, Founder},
    Companies, CompanyFounded,
};
use crate::agents::share_capital::Desk;

use crate::stats::Account;
use crate::world::NodeBanks;
enum Source {
    Local,
    Guild,
    Market(i32),
}

impl Investor<'_> {
    /// Preview the actual bond allocation before counting the same funds as share buyers.
    pub(super) fn project_funds(
        &self,
        group: i32,
        nation: i32,
        limit: i64,
    ) -> (i64, Option<Subscription>) {
        if !joint(self.world, group) {
            return (limit, None);
        }
        let parts = allotment(
            self.world,
            self.offers,
            &self.db.config,
            (group, nation),
            (Account::Group(group), limit),
            false,
        );
        let debt = parts.iter().map(|p| p.1).sum();
        (
            debt,
            Subscription::quote(self.world, self.services.into(), group, &parts),
        )
    }

    pub(super) fn fund_project(
        &mut self,
        group: i32,
        nation: i32,
        credit: i64,
        need: i64,
        quote: (i64, Option<Subscription>),
    ) -> bool {
        let want = need.min(credit);
        let (available, issue) = if want < credit && joint(self.world, group) {
            self.project_funds(group, nation, want)
        } else {
            quote
        };
        if need - available > issue.as_ref().map_or(0, |i| i.room) {
            return false;
        }
        let mut gap = need;
        if want > 0 {
            let raised = raise(
                self.world,
                self.offers,
                &self.db.config,
                self.turn,
                group,
                nation,
                (Account::Group(group), want),
            );
            self.sys.rooms.add_debt(group as usize, raised);
            self.raised += raised;
            gap -= raised;
        }
        if gap <= 0 {
            return true;
        }
        let Some(issue) = issue else {
            return false;
        };
        let mut desk = Desk {
            world: self.world,
            events: self.events,
            r: self.services.into(),
            offers: self.offers,
            turn: self.turn,
        };
        issue.issue_for(&mut desk, group, gap);
        true
    }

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
        let local = [(None, founders)];
        if self.found_from(node, &local, 1) {
            return true;
        }
        let region = crate::agents::regional_guilds::guild_region(self.nodes, node);
        let groups = self.world.get::<GroupTable>();
        let mut guilds = Vec::new();
        for &guild in &self.sys.groups_at[region as usize] {
            let families = self.founders.in_guild(self.world, self.services, guild);
            if families.len() >= 2 {
                guilds.push((Some(groups.category[guild as usize]), families));
            }
        }
        if self.found_from(node, &guilds, 2) {
            return true;
        }
        let founders = &local[0].1;
        let nation = self.services.get::<NodeBanks>().nation_of(self.nodes, node);
        if nation < 0 || founders.is_empty() {
            return false;
        }
        let budget = market_budget(self.world, self.services, founders, nation);
        let Some((project, _)) = self.best_new(node, std::iter::once((None, budget))) else {
            return false;
        };
        self.carry_out(node, &project, founders, Source::Market(nation))
            .is_some()
    }

    /// First rule out every trade at its largest budget, then try the fewest members.
    fn found_from(
        &mut self,
        node: i32,
        offers: &[(Option<i32>, Vec<Founder>)],
        least: usize,
    ) -> bool {
        let most = offers.iter().map(|(_, pool)| pool.len()).max().unwrap_or(0);
        if most < least {
            return false;
        }
        let choose = |n: usize| {
            self.best_new(
                node,
                offers
                    .iter()
                    .map(|(trade, pool)| (*trade, pool.iter().take(n).map(|f| f.spare).sum())),
            )
        };
        let Some(mut best) = choose(most) else {
            return false;
        };
        let mut count = most;
        for n in least..most {
            if let Some(smaller) = choose(n) {
                best = smaller;
                count = n;
                break;
            }
        }
        let (project, index) = best;
        let (trade, pool) = &offers[index];
        self.carry_out(
            node,
            &project,
            &pool[..count.min(pool.len())],
            if trade.is_some() {
                Source::Guild
            } else {
                Source::Local
            },
        )
        .is_some()
    }

    fn best_new(
        &self,
        node: i32,
        budgets: impl Iterator<Item = (Option<i32>, i64)>,
    ) -> Option<(Project, usize)> {
        let mut best = Project {
            facility: -1,
            def: -1,
            ..Project::default()
        };
        let mut winner = 0;
        let full = self.node_full(node);
        let reserve = if family_at_node(self.world, node) < 0 {
            self.db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
        } else {
            0
        };
        for (i, (trade, cash)) in budgets.enumerate() {
            if cash <= reserve {
                continue;
            }
            let before = best.def;
            self.weigh_new_facilities(node, -1, cash - reserve, full, trade, &mut best);
            if best.def != before {
                winner = i;
            }
        }
        (best.def >= 0).then_some((best, winner))
    }

    fn carry_out(
        &mut self,
        node: i32,
        project: &Project,
        founders: &[Founder],
        source: Source,
    ) -> Option<i32> {
        let (cost, _) = founding_cost(
            self.world,
            (self.db, self.services),
            &project.founding(node, -1, self.turn),
        )?;
        let (group, owners) = if let Source::Market(nation) = source {
            let offer = plan_offer(self.world, self.services, cost, founders, nation)?;
            let mut owners = Vec::new();
            let subscribers = founders
                .iter()
                .zip(&offer.founders)
                .filter(|(_, n)| **n > 0);
            for (founder, &n) in subscribers {
                self.founders.joined(std::slice::from_ref(founder));
                owners.push((founder.purse, n));
            }
            owners.extend(
                offer
                    .funds
                    .iter()
                    .map(|&(bank, n)| (Account::BankFund(bank), n)),
            );
            (stock_company(self.world, node, founders, offer), owners)
        } else {
            if cost > founders.iter().map(|f| f.spare).sum::<i64>() {
                return None;
            }
            let group = stake_company(
                self.world,
                node,
                cost,
                founders,
                matches!(source, Source::Guild),
            );
            self.founders.joined(founders);
            let company = self
                .world
                .get::<Companies>()
                .get(group)
                .expect("new partnership");
            let owners = company
                .members
                .iter()
                .map(|m| (m.holder, m.stake))
                .collect();
            (group, owners)
        };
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
            owners,
        });
        Some(group)
    }
}

#[cfg(test)]
#[test]
fn a_private_mine_rechecks_its_first_fee_before_taking_stakes() {
    use super::{cap_tests::with_investor, right_tests::MineSite};
    let mut site = MineSite::new();
    let (node, price) = (site.node, site.building() + site.fee());
    let family = site.investor(price);
    let founders = [Founder {
        purse: Account::Group(family),
        spare: price,
    }];
    let project = with_investor(&mut site.sim, &site.db, |i| {
        i.best_new(node, std::iter::once((None, price)))
    })
    .expect("the mine")
    .0;
    assert_eq!(project.def, site.def);
    let rows = site.sim.world().get::<GroupTable>().count();
    let records = site.sim.world().journal.records().len();
    let fee = site.db.config.mining_right_fee_permille;
    site.configure(|c| c.mining_right_fee_permille = fee + 1);
    let open = |s: &mut MineSite| {
        with_investor(&mut s.sim, &s.db, |i| {
            i.carry_out(node, &project, &founders, Source::Local)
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
