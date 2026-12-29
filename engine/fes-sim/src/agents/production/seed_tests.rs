//! A founder buys the first seed from goods on sale in reach (user rule 2026-12-22). Shared
//! set-ups for the paths that found or convert facilities live here too.
use super::*;
use crate::agents::asset_prices::land_price;
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::investment::{found_facility, founding_cost as group_cost, may_stand, Founding};
use crate::agents::plots::Plot;
use crate::agents::production::lines::input_grades;
use crate::agents::production::FacilityDemand;
use crate::agents::ProductionSystem;
use crate::agents::{InputStore, LandState};
use crate::context::SimContext;
use crate::seasons::crops::StandingCrops;
use crate::stats::journal_tests::fixture;
use crate::Simulation;
use crate::System;
use fes_core::{DetRandom, GoodId, IndustryTier};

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
    let recipe = &db.recipes[db.facilities[def as usize].method(db.era()).recipe];
    let line = recipe.inputs.iter().find(|l| is_seed(recipe, l));
    line.expect("a seed line").good.0
}

/// One run's seed of a new facility of the type (level one, efficiency one).
pub(crate) fn seed_need(db: &GameDatabase, def: i32) -> i64 {
    let recipe = &db.recipes[db.facilities[def as usize].method(db.era()).recipe];
    let line = recipe.inputs.iter().find(|l| is_seed(recipe, l)).unwrap();
    Fx::mul_int_raw(i64::from(line.quantity), Fx::ONE.raw())
}

/// The cells a new facility of `def` at `node` buys its seed from, nearest first.
pub(crate) fn reach(ctx: &SimContext, node: i32, def: i32) -> Vec<(usize, i32)> {
    let good = GoodId(seed_good(&ctx.services.database, def));
    let sources = input_sources(
        ctx.services.get::<NodeTable>(),
        ctx.world.get::<MarketStore>(),
        ctx.services.get::<RoadDistances>(),
        node,
        good,
    );
    sources.into_iter().map(|(_, c, haul)| (c, haul)).collect()
}

/// Two places where the type may stand on a free plot whose reach shares a cell: the places
/// and the cell.
pub(crate) fn shared_reach(ctx: &SimContext, def: i32) -> (i32, i32, usize) {
    let db = &ctx.services.database;
    let nodes = ctx.services.get::<NodeTable>();
    let land = ctx.world.get::<LandState>();
    let fits: Vec<(i32, Vec<(usize, i32)>)> = (0..nodes.count() as i32)
        .filter(|&n| may_stand(&db.facilities[def as usize], nodes, n) && land.free(n as usize) > 0)
        .map(|n| (n, reach(ctx, n, def)))
        .collect();
    for (i, (a, ra)) in fits.iter().enumerate() {
        for (b, rb) in &fits[i + 1..] {
            if let Some(&(c, _)) = ra.iter().find(|(c, _)| rb.iter().any(|(d, _)| d == c)) {
                return (*a, *b, c);
            }
        }
    }
    panic!("two places sharing a seed cell")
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
    let site = SeedSite::new_at(&ctx.world, node, def, 1);
    let seed = seed_cost(&ctx.world, &ctx.services, &db, site, &mut SeedTaken::new())?;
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
    stage_in(fixture(), units)
}

