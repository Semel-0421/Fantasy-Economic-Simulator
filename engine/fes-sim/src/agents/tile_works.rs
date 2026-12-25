//! `agents.tile_works`: builds the route tables again when a road on the tiles changed, at most once
//! a week (tile territory, spec 7.3). Only a set whose tiles hold the roads has this system.
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::world::{
    LandSource, NodeTable, RoadDistances, RouteHazards, RouteTable, TileCosts, TileRoad, TileRoads,
};
use fes_save::RawSection;

/// After `agents.roads` and `agents.state_projects`, which finish works.
pub const ORDER: i32 = sim_order::LATE + 20;

/// `agents.tile_works`.
pub struct TileWorksSystem;

impl System for TileWorksSystem {
    fn id(&self) -> &'static str {
        "agents.tile_works"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let roads = ctx.world.get::<TileRoads>();
        if roads.is_changed() {
            build(&mut ctx.services, roads.now())?;
            ctx.world.get_mut::<TileRoads>().settle();
        }
        Ok(())
    }
}

/// Builds every table that hangs on the roads.
fn build(services: &mut Services, roads: &[TileRoad]) -> Result<(), SimError> {
    let nodes = services.get::<NodeTable>();
    let tables = LandSource::of(services)?.build(roads)?;
    let reach = tables.distances(nodes);
    *services.get_mut::<RouteHazards>() = RouteHazards::on_tiles(&tables.routes);
    *services.get_mut::<TileCosts>() = tables.costs;
    *services.get_mut::<RoadDistances>() = reach;
    *services.get_mut::<RouteTable>() = tables.routes;
    Ok(())
}

/// Before a save is read: builds the tables that its roads had, so that whatever is read
/// against the routes finds them. Does nothing for a set whose tiles hold no roads.
pub(crate) fn prepare_load<B: AsRef<[u8]>>(
    ctx: &mut SimContext,
    sections: &[RawSection<B>],
) -> Result<(), SimError> {
    if !ctx.services.get::<RouteTable>().on_tiles() {
        return Ok(());
    }
    ctx.world.read_ahead::<TileRoads, B>(sections)?;
    let roads = ctx.world.get::<TileRoads>();
    let tiles = ctx.services.map.tiles.as_ref();
    let tiles = tiles.expect("a set on tiles");
    roads.validate(tiles, ctx.services.get::<NodeTable>())?;
    let counted = roads.counted();
    build(&mut ctx.services, &counted)
}
