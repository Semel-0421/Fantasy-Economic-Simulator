//! A founder buys the first seed from goods on sale in reach (user rule 2026-12-22). Shared
//! set-ups for the paths that found or convert facilities live here too.
use super::*;
use crate::agents::asset_prices::land_price;
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::investment::{found_facility, may_stand, Founding};
use crate::agents::production::lines::input_grades;
use crate::agents::{InputStore, LandState};
use crate::context::SimContext;
use crate::stats::journal_tests::fixture;
use crate::Simulation;
use fes_core::{GoodId, IndustryTier};

/// The first type a group may found that needs seed (a grain farm in the free data).
pub(crate) fn seed_type(db: &GameDatabase) -> i32 {
    let def = db
        .facilities
        .iter()
        .find(|d| !d.state_owned && d.tier == IndustryTier::Primary && needs_seed(db, d.index));
    def.expect("a farm with seed").index
}

/// The seed line's good of a type.
pub(crate) fn seed_good(db: &GameDatabase, def: i32) -> i32 {
    let recipe = &db.recipes[db.facilities[def as usize].recipe];
    let line = recipe.inputs.iter().find(|l| is_seed(recipe, l));
    line.expect("a seed line").good.0
}

/// One run's seed of a new facility of the type (level one, efficiency one).
pub(crate) fn seed_need(db: &GameDatabase, def: i32) -> i64 {
    let recipe = &db.recipes[db.facilities[def as usize].recipe];
    let line = recipe.inputs.iter().find(|l| is_seed(recipe, l)).unwrap();
    Fx::mul_int_raw(i64::from(line.quantity), Fx::ONE.raw())
}

/// The cells a new facility of `def` at `node` buys its seed from, nearest first.
pub(crate) fn reach(ctx: &SimContext, node: i32, def: i32) -> Vec<(usize, i32)> {
    let db = &ctx.services.database;
    let facilities = ctx.world.get::<FacilityTable>();
    let lines = lines_of_one(
        db,
        ctx.services.get::<NodeTable>(),
        ctx.world.get::<MarketStore>(),
        ctx.services.get::<MarketFlows>(),
        ctx.services.get::<NodeSpecialties>(),
        ctx.services.get::<RoadDistances>(),
        facilities,
        ctx.world.get::<DevelopmentState>(),
        (facilities.count(), node, def),
    );
    let good = seed_good(db, def);
    let k = (lines.start[facilities.count()]..lines.cell.len())
        .find(|&k| lines.good[k] == good && lines.is_input[k] != 0)
        .expect("the seed line");
    lines.inputs(k).map(|(_, c, haul)| (c, haul)).collect()
}

/// A village where the type may stand on a free plot and buys its seed from its own cell.
pub(crate) fn farm_site(ctx: &SimContext, def: i32) -> i32 {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let land = ctx.world.get::<LandState>();
    (0..nodes.count() as i32)
        .find(|&node| {
            may_stand(&db.facilities[def as usize], nodes, node)
                && land.free(node as usize) > 0
                && reach(ctx, node, def)
                    .first()
                    .is_some_and(|&(_, haul)| haul == 0)
        })
        .expect("a village for the farm")
}

/// Takes every lot of `base`'s grades off every shelf: nothing of it is on sale.
pub(crate) fn clear_shelves(ctx: &mut SimContext, good: i32) {
    let base = GoodId(good).base_index();
    let markets = ctx.world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_good.len() {
        if GoodId(markets.cell_good[cell]).base_index() != base {
            continue;
        }
        let fills = markets.quote_open_where(cell, Account::Genesis, i32::MAX, |_| true);
        assert!(markets.consume_owned(cell, &fills));
    }
}

/// A seller group at `node` holding `units` on sale in `cell`.
pub(crate) fn offer(ctx: &mut SimContext, node: i32, cell: usize, units: i32) -> Account {
    let groups = ctx.world.get_mut::<GroupTable>();
    let seller = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false));
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, seller, units));
    seller
}

/// Every coin of every account.
pub(crate) fn coins(ctx: &SimContext) -> i128 {
    Account::balances(&ctx.world)
        .map(|(_, c)| i128::from(c))
        .sum()
}

/// Units of `good`'s grades on every shelf and in every facility's store.
pub(crate) fn goods(ctx: &SimContext, good: i32) -> i64 {
    let markets = ctx.world.get::<MarketStore>();
    let base = GoodId(good).base_index();
    let shelves: i64 = (0..markets.cell_good.len())
        .filter(|&c| GoodId(markets.cell_good[c]).base_index() == base)
        .map(|c| i64::from(markets.owned_units(c)))
        .sum();
    let store = ctx.world.get::<InputStore>();
    let held: i64 = (0..ctx.world.get::<FacilityTable>().count())
        .flat_map(|f| input_grades(good).map(|g| store.held(f, g)))
        .sum();
    shelves + held
}

/// The seed a facility holds.
pub(crate) fn held_seed(ctx: &SimContext, f: usize, good: i32) -> i64 {
    let store = ctx.world.get::<InputStore>();
    input_grades(good).iter().map(|&g| store.held(f, g)).sum()
}

/// What founding the type at `node` costs a group, seed included, and the seed's part.
pub(crate) fn founding_cost(ctx: &mut SimContext, node: i32, def: i32) -> Option<(i64, i64)> {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let site = SeedSite::new_at(&ctx.world, node, def);
    let seed = seed_cost(&mut ctx.world, &ctx.services, &db, site, 1)?;
    let tier = db.facilities[def as usize].tier as usize;
    let nodes = ctx.services.get::<NodeTable>();
    let plot = land_price(&ctx.world, nodes, &db.config, node as usize);
    let cost = db.config.facility_value[tier] + db.config.facility_start_cash[tier] + plot + seed;
    Some((cost, seed))
}

