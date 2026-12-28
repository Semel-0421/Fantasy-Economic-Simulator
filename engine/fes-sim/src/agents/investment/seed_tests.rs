//! Investment buys a new farm's first seed, or drops the project while weighing when the seed is
//! not in reach or not paid for (user rule 2026-12-22).
use super::cap_tests::with_investor;
use super::*;
use crate::agents::orders::DemandForecast;
use crate::agents::production::lines::OutputMarkets;
use crate::agents::production::seed::tests::{
    clear_shelves, coins, goods, held_seed, offer, other_at, run_need, stage, Stage,
};
use crate::agents::production::seed::{seed_cost, SeedSite, SeedTaken};
use crate::agents::InputStore;
use crate::economy::MarketStore;
use crate::seasons::crops::StandingCrops;

/// The best new facility at the stage's village for unlimited money, with `seeds`.
fn pick(i: &Investor, node: i32, cash: i64, seeds: &SeedCosts) -> Project {
    let mut best = Project {
        facility: -1,
        def: -1,
        ..Project::default()
    };
    i.weigh_new_facilities(node, -1, cash, false, seeds, &mut best);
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
    make_grain_dear(&mut sim, cell);
    let price = i64::from(sim.world().get::<MarketStore>().price[cell]);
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
        // No other facility stands at the village: convert the first one anywhere, with its
        // seed on sale in its own reach.
        .unwrap_or(0);
    let f_node = ctx.world.get::<FacilityTable>().node[f];
    if f_node != node {
        let cell = crate::agents::production::seed::tests::reach(ctx, f_node, def)[0].0;
        offer(ctx, f_node, cell, 1000);
    }
    let site = SeedSite::of(&ctx.world, f, def, 1);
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
            fee: 0,
        };
        i.repurpose(group, &project);
    });
    let ctx = sim.context();
    let recipe = &db.recipes[db.facilities[def as usize].method(db.era()).recipe];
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

/// Dear grain with planned demand at the stage's village, and where a farm there sells it: the
/// farm is wanted there.
fn make_grain_dear(sim: &mut crate::Simulation, cell: usize) {
    let ctx = sim.context_mut();
    let markets = ctx.world.get::<MarketStore>();
    let good = markets.cell_good[cell];
    let sold_at = OutputMarkets::of(&ctx.services, markets, ctx.world.get());
    let sold = sold_at.find(markets.market_for_cell(cell), fes_core::GoodId(good));
    for cell in [cell, sold.unwrap().1] {
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.price[cell] = markets.good_base_price[good as usize] * 20;
        markets.stock[cell] = 0;
        ctx.world.get_mut::<DemandForecast>().plan[cell] = Fx::ONE.raw();
    }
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
        // The project as weighed on a cash of nothing or more: its seed at the live quote, so
        // only the cash below nothing can refuse it.
        let seed = i
            .seed_quote(SeedSite::of(i.world, f, def, 1))
            .expect("seed in reach");
        assert!(seed > 0);
        let project = Project {
            facility: f as i32,
            def,
            cost: repurpose_cost(&db.facilities[def as usize], &db.config) + seed,
            gain: 1,
            repurpose: true,
            seed,
            fee: 0,
        };
        assert!(
            !i.seed_still_quoted(node, &project),
            "and refused before anything moves"
        );
    });
    assert_eq!(sim.save(), before);
}

/// A change of use to a farm on a cash below nothing (a loaded save) whose seed costs nothing,
/// supplied by `supply` (the facility, the units of one run): it is weighed, taken and seeded
/// with exactly one run, and no coin or unit is made or lost.
fn converts_on_negative_cash(supply: impl FnOnce(&mut crate::context::SimContext, usize, i64)) {
    let Stage {
        mut sim,
        def,
        good,
        node,
        cell,
        seller,
        ..
    } = stage(1000);
    make_grain_dear(&mut sim, cell);
    let db = sim.context().services.database.clone();
    let ctx = sim.context_mut();
    let f = other_at(ctx, node, def);
    let need = run_need(ctx, f, def);
    supply(ctx, f, need);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.repurposable[f] = 1;
    facilities.owner[f] = OWNER_NPC;
    facilities.cash[f] = -100;
    let group = facilities.group[f];
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    with_investor(&mut sim, &db, |i| {
        let seeds = i.seed_costs(node, group, i64::MAX / 4);
        assert_eq!(seeds.uses.get(&(f, def)), Some(&Some(0)), "weighed at 0");
        let project = Project {
            facility: f as i32,
            def,
            cost: repurpose_cost(&db.facilities[def as usize], &db.config),
            gain: 1,
            repurpose: true,
            seed: 0,
            fee: 0,
        };
        assert!(i.seed_still_quoted(node, &project));
        i.repurpose(group, &project);
    });
    let ctx = sim.context();
    assert_eq!(ctx.world.get::<FacilityTable>().def_index[f], def);
    assert_eq!(held_seed(ctx, f, good), need, "one run's seed");
    assert!(
        ctx.world.get::<InputStore>().cap(f, good) >= need,
        "its store may hold it"
    );
    assert_eq!(ctx.world.get::<FacilityTable>().cash[f], -100);
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, seller), 1000, "nothing was bought");
    assert_eq!(markets.owned_by(cell, Account::Facility(f as i32)), 0);
    assert_eq!(coins(ctx), coins_before);
    assert_eq!(goods(ctx, good), goods_before);
}

