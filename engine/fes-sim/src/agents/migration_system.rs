//! `agents.migration` (C# `MigrationSystem`, `Agents/Migration.cs`, DEC-079): once a year free
//! people move from villages to towns on the expected wage gap (Harris-Todaro), bound people run
//! away at a small rate, and nations whose towns stay short of workers enact emancipation.
use super::facilities::FacilityTable;
use super::labor::LaborState;
use super::migration::MigrationState;
use super::nobles::NobleState;
use super::purses::PurseState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::{HouseholdCash, HouseholdState};
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::aggregate::Scope;
use crate::stats::office::Period;
use crate::stats::visibility::{can_receive_scope, EconomicActor};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::{Fx, WorldLevel};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// C# `FinanceOrder.Migration`.
pub const ORDER: i32 = sim_order::LATE + 17;

/// A nation enacted emancipation (C# `EmancipationEnacted`); `nation` is its node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EmancipationEnacted {
    pub nation: i32,
    pub year: i32,
}

/// People moved from a village to a town (C# `PeopleMigrated`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PeopleMigrated {
    pub from: i32,
    pub to: i32,
    pub people: i64,
}

/// `agents.migration`. `jobs` is scratch, rebuilt each run.
#[derive(Default)]
pub struct MigrationSystem {
    jobs: Vec<i64>,
}

impl System for MigrationSystem {
    fn id(&self) -> &'static str {
        "agents.migration"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let config = &ctx.services.database.config;
        if !ctx.clock().is_new_year() || ctx.turn() == 0 || config.migration_max_share.raw() <= 0 {
            return Ok(());
        }
        let nodes = ctx.services.get::<NodeTable>();
        self.jobs.clear();
        self.jobs.resize(nodes.count(), 0);
        let facilities = ctx.world.get::<FacilityTable>();
        for f in 0..facilities.count() {
            let jobs = facilities.level[f].wrapping_mul(config.migration_jobs_per_facility_level);
            self.jobs[facilities.node[f] as usize] += i64::from(jobs);
        }
        let (turn, year) = (ctx.turn(), ctx.clock().year());
        let home_rates = published_home_rates(ctx);
        let mut m = Migrator {
            home_rates: &home_rates,
            world: &mut ctx.world,
            events: &mut ctx.events,
            config,
            nodes,
            banks: ctx.services.get::<NodeBanks>(),
            jobs: &self.jobs,
            turn,
            year,
        };
        for n in 0..m.banks.nation_count(nodes) {
            m.emancipate(n as usize);
            m.migrate(n as usize);
        }
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};

        vec![LiveValue::new(
            "MigrationSystem.jobs",
            Written::YearOpening,
            self.jobs.clone(),
        )]
    }
}

// Each village uses only its own region's last released quarter for every destination.
fn published_home_rates(ctx: &SimContext) -> BTreeMap<Scope, Fx> {
    let lag = ctx.services.database.config.statistics_publish_lag_weeks;
    let observation = ctx.world.regional_evidence.quarters.iter().rev().find(|p| {
        p.complete()
            && Period::Quarter(p.year, p.quarter)
                .published(&ctx.world.stats_history, ctx.turn(), lag)
                .is_some()
    });
    observation
        .into_iter()
        .flat_map(|p| &p.by_scope)
        .filter_map(|(&scope, totals)| {
            if !matches!(scope, Scope::Region(_)) {
                return None;
            }
            let rate = i64::try_from(totals.employment_bps()?).ok()?;
            Some((scope, Fx::from_ratio(rate, 10_000)))
        })
        .collect()
}

struct Migrator<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    config: &'a SimulationConfig,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    jobs: &'a [i64],
    home_rates: &'a BTreeMap<Scope, Fx>,
    turn: i32,
    year: i32,
}

