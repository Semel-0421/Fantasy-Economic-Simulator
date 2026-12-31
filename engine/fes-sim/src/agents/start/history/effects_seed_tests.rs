//! A prehistory boom of farms stands only where their seed is in reach, pays for it, and quotes
//! its places together, so two never count the same lots (user rule 2026-12-22).
use super::*;
use crate::agents::investment::right_tests::MineSite;
use crate::agents::production::seed::tests::{
    clear_shelves, coins, goods, held_seed, offer, seed_good, seed_need, seed_type, shared_reach,
    stage, Stage,
};
use crate::agents::start::demand::regions;
use crate::stats::journal_tests::fixture;

fn region_of(ctx: &SimContext, node: i32) -> Region {
    let nodes = ctx.services.get::<NodeTable>();
    regions(nodes)
        .into_iter()
        .find(|r| r.nodes.contains(&node))
        .expect("the village's region")
}

/// The region of `places[0]` narrowed to `places`.
fn only(ctx: &SimContext, places: &[i32]) -> Region {
    Region {
        city: region_of(ctx, places[0]).city,
        nodes: places.to_vec(),
    }
}

#[test]
fn a_farm_boom_prices_the_seed_of_its_place() {
    let Stage {
        mut sim,
        def,
        node,
        need,
        cell,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let region = only(ctx, &[node]);
    let price = i64::from(ctx.world.get::<crate::economy::MarketStore>().price[cell]);
    let def_row = &ctx.services.database.facilities[def as usize];
    let (cost, places) = boom_sites(ctx, &region, def_row, 1, true, -1).expect("one place");
    let (unseeded, plain) = boom_sites(ctx, &region, def_row, 1, false, -1).unwrap();
    assert_eq!((places.clone(), plain), (vec![node], vec![node]));
    assert_eq!(
        cost,
        unseeded + need * price,
        "the seed is part of the cost"
    );
}

#[test]
fn without_seed_a_boom_takes_no_farm() {
    let Stage {
        mut sim,
        def,
        good,
        node,
        ..
    } = stage(1000);
    let ctx = sim.context_mut();
    clear_shelves(ctx, good);
    let region = region_of(ctx, node);
    let def_row = &ctx.services.database.facilities[def as usize];
    assert!(
        boom_sites(ctx, &region, def_row, 1, false, -1).is_some(),
        "it fits"
    );
    assert_eq!(
        boom_sites(ctx, &region, def_row, 1, true, -1),
        None,
        "no seed"
    );
    let db = std::sync::Arc::clone(&ctx.services.database);
    for count in 1..=3 {
        if let Some((_, def, _)) = boom(ctx, &region, count, true) {
            assert!(!needs_seed(&db, def) || seed_good(&db, def) != good);
        }
    }
}

/// Two places reach one cell holding one run's seed: the batch takes one farm, never two; with
/// two runs' seed it takes both.
#[test]
fn a_boom_quotes_shared_lots_once() {
    for runs in [1, 2] {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let db = std::sync::Arc::clone(&ctx.services.database);
        let def = seed_type(&db);
        let (a, b, cell) = shared_reach(ctx, def);
        clear_shelves(ctx, seed_good(&db, def));
        offer(ctx, a, cell, (runs * seed_need(&db, def)) as i32);
        let def_row = &db.facilities[def as usize];
        let region = only(ctx, &[a, b]);
        assert!(boom_sites(ctx, &region, def_row, 1, true, -1).is_some());
        let two = boom_sites(ctx, &region, def_row, 2, true, -1);
        assert_eq!(two.is_some(), runs == 2, "{runs} run(s) on sale");
    }
}

/// End to end on two villages sharing the seed's cell: the boom founds grain farms only, at least
/// `facilities_min` of them, each holding one run's seed, and makes no coin or good.
#[test]
fn an_applied_boom_seeds_every_farm_it_founds() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = seed_type(&db);
    let good = seed_good(&db, def);
    let need = seed_need(&db, def);
    let (a, b, cell) = shared_reach(ctx, def);
    clear_shelves(ctx, good);
    offer(ctx, a, cell, (4 * need) as i32);
    ctx.world
        .get_mut::<GroupTable>()
        .add(KIND_PRIVATE_ENTERPRISE, a, -1, 10_000_000, false);
    let region = only(ctx, &[a, b]);
    let boom_def = *db
        .history_events
        .iter()
        .find(|d| d.kind == HistoryKind::Boom)
        .expect("a boom");
    let (coins_before, goods_before) = (coins(ctx), goods(ctx, good));
    let mut rng = DetRandom::new(7);
    let founded = apply_boom(ctx, &region, &boom_def, &mut rng).expect("the rich group booms");
    assert!(founded.len() >= boom_def.facilities_min as usize);
    let facilities = ctx.world.get::<FacilityTable>();
    for &f in &founded {
        assert_eq!(
            facilities.def_index[f as usize], def,
            "one type, the grain farm"
        );
        assert_eq!(held_seed(ctx, f as usize, good), need);
    }
    assert_eq!(coins(ctx), coins_before);
    assert_eq!(goods(ctx, good), goods_before);
}

