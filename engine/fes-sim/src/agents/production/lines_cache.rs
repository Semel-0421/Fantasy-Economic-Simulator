//! One build of every facility's lines shared by production and requests, and kept across turns
//! while nothing the build reads has changed.
//!
//! `lines_of` is a pure function of the facility table (node, type, level), the land levels, the
//! market cell layout and base demand, the roads, two config values, the node tree and the crop
//! failures in force this turn. The cache keeps a copy of exactly those inputs and reuses the
//! lines only while every one of them is equal, so a hit returns what a fresh build would.
//! Testing builds check every hit against a fresh build.
use super::lines::Lines;
use super::lines_of;
use crate::agents::start::history::{HistoryKind, HistoryLog};
use crate::agents::{DevelopmentState, FacilityTable};
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::world::{NodeTable, RouteTable};
use std::sync::Arc;

/// Every input of `lines_of`, copied when the lines were built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LinesKey {
    database: usize,
    specialty_output_raw: i64,
    land_bonus_raw: i64,
    facility_node: Vec<i32>,
    facility_def: Vec<i32>,
    facility_level: Vec<i32>,
    land_level: Vec<i32>,
    market_cell_start: Vec<i32>,
    market_cell_count: Vec<i32>,
    cell_good: Vec<i32>,
    good_base_demand: Vec<i32>,
    node_parent: Vec<i32>,
    node_level: Vec<u8>,
    route_cost: Vec<i32>,
    route_turns: Vec<i32>,
    /// The crop failures in force this turn, `(city, multiplier permille)` in log order.
    crops: Vec<(i32, i32)>,
}

/// The parts of the key borrowed from the context, compared without copying.
struct KeyView<'a> {
    database: usize,
    specialty_output_raw: i64,
    land_bonus_raw: i64,
    facility_node: &'a [i32],
    facility_def: &'a [i32],
    facility_level: &'a [i32],
    land_level: &'a [i32],
    market_cell_start: &'a [i32],
    market_cell_count: &'a [i32],
    cell_good: &'a [i32],
    good_base_demand: &'a [i32],
    node_parent: &'a [i32],
    node_level: &'a [u8],
    route_cost: &'a [i32],
    route_turns: &'a [i32],
    crops: Vec<(i32, i32)>,
}

impl<'a> KeyView<'a> {
    fn of(ctx: &'a SimContext) -> Self {
        let db = &ctx.services.database;
        let facilities = ctx.world.get::<FacilityTable>();
        let markets = ctx.world.get::<MarketStore>();
        let nodes = ctx.services.get::<NodeTable>();
        let routes = ctx.services.try_get::<RouteTable>();
        let turn = ctx.turn();
        let crops = ctx
            .world
            .try_get::<HistoryLog>()
            .map(|history| {
                history
                    .applied()
                    .iter()
                    .filter(|a| {
                        a.event.kind == HistoryKind::CropFailure
                            && turn >= a.turn
                            && turn - a.turn < a.duration_weeks
                    })
                    .map(|a| (a.event.node, a.multiplier_permille))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            database: Arc::as_ptr(db) as usize,
            specialty_output_raw: db.config.specialty_output_multiplier.raw(),
            land_bonus_raw: db.config.state_land_bonus.raw(),
            facility_node: &facilities.node,
            facility_def: &facilities.def_index,
            facility_level: &facilities.level,
            land_level: &ctx.world.get::<DevelopmentState>().land_level,
            market_cell_start: &markets.market_cell_start,
            market_cell_count: &markets.market_cell_count,
            cell_good: &markets.cell_good,
            good_base_demand: &markets.good_base_demand,
            node_parent: &nodes.parent,
            node_level: &nodes.level,
            route_cost: routes.map_or(&[][..], |r| &r.cost_per_unit),
            route_turns: routes.map_or(&[][..], |r| &r.travel_turns),
            crops,
        }
    }

    fn matches(&self, key: &LinesKey) -> bool {
        self.database == key.database
            && self.specialty_output_raw == key.specialty_output_raw
            && self.land_bonus_raw == key.land_bonus_raw
            && self.facility_node == key.facility_node.as_slice()
            && self.facility_def == key.facility_def.as_slice()
            && self.facility_level == key.facility_level.as_slice()
            && self.land_level == key.land_level.as_slice()
            && self.market_cell_start == key.market_cell_start.as_slice()
            && self.market_cell_count == key.market_cell_count.as_slice()
            && self.cell_good == key.cell_good.as_slice()
            && self.good_base_demand == key.good_base_demand.as_slice()
            && self.node_parent == key.node_parent.as_slice()
            && self.node_level == key.node_level.as_slice()
            && self.route_cost == key.route_cost.as_slice()
            && self.route_turns == key.route_turns.as_slice()
            && self.crops == key.crops
    }

    fn to_key(&self) -> LinesKey {
        LinesKey {
            database: self.database,
            specialty_output_raw: self.specialty_output_raw,
            land_bonus_raw: self.land_bonus_raw,
            facility_node: self.facility_node.to_vec(),
            facility_def: self.facility_def.to_vec(),
            facility_level: self.facility_level.to_vec(),
            land_level: self.land_level.to_vec(),
            market_cell_start: self.market_cell_start.to_vec(),
            market_cell_count: self.market_cell_count.to_vec(),
            cell_good: self.cell_good.to_vec(),
            good_base_demand: self.good_base_demand.to_vec(),
            node_parent: self.node_parent.to_vec(),
            node_level: self.node_level.to_vec(),
            route_cost: self.route_cost.to_vec(),
            route_turns: self.route_turns.to_vec(),
            crops: self.crops.clone(),
        }
    }
}

/// The last lines built and the inputs they were built from. A service: never saved.
#[derive(Default)]
pub(crate) struct LinesCache {
    key: Option<LinesKey>,
    lines: Arc<Lines>,
}

/// `lines_of`, reusing the last build while its inputs are unchanged.
pub(crate) fn shared_lines(ctx: &mut SimContext) -> Arc<Lines> {
    if ctx.services.try_get::<LinesCache>().is_none() {
        ctx.services
            .add(LinesCache::default())
            .expect("the lines cache is added once");
    }
    let mark = ctx.world.probe().timer();
    let view = KeyView::of(ctx);
    let cache = ctx.services.get::<LinesCache>();
    let hit = cache
        .key
        .as_ref()
        .is_some_and(|key| view.matches(key))
        .then(|| Arc::clone(&cache.lines));
    let key = hit.is_none().then(|| view.to_key());
    ctx.world.probe().stop("lines_cache/key", mark);
    if let Some(lines) = hit {
        ctx.world.probe().count(Counter::LinesCacheHits, 1);
        #[cfg(feature = "testing")]
        assert_eq!(
            *lines,
            lines_of(ctx),
            "cached lines must match a fresh build"
        );
        return lines;
    }
    ctx.world.probe().count(Counter::LinesCacheBuilds, 1);
    let lines = Arc::new(lines_of(ctx));
    let cache = ctx.services.get_mut::<LinesCache>();
    cache.key = key;
    cache.lines = Arc::clone(&lines);
    lines
}