impl Migrator<'_> {
    fn nation_nodes(&self, nation: usize) -> Vec<i32> {
        self.world.get::<PurseState>().nation_nodes[nation].clone()
    }

    fn emancipate(&mut self, nation: usize) {
        let enacted = self.world.get::<MigrationState>().enacted_year[nation];
        if enacted < 0 {
            self.try_enact(nation);
            return;
        }
        let freed_from = enacted + self.config.migration_emancipation_lead_years;
        if self.year < freed_from {
            return;
        }
        for node in self.nation_nodes(nation) {
            if self.is_town(node) {
                continue;
            }
            let n = node as usize;
            let state = self.world.get_mut::<MigrationState>();
            state.free_share[n] =
                Fx::ONE_RAW.min(state.free_share[n] + self.config.migration_freed_per_year.raw());
            if self.year >= freed_from + self.config.migration_redemption_years {
                continue;
            }
            let cash = self.world.get::<HouseholdCash>();
            let paid = self
                .config
                .migration_redemption_share
                .mul_int(cash.year_income(n).max(0))
                .min(cash.cash[n].max(0));
            transfer(
                self.world,
                Account::Households(node),
                Account::Noble(node),
                paid,
                TransferKind::Transfer,
            );
        }
    }

    fn try_enact(&mut self, nation: usize) {
        let (mut jobs, mut people, mut bound) = (0i64, 0i64, 0i64);
        let population = &self.world.get::<HouseholdState>().population;
        for &node in &self.world.get::<PurseState>().nation_nodes[nation] {
            let p = population[node as usize];
            if self.is_town(node) {
                jobs += self.jobs[node as usize];
                people += p;
            } else {
                bound += p - self.free(node, p);
            }
        }
        if self.turn < self.config.migration_emancipation_earliest_years * WEEKS_PER_YEAR {
            return;
        }
        if bound <= 0
            || jobs <= 0
            || jobs - people < self.config.migration_vacancy_share.mul_int(jobs)
        {
            return;
        }
        self.world.get_mut::<MigrationState>().enacted_year[nation] = self.year;
        self.events.publish(EmancipationEnacted {
            nation: self.banks.nation_node(self.nodes, nation as i32),
            year: self.year,
        });
    }

    fn migrate(&mut self, nation: usize) {
        let nodes = self.nation_nodes(nation);
        let rate = self.world.get::<LaborState>().rate(nation);
        for &village in &nodes {
            let people = self.world.get::<HouseholdState>().population[village as usize];
            if self.is_town(village) || people <= 0 {
                continue;
            }
            let home = if self.nodes.absorbed() {
                self.nodes.core[village as usize]
            } else {
                village
            };
            let region = Scope::Region(self.nodes.ancestor_at(home, WorldLevel::Region));
            let known = self.home_rates.get(&region).filter(|_| {
                can_receive_scope(
                    self.world,
                    self.nodes,
                    EconomicActor::Household(village),
                    region,
                )
            });
            self.move_from(village, &nodes, known.copied().unwrap_or(rate));
        }
    }

    fn move_from(&mut self, village: i32, nodes: &[i32], rate: Fx) {
        let v = village as usize;
        let people = self.world.get::<HouseholdState>().population[v];
        let here = self.per_head(village);
        // Towns by expected gain; the best sets how many want to go, each takes its part.
        let (mut best, mut weights) = (0i64, 0i64);
        for &town in nodes {
            if !self.is_town(town) {
                continue;
            }
            let gain = self.expected(town, rate) - here;
            if gain <= 0 {
                continue;
            }
            best = best.max(gain);
            weights += self.weight(town, gain);
        }
        if best <= 0 || weights <= 0 {
            return;
        }
        let config = self.config;
        let free = self.free(village, people);
        let bound = people - free;
        let wish = Fx::from_ratio(best, best.max(here) + best)
            .mul_int(config.migration_max_share.mul_int(people) * 2);
        let free_moving = free.min(wish);
        let flee = if self.world.get::<NobleState>().contract_holds[v] {
            config.migration_flee_share
        } else {
            config.migration_flee_share
                * Fx::from_int(i64::from(config.migration_broken_contract_factor))
        };
        let moving = free_moving + flee.mul_int(bound);
        if moving <= 0 {
            return;
        }
        let held = self.world.get::<HouseholdCash>().cash[v].max(0);
        let cash_moving = held / people * moving + held % people * moving / people;
        self.send_to_towns(village, nodes, rate, moving, cash_moving, weights);
        self.world.get_mut::<HouseholdState>().population[v] = people - moving;
        let left_free = free - free_moving;
        self.world.get_mut::<MigrationState>().free_share[v] = if people - moving > 0 {
            Fx::from_ratio(left_free, people - moving).raw()
        } else {
            Fx::ONE_RAW
        };
    }

    fn send_to_towns(
        &mut self,
        village: i32,
        nodes: &[i32],
        rate: Fx,
        mut left_people: i64,
        mut left_cash: i64,
        mut left_weights: i64,
    ) {
        let here = self.per_head(village);
        for &town in nodes {
            if !self.is_town(town) {
                continue;
            }
            let gain = self.expected(town, rate) - here;
            if gain <= 0 {
                continue;
            }
            let weight = self.weight(town, gain);
            let to_people = left_people * weight / left_weights;
            let to_cash = left_cash * weight / left_weights;
            left_weights -= weight;
            left_people -= to_people;
            left_cash -= to_cash;
            let t = town as usize;
            self.world.get_mut::<HouseholdState>().population[t] += to_people;
            let paid = transfer(
                self.world,
                Account::Households(village),
                Account::Households(town),
                to_cash,
                TransferKind::Transfer,
            );
            let from_account = self.world.household_account_node(village) as usize;
            let to_account = self.world.household_account_node(town) as usize;
            let cash = self.world.get_mut::<HouseholdCash>();
            // Savings that move are no income, and no loss where they left.
            cash.saved_year[from_account] += paid;
            cash.saved_year[to_account] -= paid;
            if to_people > 0 {
                self.events.publish(PeopleMigrated {
                    from: village,
                    to: town,
                    people: to_people,
                });
            }
        }
    }

    fn is_town(&self, node: i32) -> bool {
        self.nodes.level_of(node) != WorldLevel::Village
    }

    fn free(&self, node: i32, people: i64) -> i64 {
        Fx::from_raw(self.world.get::<MigrationState>().free_share[node as usize]).mul_int(people)
    }

    fn per_head(&self, node: i32) -> i64 {
        let people = self.world.get::<HouseholdState>().population[node as usize];
        if people <= 0 {
            return 0;
        }
        let income = self.world.get::<HouseholdCash>().year_income(node as usize);
        Fx::from_ratio(income.max(0), people).raw()
    }

    /// The wage here times the chance of a job: the jobs per head, at most one, times the household's
    /// expected employment rate.
    fn expected(&self, town: i32, rate: Fx) -> i64 {
        let people = self.world.get::<HouseholdState>().population[town as usize].max(1);
        let chance = Fx::min(Fx::ONE, Fx::from_ratio(self.jobs[town as usize], people));
        (Fx::from_raw(self.per_head(town)) * chance * rate).raw()
    }

    /// Open jobs draw people; a full town still draws a little by its gain.
    fn weight(&self, town: i32, gain: i64) -> i64 {
        let open =
            self.jobs[town as usize] - self.world.get::<HouseholdState>().population[town as usize];
        (gain >> 6) * (1 + open.max(0) / 1000) + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_only_uses_released_regional_employment() {
        let mut sim = crate::stats::journal_tests::fixture();
        for _ in 0..14 {
            sim.step().unwrap();
        }
        assert!(published_home_rates(sim.context()).is_empty());
        sim.step().unwrap();
        let released = published_home_rates(sim.context());
        assert!(!released.is_empty());
        assert!(released
            .keys()
            .all(|scope| matches!(scope, Scope::Region(_))));
        let p = sim.world().regional_evidence.quarters.back().unwrap();
        for (scope, rate) in released {
            assert_eq!(
                rate,
                Fx::from_ratio(p.by_scope[&scope].employment_bps().unwrap() as i64, 10_000)
            );
        }
    }
}
