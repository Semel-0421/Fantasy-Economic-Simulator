//! Seeded regional events, only while the world runs its prehistory (living-start spec 5.3).
mod effects;
mod planning;
mod save;
use super::demand::regions;
use crate::agents::production::lines::Lines;
use crate::agents::FacilityTable;
use crate::context::SimContext;
use crate::error::SimError;
use crate::world::{NodeTable, RoadDistances, RouteTable, TrailPaths, Way};
use fes_core::{Fx, WorldLevel};
pub use fes_data::history_events::HistoryKind;
use fes_data::map::route_fault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryEvent {
    pub kind: HistoryKind,
    /// Index in `start::demand::regions`, the city and its villages.
    pub region: usize,
    /// Region's city, for the chronicle's place name.
    pub node: i32,
    pub turn: i32,
}
/// What a new road changed between two places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadChange {
    pub from: i32,
    pub to: i32,
    pub gain: RoadGain,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoadGain {
    /// The tiles that were laid or paved.
    Tiles(Vec<u32>),
    /// The new numbers of the route, in a set whose tiles hold no roads.
    Route { way: Way, cost: i32, turns: i32 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedHistoryEvent {
    pub event: HistoryEvent,
    pub turn: i32,
    pub facilities: Vec<i32>,
    pub roads: Vec<RoadChange>,
    pub multiplier_permille: i32,
    pub duration_weeks: i32,
}
/// Section `world.history`, absent entirely when prehistory is off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryLog {
    events: Vec<HistoryEvent>,
    applied: Vec<AppliedHistoryEvent>,
}
impl HistoryLog {
    pub fn new(events: Vec<HistoryEvent>) -> Self {
        Self {
            events,
            applied: Vec::new(),
        }
    }
    pub fn events(&self) -> &[HistoryEvent] {
        &self.events
    }
    pub fn applied(&self) -> &[AppliedHistoryEvent] {
        &self.applied
    }
    pub fn crop_multiplier(&self, city: i32, turn: i32) -> Fx {
        self.applied
            .iter()
            .filter(|a| {
                a.event.kind == HistoryKind::CropFailure
                    && a.event.node == city
                    && turn >= a.turn
                    && turn - a.turn < a.duration_weeks
            })
            .fold(Fx::ONE, |m, a| {
                m * Fx::from_permille(i64::from(a.multiplier_permille))
            })
    }
}
impl RoadChange {
    fn is_on_map(&self, ctx: &SimContext) -> bool {
        let places = 0..ctx.services.get::<NodeTable>().count() as i32;
        let tiles = ctx.services.map.tiles.as_ref();
        let size = tiles.map_or(0, |tiles| tiles.terrain.len());
        let on_map = |tiles: &Vec<u32>| tiles.iter().all(|&tile| (tile as usize) < size);
        places.contains(&self.from)
            && places.contains(&self.to)
            && matches!(&self.gain, RoadGain::Tiles(tiles) if !tiles.is_empty() && on_map(tiles))
    }
}
/// Independent RNG stream per continent; no play-time system consumes this stream.
pub fn plan(ctx: &SimContext) -> Result<HistoryLog, SimError> {
    Ok(planning::plan(ctx))
}
/// Called before each normal prehistory turn. Repeated calls never apply an event twice.
pub fn apply_due(ctx: &mut SimContext) -> Result<(), SimError> {
    if ctx.services.database.config.world_prehistory_weeks <= 0
        || ctx.turn() >= ctx.services.database.config.world_prehistory_weeks
    {
        return Ok(());
    }
    let Some(log) = ctx.world.try_get::<HistoryLog>() else {
        return Ok(());
    };
    let due: Vec<_> = log
        .events
        .iter()
        .copied()
        .filter(|e| e.turn == ctx.turn() && !log.applied.iter().any(|a| a.event == *e))
        .collect();
    let places = regions(ctx.services.get::<NodeTable>());
    for event in due {
        let region = places
            .get(event.region)
            .filter(|r| r.city == event.node)
            .ok_or_else(|| SimError::Invalid("History event has an invalid region.".into()))?;
        if let Some(applied) = effects::apply(ctx, event, region) {
            ctx.world.get_mut::<HistoryLog>().applied.push(applied);
        }
    }
    Ok(())
}
/// Restore saved road changes from the original map, then rebuild both distance orderings.
/// RequestBoard's lookup stores request/node ids and reads these distances at query time.
pub(crate) fn restore_roads(ctx: &mut SimContext) -> Result<(), SimError> {
    let Some(history) = ctx.world.try_get::<HistoryLog>() else {
        return Ok(());
    };
    let wrong = || SimError::Invalid("Invalid saved history road.".into());
    let mut saved = history.applied().iter().flat_map(|a| &a.roads);
    if ctx.services.get::<RouteTable>().on_tiles() {
        // The tiles and their works hold the road itself.
        let fits = saved.all(|road| road.is_on_map(ctx));
        return fits.then_some(()).ok_or_else(wrong);
    }
    let (mut routes, trails) = crate::world::build_routes(
        &ctx.services.map,
        ctx.services.get::<NodeTable>(),
        &ctx.services.database.config,
    )?;
    for road in saved {
        let RoadGain::Route { way, cost, turns } = road.gain else {
            return Err(wrong());
        };
        let places = 0..ctx.services.get::<NodeTable>().count() as i32;
        let route = Some(road.from).filter(|from| places.contains(from));
        let route = route.and_then(|from| routes.between(from, road.to, way));
        let fault = route_fault(i64::from(turns), i64::from(cost), 0);
        let route = route.filter(|&r| r < trails.first_route && fault.is_none());
        let route = route.ok_or_else(wrong)?;
        routes.cost_per_unit[route] = cost;
        routes.travel_turns[route] = turns;
    }
    let reach = RoadDistances::build(
        ctx.services.get::<NodeTable>(),
        &routes,
        ctx.services.get::<RoadDistances>().max_turns(),
    );
    *ctx.services.get_mut::<RouteTable>() = routes;
    *ctx.services.get_mut::<TrailPaths>() = trails;
    *ctx.services.get_mut::<RoadDistances>() = reach;
    Ok(())
}
/// A production-yield modifier at the producer's location, including outputs sold to ancestor markets.
pub(crate) fn crop_yields(ctx: &SimContext, lines: &mut Lines) {
    let Some(history) = ctx.world.try_get::<HistoryLog>() else {
        return;
    };
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = ctx.world.get::<FacilityTable>();
    let db = &ctx.services.database;
    for f in 0..facilities.count() {
        let mut city = facilities.node[f];
        while city >= 0 && nodes.level_of(city) > WorldLevel::City {
            city = nodes.parent[city as usize];
        }
        let mul = history.crop_multiplier(city, ctx.turn());
        if mul == Fx::ONE {
            continue;
        }
        for k in lines.start[f]..lines.start[f + 1] {
            let good = &db.goods[lines.good[k] as usize];
            if lines.is_input[k] == 0 && db.categories[good.category_index as usize].key == "crops"
            {
                lines.output_mul[k] = Fx::round_shift(lines.output_mul[k] * mul.raw());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_data::map::{MOST_ROUTE_CHARGE, MOST_ROUTE_TURNS};

    #[test]
    fn a_saved_road_change_on_a_trail_is_refused() {
        let dir = fes_core::testing::written_roads_data_dir();
        let source = fes_data::FileDataSource::new(dir);
        let builder = crate::SimulationBuilder::from_data(&source, 42).unwrap();
        let mut sim = builder.build().unwrap();
        let ctx = sim.context_mut();
        let first_trail = ctx.services.get::<TrailPaths>().first_route;
        assert!(first_trail < ctx.services.get::<RouteTable>().count());
        let routes = ctx.services.get::<RouteTable>().clone();
        let change = |route: usize, cost, turns| HistoryLog {
            events: Vec::new(),
            applied: vec![AppliedHistoryEvent {
                event: HistoryEvent {
                    kind: HistoryKind::NewRoad,
                    region: 0,
                    node: 0,
                    turn: 0,
                },
                turn: 0,
                facilities: Vec::new(),
                roads: vec![RoadChange {
                    from: routes.from[route],
                    to: routes.to[route],
                    gain: RoadGain::Route {
                        way: Way::Land,
                        cost,
                        turns,
                    },
                }],
                multiplier_permille: 500,
                duration_weeks: 0,
            }],
        };
        let road = (0..first_trail).find(|&r| !routes.is_water(r)).unwrap();
        ctx.world.add(change(road, 1, 1)).unwrap();
        restore_roads(ctx).unwrap();
        *ctx.world.get_mut::<HistoryLog>() = change(first_trail, 1, 1);
        assert!(restore_roads(ctx).is_err());
        for (cost, turns) in [(MOST_ROUTE_CHARGE + 1, 1), (1, MOST_ROUTE_TURNS + 1)] {
            *ctx.world.get_mut::<HistoryLog>() = change(road, cost, turns);
            assert!(restore_roads(ctx).is_err(), "{cost} over {turns} turns");
        }
    }
}
