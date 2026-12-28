//! Section `agents.research`: what each nation has found out, and who may use it (era change
//! R1, R2). In code a node of the tree is a `tech`, since a node is a place.
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method};
use fes_data::research::TechId;

mod tree;
pub use tree::ResearchTree;

/// Version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Research {
    pub tree: ResearchTree,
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
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        self.tree.read(r)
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

/// Whether an owner in `nation` may use what `tech` opens for the type; the one question of
/// founding, change, player and lists. `_group` is -1 for an owner without one, `nation` for a
/// place outside every nation, which may use what every nation has finished.
pub fn may_use(
    world: &WorldState,
    _group: i32,
    nation: i32,
    _def: &FacilityDef,
    tech: TechId,
) -> Option<Use> {
    let tree = &world.get::<Research>().tree;
    tree.finished(nation, tech).then_some(Use::Free)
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
