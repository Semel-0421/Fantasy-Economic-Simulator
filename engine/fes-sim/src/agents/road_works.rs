//! Works on the tiles as the agents see them (tile territory, spec 7.7): what can be built on a way,
//! and whether loaded works fit the projects and the land.
#[cfg(test)]
pub(crate) mod samples;
use super::development::{DevelopmentState, StateProject};
use super::places::project_kind;
use crate::context::SimContext;
use crate::error::SimError;
use crate::world::tiles::FULL_PAVING;
use crate::world::{TileGround, TileRoads, TileWorks, Work, WorkHolder, WorkKind};
use fes_data::{RoadGrade, SimulationConfig};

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
        let price = config.road_build_cost_per_tile;
        let open = |tile: usize| roads.grade(tile) == RoadGrade::None;
        let worn = |tile: usize| roads.road(tile).paving < quarters;
        Self::on(way, WorkKind::Road, price, open)
            .or_else(|| Self::on(way, WorkKind::Paving, price, worn))
    }

    /// `None` when the whole way is a highway.
    pub fn highway(way: &[u32], roads: &TileRoads, config: &SimulationConfig) -> Option<Self> {
        let price = config.state_highway_cost_per_tile;
        let lower = |tile: usize| roads.grade(tile) != RoadGrade::Highway;
        Self::on(way, WorkKind::Highway, price, lower)
    }

    pub fn paves(&self) -> bool {
        self.kind == WorkKind::Paving
    }

    fn on(way: &[u32], kind: WorkKind, price: i32, due: impl Fn(usize) -> bool) -> Option<Self> {
        let due = |&tile: &u32| due(tile as usize);
        let tiles: Vec<u32> = way.iter().copied().filter(due).collect();
        (!tiles.is_empty()).then(|| Self {
            kind,
            price: i64::from(price) * tiles.len() as i64,
            tiles,
        })
    }
}

impl StateProject {
    /// The work on the tiles that this project has begun.
    pub fn is_of(&self, work: &Work) -> bool {
        let kind = match work.kind {
            WorkKind::Farmland => project_kind::FARMLAND,
            WorkKind::Mine => project_kind::MINE,
            WorkKind::Harbour => project_kind::HARBOR,
            WorkKind::Highway => project_kind::HIGHWAY,
            WorkKind::Road | WorkKind::Paving => project_kind::ROAD,
        };
        self.kind == kind
            && work.holder == WorkHolder::Nation(self.nation)
            && work.tiles == self.tiles
            && (work.kind == WorkKind::Paving) == self.paves
    }
}

/// Loaded works must fit the map, the loaded roads, the levels of the land and the projects.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let Some(ground) = TileGround::of(&ctx.services) else {
        return Ok(());
    };
    let works = ctx.world.get::<TileWorks>();
    let development = ctx.world.get::<DevelopmentState>();
    let fits = works.fits(ground, ctx.world.get::<TileRoads>())
        && levels_fit(works, development)
        && projects_fit(works, development, ground.tiles.terrain.len());
    fits.then_some(())
        .ok_or_else(|| SimError::Invalid("Saved works do not fit the tiles.".into()))
}

fn levels_fit(works: &TileWorks, development: &DevelopmentState) -> bool {
    let levels = development.land_level.iter().zip(&development.harbor_level);
    (0..).zip(levels).all(|(place, (&land, &harbour))| {
        works.level(place, WorkKind::is_on_land) == land
            && works.level(place, |kind| kind == WorkKind::Harbour) == harbour
    })
}

/// Each project of a state that has begun has its work, and no other work of a state is begun.
fn projects_fit(works: &TileWorks, development: &DevelopmentState, size: usize) -> bool {
    let state = |work: &&Work| !work.finished && work.holder != WorkHolder::Player;
    let begun = development.projects.iter().filter(|p| p.done_turn >= 0);
    let on_map = |p: &StateProject| p.tiles.iter().all(|&tile| (tile as usize) < size);
    begun.clone().count() == works.iter().filter(state).count()
        && begun
            .clone()
            .all(|p| works.find_begun(|work| p.is_of(work)).is_some())
        && development
            .projects
            .iter()
            .all(|p| !p.tiles.is_empty() && on_map(p))
}
