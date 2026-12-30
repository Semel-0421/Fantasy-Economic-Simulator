//! One build of every facility's lines shared by production and requests, and kept across turns
//! while nothing the build reads has changed.
//!
//! `lines_of` is a pure function of the facility table (node, type, method, level), the land levels,
//! the market cell layout and base demand, the road distances, the specialties, the flow table's
//! category count, the definitions it reads (facility recipes and tiers, recipe lines, good
//! categories, coin metals, the last era, the crops category, two config values), the node tree
//! and the crop failures in force this turn.
//! The cache keeps a copy of exactly those inputs and reuses the lines only while
//! every one of them is equal, so a hit returns what a fresh build would. Testing builds check
//! every hit against a fresh build.
use super::lines::Lines;
use super::lines_of;
use crate::agents::start::history::{HistoryKind, HistoryLog};
use crate::agents::{DevelopmentState, FacilityTable};
use crate::context::SimContext;
use crate::economy::mining_rights::METAL_KEYS;
use crate::economy::{MarketFlows, MarketStore};
use crate::probe::Counter;
use crate::world::{NodeSpecialties, NodeTable, RoadDistances};
use fes_core::IndustryTier;
use fes_data::database::GameDatabase;
use std::sync::Arc;

/// The parts of the definitions `lines_of` reads, flattened with every list's length first.
/// `Arc::make_mut` can change them behind the same pointer, so they are compared by value; they
/// are a few thousand numbers, far cheaper than a build.
fn database_inputs(db: &GameDatabase) -> impl Iterator<Item = i64> + '_ {
    let head = [
        i64::from(db.last_era()),
        db.config.specialty_output_multiplier.raw(),
        db.config.state_land_bonus.raw(),
        db.facilities.len() as i64,
        db.recipes.len() as i64,
        db.goods.len() as i64,
        db.categories.len() as i64,
    ];
    let facilities = db.facilities.iter().flat_map(|d| {
        let head = [
            i64::from(d.tier == IndustryTier::Primary),
            d.methods.len() as i64,
        ];
        let methods = d.methods.iter();
        head.into_iter()
            .chain(methods.flat_map(|m| [i64::from(m.era), m.recipe as i64]))
    });
    let aids = db.recipes.iter().map(|r| r.aid_kind as i64);
    let recipes = db
        .recipes
        .iter()
        .flat_map(|r| [&r.inputs, &r.aids, &r.outputs])
        .flat_map(|lines| {
            std::iter::once(lines.len() as i64).chain(
                lines
                    .iter()
                    .flat_map(|l| [i64::from(l.good.0), i64::from(l.quantity)]),
            )
        });
    let goods = db.goods.iter().flat_map(|g| {
        [
            i64::from(g.category_index),
            i64::from(METAL_KEYS.contains(&g.base_key.as_str())),
        ]
    });
    let crops = db.categories.iter().map(|c| i64::from(c.key == "crops"));
    head.into_iter()
        .chain(facilities)
        .chain(aids)
        .chain(recipes)
        .chain(goods)
        .chain(crops)
}

/// Every input of `lines_of`, copied when the lines were built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LinesKey {
    database: Vec<i64>,
    flow_categories: usize,
    /// `RoadDistances::generation`: a new number for every build of the table.
    roads: u64,
    specialty_start: Vec<i32>,
    specialty_count: Vec<i32>,
    specialty_good: Vec<i32>,
    facility_node: Vec<i32>,
    facility_def: Vec<i32>,
    facility_method: Vec<u8>,
    facility_level: Vec<i32>,
    land_level: Vec<i32>,
    market_cell_start: Vec<i32>,
    market_cell_count: Vec<i32>,
    cell_good: Vec<i32>,
    good_base_demand: Vec<i32>,
    node_parent: Vec<i32>,
    node_level: Vec<u8>,
    /// The crop failures in force this turn, `(city, multiplier permille)` in log order.
    crops: Vec<(i32, i32)>,
}

