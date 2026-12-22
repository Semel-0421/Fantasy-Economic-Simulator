//! Investment buys a new farm's first seed, or drops the project while weighing when the seed is
//! not in reach or not paid for (user rule 2026-12-22).
use super::cap_tests::with_investor;
use super::*;
use crate::agents::production::seed::tests::{coins, goods, held_seed, offer, stage, Stage};
use crate::agents::production::seed::{seed_cost, SeedSite, SeedTaken};

/// The best new facility at the stage's village for unlimited money, with `seeds`.
fn pick(i: &Investor, node: i32, cash: i64, seeds: &SeedCosts) -> Project {
    let mut best = Project {
        facility: -1,
        def: -1,
        ..Project::default()
    };
    i.weigh_new_facilities(node, cash, false, seeds, &mut best);
    best
}

/// The stage's farm, made the village's best project (dear grain, planned demand): its seed is
/// part of its cost, and without seed or one coin short of it the farm drops out while weighed.
#[test]
fn weighing_prices_a_farms_seed_and_drops_it_without_seed() {
    let Stage {
        mut sim,
        def,
        node,
        cell,
        need,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    let base = markets.good_base_price[markets.cell_good[cell] as usize];
    markets.price[cell] = base * 20;
    markets.stock[cell] = 0;
    ctx.world.get_mut::<DemandForecast>().plan[cell] = Fx::ONE.raw();
    let price = i64::from(base * 20);
    let db = sim.context().services.database.clone();
    with_investor(&mut sim, &db, |i| {
        let seeds = i.seed_costs(node, -1, i64::MAX / 4);
        assert_eq!(seeds.new_type(&db, def), Some(need * price));
        let unpriced = SeedCosts {
            new: [(def, Some(0))].into(),
            ..SeedCosts::default()
        };
        let free = pick(i, node, i64::MAX / 4, &unpriced);
        assert_eq!(free.def, def, "dear grain makes the farm the best project");
        let priced = pick(i, node, i64::MAX / 4, &seeds);
        assert_eq!((priced.def, priced.seed), (def, need * price));
        assert_eq!(priced.cost, free.cost + need * price);
        assert_ne!(
            pick(i, node, priced.cost - 1, &seeds).def,
            def,
            "short: out"
        );
        let none = SeedCosts {
            new: [(def, None)].into(),
            ..SeedCosts::default()
        };
        assert_ne!(pick(i, node, i64::MAX / 4, &none).def, def, "no seed: out");
        let unquoted = SeedCosts::default();
        assert_ne!(
            pick(i, node, i64::MAX / 4, &unquoted).def,
            def,
            "not quoted: out"
        );
        assert!(
            i.seed_costs(node, -1, 0).new.is_empty(),
            "no cash: no quote"
        );
    });
}

/// Quotes for new types and for changes of use of the group's facility read the world only.
#[test]
fn seed_costs_leave_the_world_unchanged() {
    let Stage {
        mut sim,
        def,
        node,
        cell,
        ..
    } = stage(1000);
    let db = sim.context().services.database.clone();
    let ctx = sim.context_mut();
    // Dear grain with planned demand: the farm is wanted, as a new type and as a new use.
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = markets.good_base_price[markets.cell_good[cell] as usize] * 20;
    markets.stock[cell] = 0;
    ctx.world.get_mut::<DemandForecast>().plan[cell] = Fx::ONE.raw();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&f| {
            facilities.node[f] == node && facilities.level[f] > 0 && facilities.def_index[f] != def
        })
        .expect("another facility at the village");
    facilities.repurposable[f] = 1;
    facilities.owner[f] = OWNER_NPC;
    let group = facilities.group[f];
    let before = sim.save();
    let quoted = with_investor(&mut sim, &db, |i| {
        let seeds = i.seed_costs(node, group, i64::MAX / 4);
        (seeds.new.len(), seeds.uses.len())
    });
    assert!(
        quoted.0 > 0 && quoted.1 > 0,
        "both kinds quoted: {quoted:?}"
    );
    assert_eq!(sim.save(), before);
}

