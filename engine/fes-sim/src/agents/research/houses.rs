//! Research houses and the projects in them (era change R4, R5).
use super::{read_count, Giver, Purse, Research, RoyaltyYear};
use crate::agents::columns::Elem;
use crate::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use crate::agents::plots::{plot_for, take_plot, Plot};
use crate::agents::private_banks::postal::nation_at;
use crate::agents::GroupTable;
use crate::clock::{SimClock, WEEKS_PER_YEAR};
use crate::context::Services;
use crate::economy::metals_math::permille_of;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::IndustryTier;
use fes_data::config::ResearchRules;
use fes_data::database::GameDatabase;
use fes_data::research::TechId;
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// A house costs to build and to keep what a workshop of this tier does.
const TIER: usize = IndustryTier::Tertiary as usize;

/// The years a project may be chosen for.
pub const TERMS: [u8; 4] = [1, 2, 4, 8];

/// What a house works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Aim {
    /// A node of the nation the house stands in.
    Node(TechId),
    /// The quality of its owner in a trade.
    Quality(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub aim: Aim,
    /// The term, chosen beforehand.
    pub years: u8,
    /// Only a paid week brings the end of the term nearer.
    pub paid_weeks: i32,
    /// The points of its paid weeks, before what those behind get on top.
    pub given: i64,
    /// The unpaid weeks in a row.
    pub unpaid: i32,
}

/// What a project carried to its end gives on top; none for a term nobody may choose.
pub fn extra_permille(rules: &ResearchRules, years: u8) -> Option<i64> {
    match years {
        1 => Some(rules.extra_1y_permille),
        2 => Some(rules.extra_2y_permille),
        4 => Some(rules.extra_4y_permille),
        8 => Some(rules.extra_8y_permille),
        _ => None,
    }
}

impl Project {
    pub fn new(aim: Aim, years: u8) -> Self {
        Self {
            aim,
            years,
            paid_weeks: 0,
            given: 0,
            unpaid: 0,
        }
    }

    fn is_over(&self) -> bool {
        self.paid_weeks >= i32::from(self.years) * WEEKS_PER_YEAR
    }

