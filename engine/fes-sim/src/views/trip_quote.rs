//! What a trip from the player's node costs now (V44 Plan A Task 8): the figures `Travel` would
//! pay, with no cargo value, encounter chance or destination price.
use crate::agents::player::PlayerState;
use crate::commands::travel::{check_trips, no_cover, try_quote};
use crate::commands::{RejectCode, RejectReason};
use crate::simulation::Simulation;
use crate::world::{NodeTable, RouteTable, Way};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TripQuoteView {
    pub to: i32,
    /// The map's travel weeks, before terrain; a trail's own weeks.
    pub base_weeks: i32,
    /// The weeks `Travel` uses: terrain and prehistoric roads included.
    pub weeks: i32,
    /// Route fee, passage, guards and insurance, each in `fee_currency`.
    pub fee: i64,
    pub passage: i64,
    pub guards: i64,
    pub insurance: i64,
    /// The merchant guild that insures; `None` for the people of the place left, or no insurance.
    pub insurer: Option<i32>,
    pub fee_currency: i32,
    /// The travel pass: the destination's toll, paid at departure and never refunded (DEC-151).
    pub toll: i64,
    pub toll_currency: i32,
    /// What the makers of named goods get as these leave their region, in `fee_currency`.
    pub makers: i64,
    pub affordable: bool,
}

fn refuse(code: RejectCode, text: &str) -> RejectReason {
    RejectReason::new(code, &[], text)
}

/// Quotes the trip to `to` along the direct route; own ship and guild memberships are read from
/// the world, as `Travel` does.
pub fn trip_quote(
    sim: &Simulation,
    to: i32,
    way: Option<Way>,
    guards: bool,
    insurance: bool,
) -> Result<TripQuoteView, RejectReason> {
    let ctx = sim.context();
    if to < 0 || to as usize >= ctx.services.get::<NodeTable>().count() {
        return Err(refuse(RejectCode::Other, "Unknown destination."));
    }
    let player = ctx.world.get::<PlayerState>();
    if player.is_travelling() {
        return Err(refuse(RejectCode::Travelling, "Already travelling."));
    }
    check_trips(ctx)?;
    let q = try_quote(ctx, to, way, guards, insurance)
        .ok_or_else(|| refuse(RejectCode::Other, "No route to destination."))?;
    if let Some(refused) = no_cover(ctx, &q, insurance) {
        return Err(refused);
    }
    let r = q.route as usize;
    let weeks = ctx.services.get::<RouteTable>().travel_turns[r];
    Ok(TripQuoteView {
        to,
        base_weeks: ctx
            .services
            .map
            .routes
            .get(r)
            .map_or(weeks, |d| d.travel_turns),
        weeks,
        fee: q.fee,
        passage: q.passage,
        guards: q.guards,
        insurance: q.insurance,
        insurer: q.insurer,
        fee_currency: q.fee_continent,
        toll: q.toll,
        toll_currency: q.toll_continent,
        makers: q.makers,
        affordable: q.affordable_with(&player.coins),
    })
}