/// A change of use to a farm: the group pays the seed into the facility, which buys it.
#[test]
fn a_change_of_use_to_a_farm_buys_its_seed() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        cell,
        seller,
        ..
    } = stage(1000);
    let db = sim.context().services.database.clone();
    let ctx = sim.context_mut();
    let facilities = ctx.world.get::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&f| facilities.node[f] == node && facilities.def_index[f] != def)
        .unwrap_or_else(|| {
            // No other facility stands at the village: convert the first one anywhere, with its
            // seed on sale in its own reach.
            0
        });
    let f_node = ctx.world.get::<FacilityTable>().node[f];
    if f_node != node {
        let cell = crate::agents::production::seed::tests::reach(ctx, f_node, def)[0].0;
        offer(ctx, f_node, cell, 1000);
    }
    let site = SeedSite::of(&ctx.world, f, def);
    let mut taken = SeedTaken::new();
    let seed = seed_cost(&ctx.world, &ctx.services, &db, site, &mut taken).expect("seed in reach");
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(0, node, -1, seed, false);
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let price = i64::from(ctx.world.get::<MarketStore>().price[cell]);
    let efficiency = Fx::from_raw(ctx.world.get::<FacilityTable>().efficiency[f]);
    with_investor(&mut sim, &db, |i| {
        let project = Project {
            facility: f as i32,
            def,
            cost: seed,
            gain: 1,
            repurpose: true,
            seed,
        };
        i.repurpose(group, &project);
    });
    let ctx = sim.context();
    let recipe = &db.recipes[db.facilities[def as usize].recipe];
    let line = recipe.inputs.iter().find(|l| l.good.0 == good).unwrap();
    let need = Fx::mul_int_raw(i64::from(line.quantity), efficiency.raw());
    assert!(held_seed(ctx, f, good) >= need, "one run's seed is held");
    assert_eq!(ctx.world.get::<GroupTable>().cash[group as usize], 0);
    assert_eq!(coins(ctx), coins_before);
    assert_eq!(goods(ctx, good), goods_before);
    if f_node == node {
        let paid = Account::balances(&ctx.world).find(|&(a, _)| a == seller);
        assert!(paid.is_some_and(|(_, c)| c > 0 && c % price == 0));
    }
}

/// Dear grain with planned demand at the stage's village: the farm is wanted there.
fn make_grain_dear(sim: &mut crate::Simulation, cell: usize) {
    let ctx = sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = markets.good_base_price[markets.cell_good[cell] as usize] * 20;
    markets.stock[cell] = 0;
    ctx.world.get_mut::<DemandForecast>().plan[cell] = Fx::ONE.raw();
}

/// A group whose cash is exactly the farm's cost before seed still has its seed quoted; one
/// coin less, not.
#[test]
fn a_seed_is_quoted_at_exact_cash() {
    let Stage {
        mut sim,
        def,
        node,
        cell,
        ..
    } = stage(1000);
    make_grain_dear(&mut sim, cell);
    let db = sim.context().services.database.clone();
    with_investor(&mut sim, &db, |i| {
        let config = &db.config;
        let tier = db.facilities[def as usize].tier as usize;
        let plot = land_price(i.world, i.nodes, config, node as usize);
        let cost = config.facility_value[tier] + config.facility_start_cash[tier] + plot;
        assert!(
            i.seed_costs(node, -1, cost).new.contains_key(&def),
            "exact cash"
        );
        assert!(
            !i.seed_costs(node, -1, cost - 1).new.contains_key(&def),
            "one short"
        );
    });
}

/// A change of use to a farm on a facility whose cash is below nothing (a loaded save) is not
/// taken: the seed's coins would not buy the seed. Nothing changes.
#[test]
fn a_change_of_use_on_negative_cash_is_not_taken() {
    let Stage {
        mut sim,
        def,
        node,
        cell,
        ..
    } = stage(1000);
    make_grain_dear(&mut sim, cell);
    let db = sim.context().services.database.clone();
    let ctx = sim.context_mut();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&f| {
            facilities.node[f] == node && facilities.level[f] > 0 && facilities.def_index[f] != def
        })
        .expect("another facility at the village");
    facilities.repurposable[f] = 1;
    facilities.owner[f] = OWNER_NPC;
    facilities.cash[f] = -100;
    let group = facilities.group[f];
    let before = sim.save();
    with_investor(&mut sim, &db, |i| {
        let seeds = i.seed_costs(node, group, i64::MAX / 4);
        assert_eq!(seeds.uses.get(&(f, def)), Some(&None), "out while weighed");
        let project = Project {
            facility: f as i32,
            def,
            cost: 1,
            gain: 1,
            repurpose: true,
            seed: 1,
        };
        assert!(
            !i.seed_still_quoted(node, &project),
            "and refused before anything moves"
        );
    });
    assert_eq!(sim.save(), before);
}
