//! Section `agents.research`: what each nation has found out, who works on the rest, and who may
//! use it (era change R1 to R16). In code a node of the tree is a `tech`, since a node is a place.
use crate::agents::groups::KIND_STATE_ENTERPRISE;
use crate::agents::private_banks::postal::nation_at;
use crate::agents::state_projects::is_mine;
use crate::agents::GroupTable;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::config::ResearchRules;
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method};
use fes_data::research::TechId;
use std::sync::Arc;

mod abroad;
mod choice;
pub(crate) use choice::prospects;
mod houses;
mod patent;
mod quality;
mod rights;
mod royalties;
mod state;
mod tree;
pub use abroad::Offer;
pub use houses::{extra_permille, Aim, House, Project, ResearchHouses, TERMS};
pub(crate) use houses::{NewHouse, NoHouse};
pub(crate) use patent::sell;
pub use patent::{PatentKept, RightSold};
pub use quality::QualityLevels;
pub use rights::{Right, Rights};
pub(crate) use royalties::{terms_of, Dues};
pub use royalties::{Purse, RoyaltyBooks, RoyaltyYear};
pub use state::StateResearch;
pub use tree::{Bar, Giver, ResearchTree};

/// Version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Research {
    pub tree: ResearchTree,
    pub houses: ResearchHouses,
    pub rights: Rights,
    pub state: StateResearch,
    pub quality: QualityLevels,
}

impl Research {
    pub fn at_start(db: &GameDatabase, nations: usize) -> Self {
        let tree = ResearchTree::at_start(db, nations);
        Self {
            state: StateResearch::at_start(tree.nations()),
            quality: QualityLevels::at_start(db),
            tree,
            houses: ResearchHouses::default(),
            rights: Rights::at_start(db.techs().len()),
        }
    }
}

/// The pay for so many points.
fn price_of(rules: &ResearchRules, points: i64) -> i64 {
    let coins = i128::from(points) * i128::from(rules.pay_a_week);
    i64::try_from(coins / i128::from(rules.points_a_week)).unwrap_or(i64::MAX)
}

/// The length of a saved list.
fn read_count(r: &mut DotNetReader) -> Result<i32, IoError> {
    let count = r.read_i32()?;
    (count >= 0).then_some(count).ok_or(IoError::InvalidLength)
}

impl Component for Research {
    fn key(&self) -> &'static str {
        "agents.research"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.tree.write(w);
        self.houses.write(w);
        self.rights.write(w);
        self.state.write(w);
        if self.tree.nations() > 0 {
            self.quality.write(w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        self.tree.read(r)?;
        self.houses.read(r)?;
        self.rights.read(r)?;
        self.state.read(r)?;
        if self.tree.nations() > 0 {
            self.quality.read(r)?;
        }
        Ok(())
    }
}

/// A house stays put when the company moves. Its quality limit follows the owner.
pub(crate) fn at_home(world: &WorldState, group: i32) -> (i32, i32) {
    (
        group,
        nation_at(world, world.get::<GroupTable>().node[group as usize]),
    )
}

/// Refuses a loaded section that names a group or a node the world does not have, or a house outside
/// every nation.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let Some(research) = ctx.world.try_get::<Research>() else {
        return Ok(());
    };
    let db = &ctx.services.database;
    let groups = ctx.world.get::<GroupTable>().count() as i32;
    let is_sound = |(&(owner, _), house): (&(i32, u8), &House)| {
        let aim = house.project.as_ref().map(|project| project.aim);
        let known = match aim {
            Some(Aim::Node(tech)) => usize::from(tech) < db.techs().len(),
            Some(Aim::Quality(trade)) => {
                (trade as usize) < db.categories.len() && db.last_era() > 1
            }
            None => true,
        };
        known && owner < groups && nation_at(&ctx.world, house.node) >= 0
    };
    let known_level = |(&(group, trade), &points): (&(i32, i32), &i64)| {
        // A move can lower the limit, never the level earned in an earlier home (R16).
        group < groups
            && (0..research.tree.nations())
                .any(|nation| points <= QualityLevels::cap(db, &research.tree, nation, trade))
    };
    let is_sound = research.tree.last_group() < groups
        && research.quality.points.iter().all(known_level)
        && research.houses.rows.iter().all(is_sound)
        && research.rights.is_sound(&research.tree, groups)
        && research.state.is_sound(db.techs().len());
    let error = || SimError::Invalid("invalid saved research".into());
    is_sound.then_some(()).ok_or_else(error)
}

/// A nation finished a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NodeFinished {
    pub nation: i32,
    pub tech: TechId,
}

/// A nation finished half the nodes of an era.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EraEntered {
    pub nation: i32,
    pub era: u8,
}

pub struct ResearchSystem;

