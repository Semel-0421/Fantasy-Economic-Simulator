//! What a state gives for research: it opens the trunk of the tree and the trades nobody cares
//! for, and takes no right from an owner who is at work (era change R7).
use super::{price_of, Giver, Research};
use crate::agents::columns::{read_len, Elem};
use crate::agents::money_ledger::state_excess;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::Services;
use crate::economy::metals_math::permille_of;
use crate::economy::HouseholdState;
use crate::stats::macro_accounts::record::{PublicWageMarks, PublicWageSource};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::config::ResearchRules;
use fes_data::database::GameDatabase;
use fes_data::research::TechId;
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// The node of a state that gives for none.
const NONE: i32 = -1;

/// By nation: the node its state gives for until the next new year.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateResearch {
    pub aim: Vec<Option<TechId>>,
}

impl StateResearch {
    pub(super) fn at_start(nations: i32) -> Self {
        Self {
            aim: vec![None; nations as usize],
        }
    }

    /// The choice of every state at a new year.
    pub(super) fn choose(world: &mut WorldState, db: &GameDatabase) {
        let nations = 0..world.get::<Research>().tree.nations();
        let aims = nations.map(|nation| Self::pick(world, db, nation));
        world.get_mut::<Research>().state.aim = aims.collect();
    }

    /// Of the open nodes on which no owner is at work the one for which most others wait; if
    /// owners are at work on all, the one nearest to its end.
    fn pick(world: &WorldState, db: &GameDatabase, nation: i32) -> Option<TechId> {
        let research = world.get::<Research>();
        let tree = &research.tree;
        let techs = 0..db.techs().len() as TechId;
        let missing = |tech| tree.missing(db, nation, tech);
        let open = techs.filter(|&tech| tree.open(db, nation, tech) && missing(tech) > 0);
        let open: Vec<TechId> = open.collect();
        let at_work = research.houses.at_work(world, nation);
        let taken: BTreeSet<TechId> = at_work.map(|(tech, _)| tech).collect();
        let free = open.iter().copied().filter(|tech| !taken.contains(tech));
        let waiting = |&tech: &TechId| (tree.waiting(db, nation, tech), Reverse(tech));
        let nearest = || {
            open.iter()
                .copied()
                .min_by_key(|&tech| (missing(tech), tech))
        };
        free.max_by_key(waiting).or_else(nearest)
    }

    /// The week of every state: scholars in its capital work for a part of what its wallet holds
    /// above its target.
    pub(super) fn work(world: &mut WorldState, services: &Services) {
        let aims = world.get::<Research>().state.aim.clone();
        for (nation, aim) in (0..).zip(aims) {
            if let Some(tech) = aim {
                Self::work_on(world, services, nation, tech);
            }
        }
    }

    fn work_on(world: &mut WorldState, services: &Services, nation: i32, tech: TechId) {
        let (config, banks) = (&services.database.config, services.get::<NodeBanks>());
        let capital = Account::Households(banks.nation_node(services.get(), nation));
        let is_empty = {
            let people = &world.get::<HouseholdState>().population;
            people[capital.node(world) as usize] <= 0
        };
        if is_empty || world.get::<Research>().tree.finished(nation, tech) {
            return;
        }
        let excess = state_excess(world, services.get(), banks, config, nation);
        let points = state_points(excess, &config.research);
        let points = points.min(below_the_owners(world, nation, tech));
        if points > 0 {
            let pay = price_of(&config.research, points);
            let treasury = Account::BankReserve(nation);
            let paid = PublicWageMarks::pay(world, PublicWageSource::Excess, |world| {
                transfer(world, treasury, capital, pay, TransferKind::Wage)
            });
            let tree = &mut world.get_mut::<Research>().tree;
            tree.give(nation, tech, Giver::State, points);
            world.note_era(crate::agents::eras::EraPosting::Research {
                nation,
                giver: Giver::State,
                aim: super::Aim::Node(tech),
                paid,
            });
        }
    }

    pub(super) fn is_sound(&self, techs: usize) -> bool {
        let mut aims = self.aim.iter().flatten();
        aims.all(|&tech| usize::from(tech) < techs)
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        (self.aim.len() as i32).put(w);
        for aim in &self.aim {
            aim.map_or(NONE, i32::from).put(w);
        }
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        read_len(r, self.aim.len())?;
        for aim in &mut self.aim {
            *aim = match i32::get(r)? {
                NONE => None,
                tech => Some(TechId::try_from(tech).map_err(|_| IoError::InvalidLength)?),
            };
        }
        Ok(())
    }
}

/// The whole points a state pays for in a week with so many coins above its target.
fn state_points(excess: i64, rules: &ResearchRules) -> i64 {
    let a_week = permille_of(excess.max(0), rules.state_share_permille) / i64::from(WEEKS_PER_YEAR);
    let most = i128::from(rules.state_houses) * i128::from(rules.pay_a_week);
    let coins = i128::from(a_week).min(most);
    (coins * i128::from(rules.points_a_week) / i128::from(rules.pay_a_week)) as i64
}

/// The points for which a state stays below the largest giver among the owners at work on its node.
fn below_the_owners(world: &WorldState, nation: i32, tech: TechId) -> i64 {
    let research = world.get::<Research>();
    let givers = &research.tree.bar(nation, tech).givers;
    let given = |giver| givers.get(&giver).copied().unwrap_or(0);
    let at_work = research.houses.at_work(world, nation);
    let rivals = at_work.filter(|&(aim, _)| aim == tech);
    let largest = rivals.map(|(_, owner)| given(Giver::Group(owner))).max();
    largest.map_or(i64::MAX, |largest| {
        research
            .tree
            .within(tech, largest - 1 - given(Giver::State))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_pays_for_whole_points_and_three_houses() {
        let points = |excess| state_points(excess, &ResearchRules::default());
        assert_eq!(points(5_200_000), 50);
        assert_eq!(points(5_250_000), 50);
        assert_eq!([31_200_000, i64::MAX].map(points), [300; 2]);
        assert_eq!([103_999, 0, -5_200_000].map(points), [0; 3]);
        let none = ResearchRules {
            points_a_week: 0,
            ..ResearchRules::default()
        };
        assert_eq!(state_points(i64::MAX, &none), 0);
    }
}