    /// A paid week of so many points; what it gives, with the extra in the last one.
    fn work(&mut self, rules: &ResearchRules, points: i64) -> i64 {
        self.paid_weeks += 1;
        self.given += points;
        self.unpaid = 0;
        if self.is_over() {
            let extra = extra_permille(rules, self.years).unwrap_or(0);
            points + permille_of(self.given, extra)
        } else {
            points
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct House {
    pub node: i32,
    pub level: i32,
    pub project: Option<Project>,
    /// The turn it was built or its last project ended.
    pub idle_since: i32,
}

impl House {
    pub fn upkeep_per_level(config: &SimulationConfig) -> i64 {
        config.facility_upkeep[TIER]
    }

    pub(crate) fn new(node: i32, turn: i32) -> Self {
        Self {
            node,
            level: 1,
            project: None,
            idle_since: turn,
        }
    }

    pub(crate) fn end_project(&mut self, turn: i32) {
        self.project = None;
        self.idle_since = turn;
    }

    /// The coins of another level, `None` at the last one.
    pub(crate) fn raise_cost(&self, config: &SimulationConfig) -> Option<i64> {
        let may_grow = self.level < config.facility_max_level;
        may_grow.then(|| config.facility_value[TIER] * i64::from(self.level))
    }

    /// The owner pays the upkeep as far as it can, then the project, a week whole or not at all.
    /// Returns the trade if this house reached the owner's limit.
    fn research_week(
        &mut self,
        world: &mut WorldState,
        db: &GameDatabase,
        owner: i32,
        turn: i32,
    ) -> Option<i32> {
        let home = super::at_home(world, owner);
        let research = world.get::<Research>();
        if let Some(Aim::Quality(trade)) = self.project.as_ref().map(|p| p.aim) {
            if !research.quality.can_learn(db, &research.tree, home, trade) {
                self.end_project(turn);
            }
        }
        let (aim, points) = self.week(world, &db.config, owner, turn)?;
        match aim {
            Aim::Node(tech) => {
                let nation = nation_at(world, self.node);
                world
                    .get_mut::<Research>()
                    .tree
                    .give(nation, tech, Giver::Group(owner), points);
                None
            }
            Aim::Quality(trade) => {
                let research = world.get_mut::<Research>();
                research
                    .quality
                    .learn(db, &research.tree, home, trade, points)
                    .then_some(trade)
            }
        }
    }

    /// Gives what was worked on and its points.
    fn week(
        &mut self,
        world: &mut WorldState,
        config: &SimulationConfig,
        owner: i32,
        turn: i32,
    ) -> Option<(Aim, i64)> {
        let (payer, scholars) = (Account::Group(owner), Account::Households(self.node));
        let (rules, level) = (&config.research, i64::from(self.level));
        let upkeep = Self::upkeep_per_level(config) * level;
        pay_scholars(world, owner, scholars, upkeep);
        let project = self.project.as_mut()?;
        let pay = rules.pay_a_week * level;
        if payer.spendable(world).unwrap_or(0) < pay {
            project.unpaid += 1;
            if project.unpaid >= rules.break_off_weeks {
                self.end_project(turn);
            }
            return None;
        }
        let paid = pay_scholars(world, owner, scholars, pay);
        if world.era_postings.is_some() {
            let nation = nation_at(world, self.node);
            world.note_era(crate::agents::eras::EraPosting::Research {
                nation,
                giver: Giver::Group(owner),
                aim: project.aim,
                paid,
            });
        }
        let work = (
            project.aim,
            project.work(rules, rules.points_a_week * level),
        );
        if project.is_over() {
            self.end_project(turn);
        }
        Some(work)
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        [self.node, self.level, self.idle_since].put(w);
        self.project.is_some().put(w);
        if let Some(project) = &self.project {
            let (kind, aim) = match project.aim {
                Aim::Node(tech) => (0u8, i32::from(tech)),
                Aim::Quality(trade) => (1, trade),
            };
            [kind, project.years].put(w);
            [aim, project.paid_weeks, project.unpaid].put(w);
            project.given.put(w);
        }
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let [node, level, idle_since] = <[i32; 3]>::get(r)?;
        let project = if bool::get(r)? {
            let [kind, years] = <[u8; 2]>::get(r)?;
            let [aim, paid_weeks, unpaid] = <[i32; 3]>::get(r)?;
            let aim = match (kind, TechId::try_from(aim)) {
                (0, Ok(tech)) => Aim::Node(tech),
                (1, _) => Aim::Quality(aim),
                _ => return Err(IoError::InvalidLength),
            };
            Some(Project {
                aim,
                years,
                paid_weeks,
                unpaid,
                given: i64::get(r)?,
            })
        } else {
            None
        };
        let house = Self {
            node,
            level,
            project,
            idle_since,
        };
        house
            .is_sound()
            .then_some(house)
            .ok_or(IoError::InvalidLength)
    }

    fn is_sound(&self) -> bool {
        let runs = |p: &Project| {
            matches!(p.years, 1 | 2 | 4 | 8)
                && !p.is_over()
                && p.paid_weeks.min(p.unpaid) >= 0
                && p.given >= 0
        };
        self.node >= 0 && self.level > 0 && self.project.as_ref().is_none_or(runs)
    }
}

/// `owner` pays for its research, which lowers what it is taxed for its rights.
fn pay_scholars(world: &mut WorldState, owner: i32, scholars: Account, coins: i64) -> i64 {
    let payer = Account::Group(owner);
    let paid = transfer(world, payer, scholars, coins, TransferKind::Wage);
    let year = world.get::<SimClock>().year();
    let books = &mut world.get_mut::<Research>().rights.books;
    books.book(year, Purse::Group(owner), RoyaltyYear::paid(paid));
    paid
}

/// By owner and number: 0 is its first house, 1 its second.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResearchHouses {
    pub rows: BTreeMap<(i32, u8), House>,
}

impl ResearchHouses {
    /// The houses of `group` by their number.
    pub(super) fn of(&self, group: i32) -> impl Iterator<Item = (u8, &House)> {
        let rows = self.rows.range((group, 0)..=(group, u8::MAX));
        rows.map(|(&(_, slot), house)| (slot, house))
    }

    /// The nodes owners work on in `nation`, each with its owner.
    pub(super) fn at_work<'a>(
        &'a self,
        world: &'a WorldState,
        nation: i32,
    ) -> impl Iterator<Item = (TechId, i32)> + 'a {
        let here = self.rows.iter();
        let here = here.filter(move |(_, house)| nation_at(world, house.node) == nation);
        here.filter_map(|(&(owner, _), house)| match house.project.as_ref()?.aim {
            Aim::Node(tech) => Some((tech, owner)),
            Aim::Quality(_) => None,
        })
    }