/// Should a founding of a plan fail (here the group can pay one farm of two), the rest goes only
/// to the same type for the same group; with no such place it keeps what it founded.
#[test]
fn a_failed_founding_never_mixes_types() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let db = std::sync::Arc::clone(&ctx.services.database);
    let def = seed_type(&db);
    let good = seed_good(&db, def);
    let (a, b, cell) = shared_reach(ctx, def);
    clear_shelves(ctx, good);
    offer(ctx, a, cell, (4 * seed_need(&db, def)) as i32);
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_PRIVATE_ENTERPRISE, a, -1, 0, false);
    let region = only(ctx, &[a, b]);
    let def_row = &db.facilities[def as usize];
    let (one, _) = boom_sites(ctx, &only(ctx, &[a]), def_row, 1, true, -1).expect("one farm at a");
    ctx.world.get_mut::<GroupTable>().cash[group as usize] = one;
    let founded = found_places(ctx, &region, (group, def), vec![a, b]);
    assert_eq!(
        founded.len(),
        1,
        "one paid, the rest found no place it can pay"
    );
    let facilities = ctx.world.get::<FacilityTable>();
    assert_eq!(facilities.def_index[founded[0] as usize], def);
}

/// A boom of mines pays each mine's first right; it stands before the week's work, so the mine
/// digs in the same week, the world's first one included.
#[test]
fn a_boom_of_mines_pays_for_their_rights() {
    for turn in [0, 7] {
        let mut site = MineSite::new();
        site.sim.context_mut().clock_mut().turn = turn;
        let (node, def, fee) = (site.node, site.def, site.fee());
        let group = site.investor(0);
        let ctx = site.sim.context_mut();
        let region = only(ctx, &[node]);
        let def_row = ctx.services.database.facilities[def as usize].clone();
        let (cost, places) = boom_sites(ctx, &region, &def_row, 1, true, -1).expect("one place");
        assert_eq!(cost, site.building() + fee, "the fee is part of the cost");
        for (cash, mines) in [(cost - 1, 0), (cost, 1)] {
            let groups = site.sim.context_mut().world.get_mut::<GroupTable>();
            groups.cash[group as usize] = cash;
            let (founded, paid) = site.paid_by(|site| {
                found_places(
                    site.sim.context_mut(),
                    &region,
                    (group, def),
                    places.clone(),
                )
            });
            assert_eq!((founded.len(), paid), (mines, fee * mines as i64));
            for f in founded {
                site.assert_digs_from(f as usize, turn);
            }
        }
    }
}

#[test]
fn a_boom_in_a_full_village_finds_the_closed_plot() {
    let Stage {
        mut sim, def, node, ..
    } = stage(1000);
    let ctx = sim.context_mut();
    let region = only(ctx, &[node]);
    let n = node as usize;
    let owner = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
    let land = ctx.world.get_mut::<LandState>();
    land.used[n] += 1;
    land.plots[n] = land.used[n] + land.player_plots[n];
    crate::agents::plots::plot_closed(&mut ctx.world, node, Account::Group(owner), -1);
    let def_row = &ctx.services.database.facilities[def as usize];
    assert!(boom_sites(ctx, &region, def_row, 1, true, -1).is_some());
    let full = boom_sites(ctx, &region, def_row, 1, true, -1).unwrap().0;
    let own = boom_sites(ctx, &region, def_row, 1, true, owner).unwrap().0;
    let price = crate::agents::asset_prices::land_price(
        &ctx.world,
        ctx.services.get(),
        &ctx.services.database.config,
        n,
    );
    assert_eq!(full - own, price);
    assert!(boom_sites(ctx, &region, def_row, 2, true, -1).is_none());
}
