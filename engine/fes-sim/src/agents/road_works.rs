//! Works on the tiles as the agents see them (tile territory, spec 7.7): what can be built on a way,
//! and whether loaded works fit the projects and the land.
#[cfg(test)]
pub(crate) mod samples;
use super::buildings;
use super::development::{DevelopmentState, StateProject};
use super::places::project_kind;
use super::{FacilityTable, LandState, NobleState};
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::world::tiles::FULL_PAVING;
use crate::world::{
    NodeTable, SettlementLand, TileGround, TileRoads, TileWorks, Work, WorkHolder, WorkKind,
};
use fes_data::{RoadGrade, SimulationConfig};
use std::collections::{BTreeMap, BTreeSet};

/// What a builder does on the tiles of a way, and its price.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadPlan {
    pub kind: WorkKind,
    pub tiles: Vec<u32>,
    pub price: i64,
}

impl RoadPlan {
    /// A road on the open tiles; where the whole way is road, paving on every tile whose paving is
    /// not whole (W8). `None` when there is nothing left to do.
    pub fn road(way: &[u32], roads: &TileRoads, config: &SimulationConfig) -> Option<Self> {
        Self::road_below(FULL_PAVING, way, roads, config)
    }

    /// As `road`, but a worn paving is left to its upkeep: a state paves only where none is (7.7).
    pub fn state_road(way: &[u32], roads: &TileRoads, config: &SimulationConfig) -> Option<Self> {
        Self::road_below(1, way, roads, config)
    }

    fn road_below(
        quarters: u8,
        way: &[u32],
        roads: &TileRoads,
        config: &SimulationConfig,
    ) -> Option<Self> {
        let open = |tile: usize| roads.grade(tile) == RoadGrade::None;
        let worn = |tile: usize| roads.road(tile).paving < quarters;
        Self::on(way, WorkKind::Road, config, open)
            .or_else(|| Self::on(way, WorkKind::Paving, config, worn))
    }

    /// `None` when the whole way is a highway.
    pub fn highway(way: &[u32], roads: &TileRoads, config: &SimulationConfig) -> Option<Self> {
        let lower = |tile: usize| roads.grade(tile) != RoadGrade::Highway;
        Self::on(way, WorkKind::Highway, config, lower)
    }

    pub fn paves(&self) -> bool {
        self.kind == WorkKind::Paving
    }

    fn on(
        way: &[u32],
        kind: WorkKind,
        config: &SimulationConfig,
        due: impl Fn(usize) -> bool,
    ) -> Option<Self> {
        let due = |&tile: &u32| due(tile as usize);
        let tiles: Vec<u32> = way.iter().copied().filter(due).collect();
        (!tiles.is_empty()).then(|| Self {
            kind,
            price: kind.price(config, tiles.len()),
            tiles,
        })
    }
}

/// The kind of project by which a state builds such a work; `None` for what no state plans.
pub fn project_of(work: WorkKind) -> Option<u8> {
    Some(match work {
        WorkKind::Farmland => project_kind::FARMLAND,
        WorkKind::Mine => project_kind::MINE,
        WorkKind::Harbour => project_kind::HARBOR,
        WorkKind::Highway => project_kind::HIGHWAY,
        WorkKind::Road | WorkKind::Paving => project_kind::ROAD,
        WorkKind::Temple => project_kind::TEMPLE,
        WorkKind::Wall => project_kind::WALL,
        WorkKind::Checkpoint => project_kind::CHECKPOINT,
        WorkKind::Villa | WorkKind::Castle => return None,
    })
}

impl StateProject {
    /// The work on the tiles that this project has begun.
    pub fn is_of(&self, work: &Work) -> bool {
        project_of(work.kind) == Some(self.kind)
            && work.holder == WorkHolder::Nation(self.nation)
            && work.tiles == self.tiles
            && (work.kind == WorkKind::Paving) == self.paves
    }

    /// The building it is a level of; `None` for the older kinds of project.
    pub fn building(&self) -> Option<WorkKind> {
        let kinds = [WorkKind::Temple, WorkKind::Wall, WorkKind::Checkpoint];
        let mut kinds = kinds.into_iter();
        kinds.find(|&kind| project_of(kind) == Some(self.kind))
    }
}

/// Loaded works must fit the map, the loaded roads, the levels of the land and the projects.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    if !buildings::temple::chests_fit(&ctx.world) {
        let what = "A chest for the poor stands at no purse.";
        return Err(SimError::Invalid(what.into()));
    }
    let land = ctx.world.get::<LandState>();
    let wrong = || SimError::Invalid("Saved works do not fit the tiles.".into());
    let Some(ground) = TileGround::of(&ctx.services) else {
        if land.closed.iter().any(|p| p.reserved) || land.redeveloped.iter().any(|&n| n != 0) {
            return Err(wrong());
        }
        return Ok(());
    };
    let works = ctx.world.get::<TileWorks>();
    let development = ctx.world.get::<DevelopmentState>();
    let renewing =
        renewals(works, development, land, ctx.world.get::<FacilityTable>()).ok_or_else(wrong)?;
    let fits = works.fits_renewing(ground, ctx.world.get::<TileRoads>(), &renewing)
        && levels_fit(works, development, land)
        && projects_fit(works, development, ground.tiles.terrain.len())
        && houses_fit(works, ctx.world.get::<NobleState>(), ground.nodes)
        && buildings::fit(works, &ctx.services)
        && sites_fit(works, &ctx.services, &ground);
    fits.then_some(()).ok_or_else(wrong)
}