pub(crate) fn stage_in(mut sim: Simulation, units: i32) -> Stage {
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = seed_type(&db);
    let good = seed_good(&db, def);
    let node = farm_site(ctx, def);
    let cell = reach(ctx, node, def)[0].0;
    clear_shelves(ctx, good);
    // No field holds a crop, so any facility may change its use.
    *ctx.world.get_mut::<StandingCrops>() = Default::default();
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

/// The type at `node` for `group`: the building, the plot and the start cash, seed not included.
fn project(ctx: &SimContext, node: i32, def: i32, group: i32) -> Founding {
    let db = &ctx.services.database;
    let tier = db.facilities[def as usize].tier as usize;
    let nodes = ctx.services.get::<NodeTable>();
    let price = land_price(&ctx.world, nodes, &db.config, node as usize);
    Founding {
        node,
        group,
        def_index: def,
        method: db.facilities[def as usize].method(db.era()),
        equipped: true,
        plot: Plot::Town { price },
        cost: db.config.facility_value[tier] + db.config.facility_start_cash[tier],
        opens: ctx.turn() + 1,
    }
}

/// A new family group at `node` holding `cash`.
fn group_at(ctx: &mut SimContext, node: i32, cash: i64) -> i32 {
    ctx.world
        .get_mut::<GroupTable>()
        .add(KIND_PRIVATE_ENTERPRISE, node, -1, cash, false)
}

/// `found_facility` for `group`.
fn found_for(ctx: &mut SimContext, node: i32, def: i32, group: i32) -> Option<usize> {
    let db = std::sync::Arc::clone(&ctx.services.database);
    let founding = project(ctx, node, def, group);
    found_facility(
        (&mut ctx.world, &mut ctx.events),
        (&db, &ctx.services),
        founding,
    )
}

/// Founds the type at `node` for a new group given exactly its cost; the facility and the cost.
fn found(ctx: &mut SimContext, node: i32, def: i32) -> (usize, i64) {
    let group = group_at(ctx, node, 0);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let (cost, _) = group_cost(
        &ctx.world,
        (&db, &ctx.services),
        &project(ctx, node, def, group),
    )
    .expect("seed in reach");
    ctx.world.get_mut::<GroupTable>().cash[group as usize] = cost;
    let f = found_for(ctx, node, def, group).expect("the group pays for it");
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
    let site = SeedSite::new_at(&ctx.world, 0, def.index, 1);
    assert_eq!(
        seed_cost(&ctx.world, &ctx.services, &db, site, &mut SeedTaken::new()),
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

#[test]
fn a_founding_without_seed_or_money_changes_nothing() {
    let mut s = stage(1);
    let ctx = s.sim.context_mut();
    let rich = group_at(ctx, s.node, i64::MAX / 4);
    let before = s.sim.save();
    let ctx = s.sim.context_mut();
    assert_eq!(
        found_for(ctx, s.node, s.def, rich),
        None,
        "no seed in reach"
    );
    assert_eq!(s.sim.save(), before);
    let mut s = stage(1000);
    let ctx = s.sim.context_mut();
    let group = group_at(ctx, s.node, 0);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let (cost, _) = group_cost(
        &ctx.world,
        (&db, &ctx.services),
        &project(ctx, s.node, s.def, group),
    )
    .unwrap();
    ctx.world.get_mut::<GroupTable>().cash[group as usize] = cost - 1;
    let before = s.sim.save();
    let ctx = s.sim.context_mut();
    assert_eq!(found_for(ctx, s.node, s.def, group), None, "one coin short");
    assert_eq!(s.sim.save(), before);
}

/// Random shelves in reach and random money around the cost: a founding either buys exactly one
/// run's seed for exactly its quote, moving coins and goods and making none, or changes nothing.
#[test]
fn a_founding_moves_its_quote_or_nothing_on_random_shelves() {
    for case in 0..8 {
        let mut rng = DetRandom::new(case);
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let db = std::sync::Arc::clone(&ctx.services.database);
        let def = seed_type(&db);
        let good = seed_good(&db, def);
        let need = seed_need(&db, def);
        let node = farm_site(ctx, def);
        let cells = reach(ctx, node, def);
        clear_shelves(ctx, good);
        for _ in 0..rng.next_int_range(1, 4) {
            let (cell, _) = cells[rng.next_int(cells.len() as i32) as usize];
            offer(ctx, node, cell, rng.next_int_range(1, need as i32));
        }
        let group = group_at(ctx, node, 0);
        let founding = project(ctx, node, def, group);
        let quote = group_cost(&ctx.world, (&db, &ctx.services), &founding);
        let cash = quote.map_or(i64::MAX / 4, |(total, _)| {
            total + i64::from(rng.next_int_range(-2, 3))
        });
        ctx.world.get_mut::<GroupTable>().cash[group as usize] = cash;
        let (coins_before, goods_before, before) = (coins(ctx), goods(ctx, good), sim.save());
        let ctx = sim.context_mut();
        let f = found_for(ctx, node, def, group);
        match (quote, f) {
            (Some((total, _)), Some(f)) => {
                assert!(cash >= total, "case {case}");
                assert_eq!(held_seed(ctx, f, good), need, "case {case}: one run");
                let groups = ctx.world.get::<GroupTable>();
                assert_eq!(
                    groups.cash[group as usize],
                    cash - total,
                    "case {case}: the quote"
                );
                let tier = db.facilities[def as usize].tier as usize;
                let start = db.config.facility_start_cash[tier];
                assert_eq!(
                    ctx.world.get::<FacilityTable>().cash[f],
                    start,
                    "case {case}"
                );
                assert_eq!(coins(ctx), coins_before, "case {case}: coins");
                assert_eq!(goods(ctx, good), goods_before, "case {case}: goods");
            }
            (quote, None) => {
                assert!(quote.is_none_or(|(total, _)| cash < total), "case {case}");
                assert_eq!(sim.save(), before, "case {case}: nothing changes");
            }
            (None, Some(_)) => panic!("case {case}: founded without seed in reach"),
        }
    }
}

/// Two places sharing a seed cell with random units on it: the batch quote counts each lot once,
/// and the two foundings buy no unit twice.
#[test]
fn two_foundings_on_one_market_never_buy_the_same_lot() {
    for case in 0..6 {
        let mut rng = DetRandom::new(100 + case);
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let db = std::sync::Arc::clone(&ctx.services.database);
        let def = seed_type(&db);
        let good = seed_good(&db, def);
        let need = seed_need(&db, def);
        let (a, b, cell) = shared_reach(ctx, def);
        clear_shelves(ctx, good);
        let units = rng.next_int_range(need as i32, 2 * need as i32 + 2);
        let seller = offer(ctx, a, cell, units);
        let mut taken = SeedTaken::new();
        let mut quote = |node| {
            let site = SeedSite::new_at(&ctx.world, node, def, 1);
            seed_cost(&ctx.world, &ctx.services, &db, site, &mut taken)
        };
        let (qa, qb) = (quote(a), quote(b));
        let both = i64::from(units) >= 2 * need;
        assert!(qa.is_some(), "case {case}");
        assert_eq!(
            qb.is_some(),
            both,
            "case {case}: the batch counts the lots once"
        );
        let goods_before = goods(ctx, good);
        let ga = group_at(ctx, a, i64::MAX / 4);
        let gb = group_at(ctx, b, i64::MAX / 4);
        let fa = found_for(ctx, a, def, ga).expect("the first stands");
        let fb = found_for(ctx, b, def, gb);
        assert_eq!(fb.is_some(), both, "case {case}");
        let founded = 1 + i64::from(fb.is_some());
        let held = held_seed(ctx, fa, good) + fb.map_or(0, |f| held_seed(ctx, f, good));
        assert_eq!(held, founded * need, "case {case}");
        let left = i64::from(ctx.world.get::<MarketStore>().owned_by(cell, seller));
        assert_eq!(
            left,
            i64::from(units) - held,
            "case {case}: each unit sold once"
        );
        assert_eq!(goods(ctx, good), goods_before, "case {case}");
    }
}

/// `buy_seed` fills a facility to one run at its own level: a farm grown to level two buys what
/// the second level adds, for its quote.
#[test]
fn a_purchase_is_quoted_and_bought_at_the_facilitys_level() {
    let mut s = stage(1000);
    let ctx = s.sim.context_mut();
    let (f, _) = found(ctx, s.node, s.def);
    ctx.world.get_mut::<FacilityTable>().level[f] = 2;
    ctx.world.get_mut::<FacilityTable>().cash[f] = i64::MAX / 4;
    let db = std::sync::Arc::clone(&ctx.services.database);
    let bonus = db.config.facility_expansion_bonus.raw();
    let recipe = &db.recipes[db.facilities[s.def as usize].method(db.era()).recipe];
    let line = recipe.inputs.iter().find(|l| is_seed(recipe, l)).unwrap();
    let two = Fx::mul_int_raw(
        i64::from(line.quantity),
        capacity_output(Fx::ONE.raw(), 2, bonus).raw(),
    );
    let site = SeedSite::standing(&ctx.world, f);
    let quote = seed_cost(&ctx.world, &ctx.services, &db, site, &mut SeedTaken::new()).unwrap();
    let price = i64::from(ctx.world.get::<MarketStore>().price[s.cell]);
    assert_eq!(quote, (two - s.need) * price);
    assert_eq!(buy_seed(&mut ctx.world, &ctx.services, &db, f), Some(quote));
    assert_eq!(held_seed(ctx, f, s.good), two);
}

/// A shared ledger is for new sites only: an existing facility's own lots are not in it.
#[test]
#[should_panic(expected = "a shared seed ledger is for new sites only")]
fn a_shared_ledger_refuses_an_existing_facility() {
    let mut s = stage(1000);
    let ctx = s.sim.context_mut();
    let (f, _) = found(ctx, s.node, s.def);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let mut taken = SeedTaken::from([(s.cell, 1)]);
    let site = SeedSite::of(&ctx.world, f, s.def, 1);
    let _ = seed_cost(&ctx.world, &ctx.services, &db, site, &mut taken);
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
    let new_farms = (opening..facilities.count())
        .filter(|&f| needs_seed(db, facilities.def_index[f]))
        .count();
    assert!(
        new_farms > 0,
        "the year founded a farm with seed, so the check means something"
    );
    assert!(bare.is_empty(), "new farms without seed: {bare:?}");
}

/// One run's seed of facility `f` once it stands as `def` at level one, at its own efficiency.
pub(crate) fn run_need(ctx: &SimContext, f: usize, def: i32) -> i64 {
    let db = &ctx.services.database;
    let recipe = &db.recipes[db.facilities[def as usize].method(db.era()).recipe];
    let line = recipe.inputs.iter().find(|l| is_seed(recipe, l)).unwrap();
    let site = SeedSite::of(&ctx.world, f, def, 1);
    let bonus = db.config.facility_expansion_bonus.raw();
    Fx::mul_int_raw(
        i64::from(line.quantity),
        capacity_output(site.efficiency.raw(), 1, bonus).raw(),
    )
}

/// A standing facility of another type at the stage's village.
pub(crate) fn other_at(ctx: &SimContext, node: i32, def: i32) -> usize {
    let facilities = ctx.world.get::<FacilityTable>();
    (0..facilities.count())
        .find(|&f| {
            facilities.node[f] == node && facilities.level[f] > 0 && facilities.def_index[f] != def
        })
        .expect("another facility at the village")
}

/// Seed on sale only over a road: the quote and the purchase pay the seller the price and the
/// road its charge, and the lot in the store carries both as its cost.
#[test]
fn seed_over_a_road_pays_the_road_and_carries_it_in_its_cost() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = seed_type(&db);
    let good = seed_good(&db, def);
    let need = seed_need(&db, def);
    let nodes = ctx.services.get::<NodeTable>();
    let land = ctx.world.get::<LandState>();
    let (node, cell, haul) = (0..nodes.count() as i32)
        .filter(|&n| may_stand(&db.facilities[def as usize], nodes, n) && land.free(n as usize) > 0)
        .find_map(|n| {
            let far = reach(ctx, n, def).into_iter().find(|&(_, haul)| haul > 0);
            far.map(|(cell, haul)| (n, cell, i64::from(haul)))
        })
        .expect("a village that buys over a road");
    clear_shelves(ctx, good);
    let seller = offer(ctx, node, cell, 1000);
    let price = i64::from(ctx.world.get::<MarketStore>().price[cell]);
    let (_, seed) = founding_cost(ctx, node, def).unwrap();
    assert_eq!(seed, need * (price + haul), "the road is in the quote");
    let households = |ctx: &SimContext| -> i64 {
        Account::balances(&ctx.world)
            .filter(|(a, _)| matches!(a, Account::Households(_)))
            .map(|(_, c)| c)
            .sum()
    };
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let households_before = households(ctx);
    let (f, cost) = found(ctx, node, def);
    assert_eq!(held_seed(ctx, f, good), need);
    let paid = Account::balances(&ctx.world).find(|&(a, _)| a == seller);
    assert_eq!(paid.map(|(_, c)| c), Some(need * price), "the seller");
    let tier = db.facilities[def as usize].tier as usize;
    assert_eq!(
        ctx.world.get::<FacilityTable>().cash[f],
        db.config.facility_start_cash[tier],
        "the seed money paid the seller and the road, no more"
    );
    assert_eq!(coins(ctx), coins_before + i128::from(cost));
    assert_eq!(goods(ctx, good), goods_before);
    let store = ctx.world.get::<InputStore>();
    let lots: Vec<_> = input_grades(good)
        .iter()
        .flat_map(|&g| store.lots(f, g).to_vec())
        .collect();
    let book: i64 = lots.iter().map(|lot| lot.basis.expect("a cost").book).sum();
    assert_eq!(book, need * (price + haul), "the lot's cost holds the road");
    let group = ctx.world.get::<FacilityTable>().group[f];
    for lot in &lots {
        let basis = lot.basis.unwrap();
        assert_eq!(basis.group, Some((group, basis.book)), "the group's cost");
        assert_eq!(basis.tax, None, "its tax cost is its cost");
    }
    // The same founding with the seed on a cell without a road pays the households less by
    // exactly the road's charge: the road is paid to them, once.
    let with_road = households(ctx) - households_before;
    let mut twin = fixture();
    let t = twin.context_mut();
    clear_shelves(t, good);
    let near = reach(t, node, def)
        .into_iter()
        .find(|&(_, haul)| haul == 0)
        .expect("a cell without a road");
    offer(t, node, near.0, 1000);
    let twin_before = households(t);
    found(t, node, def);
    assert_eq!(with_road - (households(t) - twin_before), need * haul);
}

/// A recipe with two seed lines of one good: the second line's quote does not count the
/// facility's own lots the first line took.
#[test]
fn two_seed_lines_of_one_good_count_own_lots_once() {
    let mut s = stage(1000);
    let ctx = s.sim.context_mut();
    let mut db = (*ctx.services.database).clone();
    let recipe = db.facilities[s.def as usize].method(db.era()).recipe;
    let line = *db.recipes[recipe]
        .inputs
        .iter()
        .find(|l| l.good.0 == s.good)
        .unwrap();
    db.recipes[recipe].inputs.push(line);
    let f = other_at(ctx, s.node, s.def);
    let need = run_need(ctx, f, s.def);
    let own = Account::Facility(f as i32);
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(s.cell, own, need as i32));
    let price = i64::from(markets.price[s.cell]);
    let site = SeedSite::of(&ctx.world, f, s.def, 1);
    let quote = seed_cost(&ctx.world, &ctx.services, &db, site, &mut SeedTaken::new());
    assert_eq!(
        quote,
        Some(need * price),
        "one line from its own lots, one bought"
    );
}

/// The player's farm (user rule 2026-12-22): no seed comes with a change of use. The player
/// consigns grain at the farm's market and pays cash into the farm, and the farm's week buys the
/// player's lot as any seller's.
#[test]
fn a_players_farm_buys_the_seed_the_player_put_on_sale() {
    use crate::agents::cargo::{CargoTable, PLAYER_CART};
    use crate::agents::facilities::OWNER_PLAYER;
    use crate::agents::player::PlayerState;
    use crate::commands::facility::{MoveFacilityCash, RepurposeFacility};
    use crate::commands::trade::ConsignGoods;
    use crate::commands::{Command, CommandResult};
    let mut s = stage(1);
    let ctx = s.sim.context_mut();
    clear_shelves(ctx, s.good);
    let db = std::sync::Arc::clone(&ctx.services.database);
    let f = other_at(ctx, s.node, s.def);
    let need = run_need(ctx, f, s.def);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.owner[f] = OWNER_PLAYER;
    facilities.repurposable[f] = 1;
    let continent = ctx.services.get::<NodeTable>().continent[s.node as usize];
    let market = ctx.world.get::<MarketStore>();
    assert_eq!(
        market.try_find_cell(s.node as usize, s.good),
        Some(s.cell),
        "the village trades the seed on the farm's first cell"
    );
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = s.node;
    player.coins[continent as usize] = 1_000_000;
    let units = 4 * need as i32;
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, s.good, units);
    let run = |ctx: &mut SimContext, command: &dyn Command| {
        assert_eq!(command.validate(ctx), CommandResult::Ok, "{command:?}");
        command.apply(ctx);
    };
    let change = RepurposeFacility {
        facility: f as i32,
        def_key: db.facilities[s.def as usize].key.clone(),
    };
    run(ctx, &change);
    assert_eq!(
        held_seed(ctx, f, s.good),
        0,
        "no seed comes with the change"
    );
    run(
        ctx,
        &ConsignGoods {
            good: s.good,
            quantity: units,
        },
    );
    let seller = Account::Player(continent);
    let on_sale = ctx.world.get::<MarketStore>().owned_by(s.cell, seller);
    assert_eq!(on_sale, units);
    let cash = MoveFacilityCash {
        facility: f as i32,
        amount: 100_000,
    };
    run(ctx, &cash);
    s.sim.step().unwrap();
    let ctx = s.sim.context();
    let left = ctx.world.get::<MarketStore>().owned_by(s.cell, seller);
    assert!(left < units, "the farm bought the player's grain");
    let crop = ctx.world.get::<StandingCrops>();
    assert!(crop.lines(f)[0].growing > 0, "and sowed it");
}