/// A world with the farm's seed only on sale, `units` of it, by a group at the farm's village.
pub(crate) struct Stage {
    pub sim: Simulation,
    pub def: i32,
    pub good: i32,
    pub node: i32,
    pub cell: usize,
    pub seller: Account,
    pub need: i64,
}

pub(crate) fn stage(units: i32) -> Stage {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = seed_type(&db);
    let good = seed_good(&db, def);
    let node = farm_site(ctx, def);
    let cell = reach(ctx, node, def)[0].0;
    clear_shelves(ctx, good);
    let seller = offer(ctx, node, cell, units);
    let need = seed_need(&db, def);
    Stage {
        sim,
        def,
        good,
        node,
        cell,
        seller,
        need,
    }
}

/// Founds the type at `node` for a new group given exactly its cost; the facility and the cost.
fn found(ctx: &mut SimContext, node: i32, def: i32) -> (usize, i64) {
    let (cost, seed) = founding_cost(ctx, node, def).expect("seed in reach");
    let group =
        ctx.world
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, node, -1, cost, false);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let f = found_facility(
        (&mut ctx.world, &mut ctx.events),
        (&db, &ctx.services),
        Founding {
            node,
            group,
            def_index: def,
            cost,
            seed,
        },
    );
    (f, cost)
}

#[test]
fn a_founding_buys_one_runs_seed_from_the_seller_and_the_farm_runs() {
    let mut s = stage(1000);
    let ctx = s.sim.context_mut();
    let price = i64::from(ctx.world.get::<MarketStore>().price[s.cell]);
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, s.good));
    let (_, seed) = founding_cost(ctx, s.node, s.def).unwrap();
    assert_eq!(seed, s.need * price, "own cell: no road charge");
    let (f, cost) = found(ctx, s.node, s.def);
    assert_eq!(held_seed(ctx, f, s.good), s.need);
    assert_eq!(
        i64::from(ctx.world.get::<MarketStore>().owned_by(s.cell, s.seller)),
        1000 - s.need
    );
    let seller = Account::balances(&ctx.world).find(|&(a, _)| a == s.seller);
    assert_eq!(seller.map(|(_, c)| c), Some(s.need * price));
    let tier = ctx.services.database.facilities[s.def as usize].tier as usize;
    let start = ctx.services.database.config.facility_start_cash[tier];
    assert_eq!(ctx.world.get::<FacilityTable>().cash[f], start);
    // The group's coins were made by the test; founding moves coins and goods, makes none.
    assert_eq!(
        ctx.world.get::<GroupTable>().cash[ctx.world.get::<FacilityTable>().group[f] as usize],
        0
    );
    assert_eq!(coins(ctx), coins_before + i128::from(cost));
    assert_eq!(goods(ctx, s.good), goods_before);
    let lots = ctx.world.get::<InputStore>().lots(f, s.good).to_vec();
    s.sim.step().unwrap();
    let ctx = s.sim.context();
    assert_ne!(
        ctx.world.get::<InputStore>().lots(f, s.good),
        lots.as_slice(),
        "the farm used its seed and kept new seed from its harvest"
    );
}

#[test]
fn without_seed_in_reach_the_quote_is_none_and_changes_nothing() {
    // One unit on sale, fewer than one run's seed.
    let mut s = stage(1);
    let before = s.sim.save();
    assert_eq!(founding_cost(s.sim.context_mut(), s.node, s.def), None);
    assert_eq!(s.sim.save(), before, "a quote changes nothing");
}

#[test]
fn a_type_without_seed_quotes_nothing() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = db
        .facilities
        .iter()
        .find(|d| !needs_seed(&db, d.index))
        .expect("a type without seed");
    let site = SeedSite::new_at(&ctx.world, 0, def.index);
    assert_eq!(
        seed_cost(&mut ctx.world, &ctx.services, &db, site, 1),
        Some(0)
    );
}

#[test]
fn bought_seed_survives_save_and_load() {
    let mut s = stage(1000);
    let (f, _) = found(s.sim.context_mut(), s.node, s.def);
    let bytes = s.sim.save();
    let ctx = s.sim.context();
    let db = (*ctx.services.database).clone();
    let map = (*ctx.services.map).clone();
    let loaded = Simulation::load(db, map, &bytes).unwrap();
    let store = |sim: &Simulation| sim.context().world.get::<InputStore>().clone();
    assert_eq!(store(&loaded), store(&s.sim));
    assert_eq!(held_seed(loaded.context(), f, s.good), s.need);
}

/// `data/free`, seed 1, prehistory and one year: every facility with a seed recipe added after the
/// opening holds seed at the end (left to the cloud run, see the seed-founding report).
#[test]
fn free_seed1_year_leaves_no_new_farm_without_seed() {
    use fes_data::{FileDataSource, MapDef};
    let source = FileDataSource::new(fes_core::testing::free_data_dir());
    let db = GameDatabase::load(&source).unwrap();
    let map = MapDef::load(&source).unwrap();
    let paused = crate::SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .unwrap()
        .pause_before_prehistory()
        .unwrap();
    let opening = paused.context().world.get::<FacilityTable>().count();
    let mut sim = paused.resume().unwrap();
    for _ in 0..52 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let db = &ctx.services.database;
    let facilities = ctx.world.get::<FacilityTable>();
    let bare: Vec<usize> = (opening..facilities.count())
        .filter(|&f| facilities.level[f] > 0 && needs_seed(db, facilities.def_index[f]))
        .filter(|&f| {
            let good = seed_good(db, facilities.def_index[f]);
            held_seed(ctx, f, good) == 0
        })
        .collect();
    assert!(bare.is_empty(), "new farms without seed: {bare:?}");
}