/// Each site keeps count of the goods of its bill and pays the households of a settlement. A
/// treasury pays them in its own coins, so a state builds on its own continent.
fn sites_fit(works: &TileWorks, services: &Services, ground: &TileGround) -> bool {
    let db = &services.database;
    let goods = |work: &Work| db.buildings.get(work.kind.key()).bill.len();
    let land = services.get::<SettlementLand>();
    let continent = |node: i32| ground.nodes.continent[node as usize];
    let in_its_coins = |work: &Work| match work.holder {
        WorkHolder::Nation(nation) => {
            continent(ground.banks.nation_node(ground.nodes, nation)) == continent(work.from)
        }
        _ => true,
    };
    works.sites().all(|(work, site)| {
        site.got.len() == goods(work) && land.tile_of(work.from).is_some() && in_its_coins(work)
    })
}

/// Only an actual replacement project may share a tile with its closed farm.
fn renewals(
    works: &TileWorks,
    development: &DevelopmentState,
    land: &LandState,
    table: &FacilityTable,
) -> Option<BTreeSet<i32>> {
    let mut seen = BTreeSet::new();
    let mut reserved = 0;
    let mut begun = BTreeSet::new();
    for w in works.iter().filter(|w| w.facility >= 0) {
        let f = w.facility as usize;
        if !seen.insert(w.facility) || *table.node.get(f)? != w.from {
            return None;
        }
        let closed = land.closed.iter().find(|p| p.facility == w.facility);
        if closed.is_some() != (table.level[f] == 0) {
            return None;
        }
        let Some(plot) = closed else { continue };
        let mut next = development.projects.iter().filter(|p| {
            p.tiles == w.tiles
                && matches!(
                    p.kind,
                    project_kind::FARMLAND | project_kind::MINE | project_kind::CHECKPOINT
                )
        });
        let project = next.next();
        if next.next().is_some() || plot.reserved != project.is_some() {
            return None;
        }
        if let Some(p) = project {
            if w.kind != WorkKind::Farmland || p.kind != project_kind::FARMLAND || w.from != p.node
            {
                return None;
            }
            reserved += 1;
            if p.done_turn >= 0 {
                begun.insert(w.facility);
            }
        }
    }
    (reserved == land.closed.iter().filter(|p| p.reserved).count()).then_some(begun)
}

fn levels_fit(works: &TileWorks, development: &DevelopmentState, plots: &LandState) -> bool {
    let levels = development.land_level.iter().zip(&development.harbor_level);
    (0..).zip(levels).all(|(place, (&land, &harbour))| {
        works
            .level(place, WorkKind::is_on_land)
            .checked_add(plots.redeveloped[place as usize])
            == Some(land)
            && works.level(place, |kind| kind == WorkKind::Harbour) == harbour
    })
}

/// A house builds at its place, one work at a time and week by week.
fn houses_fit(works: &TileWorks, nobles: &NobleState, nodes: &NodeTable) -> bool {
    let seats: BTreeMap<i32, i32> = nobles
        .houses(nodes)
        .filter_map(|house| Some((house, nobles.seat_of(nodes, house)?)))
        .collect();
    let mut builders = BTreeSet::new();
    works.iter().all(|work| {
        let WorkHolder::House(house) = work.holder else {
            return true;
        };
        let is_of_house = |kind: WorkKind| {
            matches!(kind, WorkKind::Farmland | WorkKind::Paving) || kind.is_building()
        };
        seats.get(&house) == Some(&work.from)
            && is_of_house(work.kind)
            && (work.finished || work.site.is_some() && builders.insert(house))
    })
}

/// Each project of a state that has begun has its work, and no other work of a state is begun.
fn projects_fit(works: &TileWorks, development: &DevelopmentState, size: usize) -> bool {
    let of_state = |work: &Work| matches!(work.holder, WorkHolder::Nation(_));
    let state = |work: &&Work| !work.finished && of_state(work);
    let begun = development.projects.iter().filter(|p| p.done_turn >= 0);
    let on_map = |p: &StateProject| {
        (p.node as usize) < development.land_level.len()
            && p.tiles.iter().all(|&tile| (tile as usize) < size)
    };
    begun.clone().count() == works.iter().filter(state).count()
        && begun
            .clone()
            .all(|p| works.find_begun(|work| p.is_of(work)).is_some())
        && development
            .projects
            .iter()
            .all(|p| !p.tiles.is_empty() && on_map(p))
}