/// The parts of the key borrowed from the context, compared without copying.
struct KeyView<'a> {
    database: &'a GameDatabase,
    flow_categories: usize,
    roads: u64,
    specialty_start: &'a [i32],
    specialty_count: &'a [i32],
    specialty_good: &'a [i32],
    facility_node: &'a [i32],
    facility_def: &'a [i32],
    facility_method: &'a [u8],
    facility_level: &'a [i32],
    land_level: &'a [i32],
    market_cell_start: &'a [i32],
    market_cell_count: &'a [i32],
    cell_good: &'a [i32],
    good_base_demand: &'a [i32],
    node_parent: &'a [i32],
    node_level: &'a [u8],
    crops: Vec<(i32, i32)>,
}

impl<'a> KeyView<'a> {
    fn of(ctx: &'a SimContext) -> Self {
        let facilities = ctx.world.get::<FacilityTable>();
        let markets = ctx.world.get::<MarketStore>();
        let nodes = ctx.services.get::<NodeTable>();
        let specialties = ctx.services.get::<NodeSpecialties>();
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
            database: &ctx.services.database,
            flow_categories: ctx.services.get::<MarketFlows>().category_count,
            roads: ctx.services.get::<RoadDistances>().generation(),
            specialty_start: &specialties.start,
            specialty_count: &specialties.count,
            specialty_good: &specialties.base_good,
            facility_node: &facilities.node,
            facility_def: &facilities.def_index,
            facility_method: &facilities.method,
            facility_level: &facilities.level,
            land_level: &ctx.world.get::<DevelopmentState>().land_level,
            market_cell_start: &markets.market_cell_start,
            market_cell_count: &markets.market_cell_count,
            cell_good: &markets.cell_good,
            good_base_demand: &markets.good_base_demand,
            node_parent: &nodes.parent,
            node_level: &nodes.level,
            crops,
        }
    }

    fn matches(&self, key: &LinesKey) -> bool {
        self.flow_categories == key.flow_categories
            && self.roads == key.roads
            && self.specialty_start == key.specialty_start.as_slice()
            && self.specialty_count == key.specialty_count.as_slice()
            && self.specialty_good == key.specialty_good.as_slice()
            && self.facility_node == key.facility_node.as_slice()
            && self.facility_def == key.facility_def.as_slice()
            && self.facility_method == key.facility_method.as_slice()
            && self.facility_level == key.facility_level.as_slice()
            && self.land_level == key.land_level.as_slice()
            && self.market_cell_start == key.market_cell_start.as_slice()
            && self.market_cell_count == key.market_cell_count.as_slice()
            && self.cell_good == key.cell_good.as_slice()
            && self.good_base_demand == key.good_base_demand.as_slice()
            && self.node_parent == key.node_parent.as_slice()
            && self.node_level == key.node_level.as_slice()
            && self.crops == key.crops
            && key
                .database
                .iter()
                .copied()
                .eq(database_inputs(self.database))
    }

    fn to_key(&self) -> LinesKey {
        LinesKey {
            database: database_inputs(self.database).collect(),
            flow_categories: self.flow_categories,
            roads: self.roads,
            specialty_start: self.specialty_start.to_vec(),
            specialty_count: self.specialty_count.to_vec(),
            specialty_good: self.specialty_good.to_vec(),
            facility_node: self.facility_node.to_vec(),
            facility_def: self.facility_def.to_vec(),
            facility_method: self.facility_method.to_vec(),
            facility_level: self.facility_level.to_vec(),
            land_level: self.land_level.to_vec(),
            market_cell_start: self.market_cell_start.to_vec(),
            market_cell_count: self.market_cell_count.to_vec(),
            cell_good: self.cell_good.to_vec(),
            good_base_demand: self.good_base_demand.to_vec(),
            node_parent: self.node_parent.to_vec(),
            node_level: self.node_level.to_vec(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::eras::open_doors;
    use crate::testing::eras::{finish, four_eras};
    use crate::testing::probed;
    use fes_core::testing::free_data_dir;
    use fes_core::{Fx, QualityGrade};
    use fes_data::defs::{AidKind, Method};
    use fes_data::{EraSpan, FileDataSource};

    fn later_method(db: &mut GameDatabase) -> &mut Method {
        let methods = db.facilities.iter_mut().map(|def| &mut def.methods);
        let mut later = methods.filter(|methods| methods.len() > 1);
        &mut later.next().expect("a type with two methods")[1]
    }

    #[test]
    fn every_definition_the_build_reads_is_in_the_key() {
        let source = FileDataSource::new(free_data_dir());
        let db = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 2 }).unwrap();
        let key = |db: &GameDatabase| database_inputs(db).collect::<Vec<_>>();
        type Change = fn(&mut GameDatabase);
        let changes: [(&str, Change); 12] = [
            ("specialty multiplier", |db| {
                db.config.specialty_output_multiplier = Fx::from_permille(7);
            }),
            ("land bonus", |db| {
                db.config.state_land_bonus = Fx::from_permille(7);
            }),
            ("facility recipe", |db| {
                db.facilities[0].methods[0].recipe += 1
            }),
            ("recipe of a later method", |db| {
                later_method(db).recipe += 1;
            }),
            ("era of a later method", |db| later_method(db).era += 1),
            ("facility tier", |db| {
                let primary = db.facilities[0].tier == IndustryTier::Primary;
                db.facilities[0].tier = match primary {
                    true => IndustryTier::Secondary,
                    false => IndustryTier::Primary,
                };
            }),
            ("recipe line", |db| db.recipes[0].outputs[0].quantity += 1),
            ("aid kind", |db| {
                let recipe = &mut db.recipes[0];
                recipe.aid_kind = match recipe.aid_kind {
                    AidKind::Quality => AidKind::Quantity,
                    _ => AidKind::Quality,
                };
            }),
            ("coin metal", |db| {
                db.goods[0].base_key = METAL_KEYS[0].to_owned()
            }),
            ("good category", |db| db.goods[0].category_index += 1),
            ("crops category", |db| {
                let crops = db.categories.iter().position(|c| c.key == "crops");
                db.categories[crops.unwrap()].key.push('x');
            }),
            ("recipe count", |db| {
                db.recipes.pop();
            }),
        ];
        for (name, change) in changes {
            let mut changed = db.clone();
            change(&mut changed);
            assert_ne!(key(&db), key(&changed), "{name}");
        }
    }

    /// Households count as users of a good from the week its door opens (era change U1): a maker
    /// that sold a level up sells at its own place then.
    #[test]
    fn the_lines_are_built_once_more_when_a_door_opens() {
        let mut sim = four_eras();
        let ctx = sim.context_mut();
        let db = Arc::clone(&ctx.services.database);
        let soap = db.try_get_good("soap", QualityGrade::Mid).expect("soap");
        let tech = db.tech_of_good(soap.base_index()).expect("its node");
        finish(&mut ctx.world, 0, tech);
        let builds = |ctx: &mut SimContext| {
            let (lines, counters) = probed(ctx, |ctx| {
                shared_lines(ctx);
                shared_lines(ctx)
            });
            let builds = counters.get(Counter::LinesCacheBuilds.label()).copied();
            (lines, builds.unwrap_or(0))
        };
        builds(ctx);
        open_doors(&mut ctx.world, &db);
        let (before, again) = builds(ctx);
        assert_eq!(again, 0, "a finished node alone changes no lines");
        let markets = ctx.world.get_mut::<MarketStore>();
        let cell = markets.cell_good.iter().position(|&good| good == soap.0);
        markets.stock[cell.expect("a cell of soap")] = 1;
        open_doors(&mut ctx.world, &db);
        let (after, again) = builds(ctx);
        assert_eq!(again, u64::from(cfg!(feature = "probe")));
        assert_eq!(*before, *after, "nobody makes soap yet");
    }
}