impl System for ResearchSystem {
    fn id(&self) -> &'static str {
        "agents.research"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        sim_order::LATE + 4
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.services.database.techs().is_empty() {
            return Ok(());
        }
        let turn = ctx.turn();
        ctx.world.get_mut::<Research>().end_rights(turn);
        if ctx.clock().is_new_year() && turn > 0 {
            let research = ctx.world.get_mut::<Research>();
            research.give_gifts(&ctx.services.database);
            research.forget_uses();
            patent::weigh_again(ctx);
        }
        let db = Arc::clone(&ctx.services.database);
        if ctx.clock().is_new_year() {
            StateResearch::choose(&mut ctx.world, &db);
        }
        ResearchHouses::work(&mut ctx.world, &db, turn);
        StateResearch::work(&mut ctx.world, &ctx.services);
        finish_full_bars(ctx, turn);
        choice::owners_choose(ctx);
        ResearchHouses::close_idle(&mut ctx.world, &db.config.research, turn);
        Ok(())
    }
}

/// Finishes every full bar whose turn has come; one may open the next.
fn finish_full_bars(ctx: &mut SimContext, turn: i32) {
    let db = Arc::clone(&ctx.services.database);
    let next = |ctx: &SimContext| ctx.world.get::<Research>().tree.next_full(&db);
    while let Some((nation, tech)) = next(ctx) {
        let era = db.techs()[usize::from(tech)].era;
        let tree = &mut ctx.world.get_mut::<Research>().tree;
        let was_in = tree.entered(&db, nation, era);
        tree.finish(nation, tech, turn);
        let is_in = tree.entered(&db, nation, era);
        ResearchHouses::end_projects(&mut ctx.world, nation, tech, turn);
        ctx.events.publish(NodeFinished { nation, tech });
        if is_in && !was_in {
            ctx.events.publish(EraEntered { nation, era });
        }
        Rights::begin(&mut ctx.world, &ctx.services, nation, tech, turn);
        patent::weigh_first(ctx, nation, tech);
    }
}

/// A group that closes leaves its points in nobody's name, its rights to the state, and its
/// houses.
pub fn group_ended(world: &mut WorldState, group: i32) {
    let Some(research) = world.try_get_mut::<Research>() else {
        return;
    };
    research.tree.forget_giver(Giver::Group(group));
    research.rights.forget_group(group);
    research.quality.forget(group);
    houses_ended(world, group);
}

/// A company that stops closes its houses; its rights stay with it.
pub(crate) fn houses_ended(world: &mut WorldState, group: i32) {
    if world.try_get::<Research>().is_some() {
        ResearchHouses::close_where(world, |_, owner, _| owner == group);
    }
}

/// On what terms an owner uses a finished node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Free,
    /// The holder of this nation's right is paid.
    Royalty {
        nation: i32,
    },
}

/// Whether an owner in `nation` may take up what `tech` opens for the type; the one question of
/// founding, change, player and lists. `group` is -1 for an owner without one, `nation` for a
/// place outside every nation, which may use what every nation has finished. Where the nation has
/// not finished the node, a use bought abroad counts (R14). A workshop that runs the method is not
/// asked again: it owes by `Dues`.
pub fn may_use(
    world: &WorldState,
    group: i32,
    nation: i32,
    def: &FacilityDef,
    tech: TechId,
) -> Option<Use> {
    let research = world.get::<Research>();
    let right = research.right_for(group, nation, tech)?;
    let is_states = || {
        group < 0
            || world.get::<GroupTable>().kind.get(group as usize) == Some(&KIND_STATE_ENTERPRISE)
    };
    let asker = (group, is_mine(def) && is_states());
    research.rights.opens(asker, right, tech)
}

fn open_methods<'a>(
    world: &'a WorldState,
    db: &'a GameDatabase,
    def: &'a FacilityDef,
    (group, nation): (i32, i32),
) -> impl Iterator<Item = (Method, Use)> + 'a {
    def.methods.iter().filter_map(move |&method| {
        let allowed = match db.tech(def, method.era) {
            Some(tech) => may_use(world, group, nation, def, tech),
            None => Some(Use::Free),
        };
        Some((method, allowed?))
    })
}

/// The methods of a type open to that owner in that nation, oldest first. A method of the first
/// era is always open.
pub fn usable(
    world: &WorldState,
    db: &GameDatabase,
    def: &FacilityDef,
    group: i32,
    nation: i32,
) -> Vec<(Method, Use)> {
    open_methods(world, db, def, (group, nation)).collect()
}

/// Whether any method of the type is open to that owner in that nation.
pub fn may_found(
    world: &WorldState,
    db: &GameDatabase,
    def: &FacilityDef,
    group: i32,
    nation: i32,
) -> bool {
    open_methods(world, db, def, (group, nation))
        .next()
        .is_some()
}