    /// The number of the next house of `group`, if it may have another.
    fn free_slot(&self, group: i32, rules: &ResearchRules) -> Option<u8> {
        let mut slots = (0..=u8::MAX).take(rules.houses_an_owner as usize);
        slots.find(|&slot| !self.rows.contains_key(&(group, slot)))
    }

    /// Runs `change` on every house with its owner, in order of owner, beside the rest of the world.
    fn each(world: &mut WorldState, mut change: impl FnMut(&mut WorldState, i32, &mut House)) {
        let mut houses = std::mem::take(&mut world.get_mut::<Research>().houses);
        for (&(owner, _), house) in &mut houses.rows {
            change(world, owner, house);
        }
        world.get_mut::<Research>().houses = houses;
    }

    /// An earlier house may already have brought its owner to the limit this week.
    pub(super) fn work(world: &mut WorldState, db: &GameDatabase, turn: i32) {
        let mut finished = Vec::new();
        Self::each(world, |world, owner, house| {
            if let Some(trade) = house.research_week(world, db, owner, turn) {
                finished.push((owner, trade));
            }
        });
        // Earlier houses may have contributed to the same limit this week.
        let rows = &mut world.get_mut::<Research>().houses.rows;
        for (owner, trade) in finished {
            let houses = rows.range_mut((owner, 0)..=(owner, u8::MAX));
            let goal = Some(Aim::Quality(trade));
            for (_, house) in houses.filter(|(_, h)| h.project.as_ref().map(|p| p.aim) == goal) {
                house.end_project(turn);
            }
        }
    }

    /// Ends every project on the node in `nation`.
    pub(super) fn end_projects(world: &mut WorldState, nation: i32, tech: TechId, turn: i32) {
        Self::each(world, |world, _, house| {
            let aim = house.project.as_ref().map(|project| project.aim);
            if aim == Some(Aim::Node(tech)) && nation_at(world, house.node) == nation {
                house.end_project(turn);
            }
        });
    }

    pub(super) fn close_where(
        world: &mut WorldState,
        close: impl Fn(&WorldState, i32, &House) -> bool,
    ) {
        let mut houses = std::mem::take(&mut world.get_mut::<Research>().houses);
        houses.rows.retain(|&(owner, _), house| {
            let closes = close(world, owner, house);
            if closes {
                crate::agents::plots::plot_closed(world, house.node, Account::Group(owner), -1);
            }
            !closes
        });
        world.get_mut::<Research>().houses = houses;
    }

    /// Every owner but the player gives up a house that stood idle for `idle_years`.
    pub(super) fn close_idle(world: &mut WorldState, rules: &ResearchRules, turn: i32) {
        let rest = rules.idle_years * WEEKS_PER_YEAR;
        Self::close_where(world, |w, owner, house| {
            w.get::<GroupTable>().is_player[owner as usize] == 0
                && house.project.is_none()
                && turn - house.idle_since >= rest
        });
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        (self.rows.len() as i32).put(w);
        for (&(owner, slot), house) in &self.rows {
            owner.put(w);
            slot.put(w);
            house.write(w);
        }
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        self.rows.clear();
        for _ in 0..read_count(r)? {
            let key = (i32::get(r)?, u8::get(r)?);
            let house = House::read(r)?;
            if key.0 < 0 || self.rows.insert(key, house).is_some() {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(())
    }
}

/// Why a group cannot build a research house now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoHouse {
    /// The world holds one era alone, or a week of work gives no points.
    NoResearch,
    /// It is neither a company nor a private enterprise in a nation.
    NoOwner,
    Enough,
    NoPlot,
}

/// A house a group could build, at the cost of the moment of its quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NewHouse {
    owner: i32,
    slot: u8,
    /// Where the owner is at home.
    node: i32,
    plot: Plot,
    building: i64,
}