#[test]
fn negative_cash_with_seed_held_converts_and_keeps_its_seed() {
    converts_on_negative_cash(|ctx, f, need| {
        let good = crate::agents::production::seed::tests::seed_good(
            &ctx.services.database,
            crate::agents::production::seed::tests::seed_type(&ctx.services.database),
        );
        let store = ctx.world.get_mut::<InputStore>();
        store.set_cap(f, good, need);
        assert_eq!(store.add(f, good, need), 0);
    });
}

#[test]
fn negative_cash_with_own_lots_on_the_shelf_converts_and_stores_them() {
    converts_on_negative_cash(|ctx, f, need| {
        let db = ctx.services.database.clone();
        let def = crate::agents::production::seed::tests::seed_type(&db);
        let node = ctx.world.get::<FacilityTable>().node[f];
        let cell = crate::agents::production::seed::tests::reach(ctx, node, def)[0].0;
        let markets = ctx.world.get_mut::<MarketStore>();
        assert!(markets.consign_owned(cell, Account::Facility(f as i32), need as i32));
    });
}

/// `invest` end to end at the stage's village, for a group that is its only investor: with seed
/// on sale and cash for exactly the farm and its seed, the farm is founded and seeded; one coin
/// short, or with no seed on sale (then `wanted` already drops the farm, before its quote), no
/// farm with seed is founded and the next project, if any, is of a type without seed.
#[test]
fn invest_founds_the_seeded_farm_or_falls_back() {
    let run = |short: i64, seedless: bool| {
        let Stage {
            mut sim,
            def,
            good,
            node,
            cell,
            need,
            ..
        } = stage(1000);
        make_grain_dear(&mut sim, cell);
        let db = sim.context().services.database.clone();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<crate::agents::NodeBanks>();
        let nation_node = banks.nation_node(nodes, banks.nation_of(nodes, node));
        let groups = ctx.world.get_mut::<GroupTable>();
        for cash in &mut groups.cash {
            *cash = (*cash).min(0);
        }
        let group = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
        let start = db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
        let farm = with_investor(&mut sim, &db, |i| {
            let seeds = SeedCosts {
                new: [(
                    def,
                    Some(need * i64::from(i.world.get::<MarketStore>().price[cell])),
                )]
                .into(),
                ..SeedCosts::default()
            };
            pick(i, node, i64::MAX / 4, &seeds)
        });
        assert_eq!(farm.def, def, "the farm is the best project");
        let ctx = sim.context_mut();
        if seedless {
            clear_shelves(ctx, good);
        }
        ctx.world.get_mut::<GroupTable>().cash[group as usize] = start + farm.cost - short;
        let rows = ctx.world.get::<FacilityTable>().count();
        let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
        let invested = with_investor(&mut sim, &db, |i| i.invest(node, nation_node)).is_some();
        let ctx = sim.context();
        let facilities = ctx.world.get::<FacilityTable>();
        assert_eq!(coins(ctx), coins_before, "coins");
        assert_eq!(goods(ctx, good), goods_before, "goods");
        let new: Vec<usize> = (rows..facilities.count()).collect();
        if short == 0 && !seedless {
            assert!(invested);
            assert_eq!(new.len(), 1);
            assert_eq!(facilities.def_index[new[0]], def);
            assert_eq!(held_seed(ctx, new[0], good), need);
            assert_eq!(ctx.world.get::<GroupTable>().cash[group as usize], start);
        } else {
            assert!(
                new.iter().all(|&f| facilities.def_index[f] != def),
                "no farm without its seed paid"
            );
            assert!(invested || new.is_empty());
            assert!(new
                .iter()
                .all(|&f| !needs_seed(&db, facilities.def_index[f])));
        }
    };
    run(0, false);
    run(1, false);
    run(0, true);
}

