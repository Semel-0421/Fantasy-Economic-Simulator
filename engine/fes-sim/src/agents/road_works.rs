//! Works on the tiles as the agents see them (tile territory, spec 7.7).
use crate::context::SimContext;
use crate::error::SimError;
use crate::world::{TileGround, TileRoads, TileWorks};

/// Loaded works must fit the map and the loaded roads.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let Some(ground) = TileGround::of(&ctx.services) else {
        return Ok(());
    };
    let works = ctx.world.get::<TileWorks>();
    if works.fits(ground, ctx.world.get::<TileRoads>()) {
        Ok(())
    } else {
        Err(SimError::Invalid(
            "Saved works do not fit the tiles.".into(),
        ))
    }
}