impl NewHouse {
    /// A read of the world, no more.
    pub fn quote(world: &WorldState, services: &Services, owner: i32) -> Result<Self, NoHouse> {
        let (db, nodes) = (&services.database, services.get::<NodeTable>());
        let (config, groups) = (&db.config, world.get::<GroupTable>());
        if db.techs().is_empty() || config.research.points_a_week == 0 {
            return Err(NoHouse::NoResearch);
        }
        let (kind, node) = (groups.kind[owner as usize], groups.node[owner as usize]);
        let may_own = matches!(kind, KIND_COMPANY | KIND_PRIVATE_ENTERPRISE);
        if !may_own || nation_at(world, node) < 0 {
            return Err(NoHouse::NoOwner);
        }
        let houses = &world.get::<Research>().houses;
        let slot = houses.free_slot(owner, &config.research);
        let slot = slot.ok_or(NoHouse::Enough)?;
        let plot = plot_for(world, (nodes, config), node, Account::Group(owner));
        Ok(Self {
            owner,
            slot,
            node,
            plot: plot.ok_or(NoHouse::NoPlot)?,
            building: config.facility_value[TIER],
        })
    }

    pub fn cost(&self) -> i64 {
        self.plot.cost() + self.building
    }

    /// The owner, who holds `cost`, pays the place for the plot and the building.
    pub fn build(self, ctx: &mut crate::SimContext) -> Option<u8> {
        let turn = ctx.turn();
        let world = &mut ctx.world;
        let place = (
            ctx.services.get::<NodeTable>(),
            &ctx.services.database.config,
        );
        let (payer, node, kind) = (
            Account::Group(self.owner),
            self.node,
            TransferKind::Construction,
        );
        take_plot(world, place, self.plot, node, payer, kind)?;
        transfer(world, payer, Account::Households(node), self.building, kind);
        let rows = &mut world.get_mut::<Research>().houses.rows;
        rows.insert((self.owner, self.slot), House::new(node, turn));
        Some(self.slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_work() -> House {
        let mut project = Project::new(Aim::Quality(3), 4);
        (project.paid_weeks, project.given, project.unpaid) = (207, 20_700, 12);
        House {
            level: 2,
            project: Some(project),
            ..House::new(5, 9)
        }
    }

    /// The houses as they come back from a save.
    fn reloaded(houses: &[((i32, u8), House)]) -> Option<ResearchHouses> {
        let mut w = DotNetWriter::new(Vec::new());
        (houses.len() as i32).put(&mut w);
        for ((owner, slot), house) in houses {
            owner.put(&mut w);
            slot.put(&mut w);
            house.write(&mut w);
        }
        let bytes = w.into_inner();
        let mut read = ResearchHouses::default();
        read.read(&mut DotNetReader::new(&bytes)).ok()?;
        Some(read)
    }

    #[test]
    fn a_house_that_cannot_be_is_refused() {
        let idle = House::new(5, 9);
        let sound = [((1, 0), at_work()), ((1, 1), idle.clone())];
        let rows = sound.iter().cloned().collect();
        assert_eq!(reloaded(&sound), Some(ResearchHouses { rows }));
        let damage: [fn(&mut Project); 5] = [
            |p| p.years = 3,
            |p| p.paid_weeks = 208,
            |p| p.paid_weeks = -1,
            |p| p.unpaid = -1,
            |p| p.given = -1,
        ];
        for damage in damage {
            let mut house = at_work();
            damage(house.project.as_mut().expect("a project"));
            assert_eq!(reloaded(&[((1, 0), house.clone())]), None, "{house:?}");
        }
        let nowhere = House::new(-1, 9);
        let flat = House {
            level: 0,
            ..idle.clone()
        };
        for house in [nowhere, flat] {
            assert_eq!(reloaded(&[((1, 0), house)]), None);
        }
        let twice = [((1, 0), idle.clone()), ((1, 0), idle.clone())];
        assert_eq!(reloaded(&twice), None);
        assert_eq!(reloaded(&[((-1, 0), idle)]), None);
    }
}