/// `invest` for a group whose own cash is short of the farm and its seed by 500 coins: it raises
/// them in bonds from another group of its nation, seed included, and the farm stands seeded.
#[test]
fn invest_raises_the_seed_in_bonds() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        cell,
        need,
        ..
    } = stage(1000);
    make_grain_dear(&mut sim, cell);
    let db = sim.context().services.database.clone();
    assert!(db.config.company_debt_share.raw() > 0, "groups may borrow");
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<crate::agents::NodeBanks>();
    let nation = banks.nation_of(nodes, node);
    let nation_node = banks.nation_node(nodes, nation);
    let float = ctx.world.get::<PurseState>().node_float.clone();
    let elsewhere = (0..nodes.count() as i32)
        .find(|&n| n != node && n != nation_node && float[n as usize] == float[node as usize])
        .expect("another place of the nation");
    let groups = ctx.world.get_mut::<GroupTable>();
    for cash in &mut groups.cash {
        *cash = (*cash).min(0);
    }
    groups.add(KIND_PRIVATE_ENTERPRISE, elsewhere, -1, 10_000_000, false);
    let group = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
    let start = db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
    let price = i64::from(ctx.world.get::<MarketStore>().price[cell]);
    let rows = ctx.world.get::<FacilityTable>().count();
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let (invested, raised, cost) = with_investor(&mut sim, &db, |i| {
        i.sys.rooms.add_value(group as usize, 10_000_000);
        let seeds = i.seed_costs(node, group, i64::MAX / 4);
        let farm = pick(i, node, i64::MAX / 4, &seeds);
        assert_eq!((farm.def, farm.seed), (def, need * price));
        i.world.get_mut::<GroupTable>().cash[group as usize] = start + farm.cost - 500;
        (i.invest(node, nation_node).is_some(), i.raised, farm.cost)
    });
    assert!(invested, "the bonds cover what its own cash lacks");
    assert!(raised >= 500 && raised < cost, "raised {raised}");
    let ctx = sim.context();
    let facilities = ctx.world.get::<FacilityTable>();
    assert_eq!(facilities.count(), rows + 1);
    assert_eq!(facilities.def_index[rows], def);
    assert_eq!(held_seed(ctx, rows, good), need);
    assert_eq!(
        ctx.world.get::<GroupTable>().cash[group as usize],
        start + raised - 500
    );
    assert_eq!(coins(ctx), coins_before + i128::from(start + cost - 500));
    assert_eq!(goods(ctx, good), goods_before);
}

/// The lead's R-a: a change of use would leave the crop without a route, so it is not weighed
/// before the harvest is in.
#[test]
fn a_facility_with_a_crop_is_offered_no_change_of_use() {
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
    let f = other_at(ctx, node, def);
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.repurposable[f] = 1;
    facilities.owner[f] = OWNER_NPC;
    let group = facilities.group[f];
    let mut offered = |crop: i64| {
        let crops = sim.context_mut().world.get_mut::<StandingCrops>();
        crops.grow(f, 0, crop, None);
        with_investor(&mut sim, &db, |i| {
            let uses = i.seed_costs(node, group, i64::MAX / 4).uses;
            uses.keys().any(|&(facility, _)| facility == f)
        })
    };
    assert!(offered(0), "a bare field may change its use");
    assert!(!offered(1));
}

/// Where the farm sells, a shelf that holds the grain sold until the next harvest is no glut: the
/// farm is still wanted, where without the rule the stock refuses it. Far more than that is a glut.
#[test]
fn grain_kept_for_the_next_harvest_does_not_stop_a_farm() {
    for (keep, extra, wanted) in [(5, 0, true), (0, 0, false), (5, 5200, false)] {
        let Stage {
            mut sim,
            def,
            node,
            good,
            seller,
            ..
        } = stage(1000);
        let ctx = sim.context();
        let sold_at = OutputMarkets::of(&ctx.services, ctx.world.get(), ctx.world.get());
        let (at, cell, _) = sold_at.find(node, fes_core::GoodId(good)).unwrap();
        make_grain_dear(&mut sim, cell);
        let ctx = sim.context_mut();
        let db = std::sync::Arc::make_mut(&mut ctx.services.database);
        db.config.seasons_keep_spoil_permille = keep;
        let weeks = weeks_to_harvest(ctx, at as i32, good);
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.weekly_demand[cell] = 1000;
        assert!(markets.consign_owned(cell, seller, 1000 * weeks + 1000 * extra));
        let db = sim.context().services.database.clone();
        with_investor(&mut sim, &db, |i| {
            let farm = db.starting_recipe(def);
            assert_eq!(
                i.site_at(node).wanted(farm, Fx::ONE),
                wanted,
                "{keep} {extra}"
            );
        });
    }
}

fn weeks_to_harvest(ctx: &SimContext, node: i32, good: i32) -> i32 {
    let base = fes_core::GoodId(good).base_index();
    let calendar = ctx.services.get::<crate::seasons::calendar::Calendar>();
    calendar
        .weeks_to_next_start(node, base, ctx.turn())
        .unwrap()
}

/// The greater gain per coin wins, whatever the size of the two projects.
#[test]
fn a_better_project_wins_at_any_size() {
    for coin in [1, 100, 50_000_000, 1 << 45] {
        let best = Project {
            gain: 10 * coin,
            cost: 20 * coin,
            ..Project::default()
        };
        assert!(best.is_beaten_by(16 * coin, 30 * coin), "{coin}");
        assert!(!best.is_beaten_by(14 * coin, 30 * coin), "{coin}");
        assert!(!best.is_beaten_by(10 * coin, 20 * coin), "{coin}: a tie");
    }
}