/// Seasons design K13: a farm out of seed that finds none loses the week's growth, not its crop
/// or its season. It is short of an input, so the dealers see what it lacks, and it grows again in
/// the week seed is on sale.
#[test]
fn a_farm_without_seed_shows_its_lack_and_grows_again_once_seed_is_on_sale() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = seed_type(&db);
    let good = seed_good(&db, def);
    let facilities = ctx.world.get::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&f| facilities.def_index[f] == def && facilities.level[f] > 0)
        .expect("a farm");
    let node = facilities.node[f];
    let growing = |ctx: &SimContext| -> i64 {
        let lines = ctx.world.get::<StandingCrops>().lines(f);
        lines.iter().map(|line| line.growing).sum()
    };
    let mut week = |units: i32| {
        clear_shelves(ctx, good);
        let store = ctx.world.get_mut::<InputStore>();
        for grade in input_grades(good) {
            store.take(f, grade, i64::MAX);
        }
        ctx.world.get_mut::<FacilityTable>().cash[f] = 1_000_000;
        let cell = reach(ctx, node, def)[0].0;
        if units > 0 {
            offer(ctx, node, cell, units);
        }
        let before = growing(ctx);
        ProductionSystem.execute(ctx).unwrap();
        let demand = ctx.services.get::<FacilityDemand>();
        let lacked: i64 = demand.cells().map(|cell| demand.lacked(cell)).sum();
        (growing(ctx) - before, lacked)
    };
    let (grown, lacked) = week(0);
    assert_eq!(grown, 0);
    assert!(lacked > 0, "the lack is on the market's books");
    let (grown, _) = week(1_000_000);
    assert!(grown > 0);
}
