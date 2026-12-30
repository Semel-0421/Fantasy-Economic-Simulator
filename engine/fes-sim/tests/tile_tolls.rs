//! Gates on the tiles: a toll where a road enters a region and at every landing, a licence at each
//! border post (tile territory, spec 7.5 and 9 "Gate").
use crate::common::on_tiles::{build, load};
use fes_core::testing::fullscale_data_dir;
use fes_core::{Fx, WorldLevel};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::money_ledger::state_account;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::LicenseTable;
use fes_sim::commands::travel::{cargo_may_leave, trade_licenses_needed, try_quote, Travel};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{
    build_nodes, LandSource, Levy, NodeBanks, NodeTable, NodeTolls, RegionDanger, RouteTable,
    SettlementLand, TileHolders, TileRoads, Way,
};
use fes_sim::{Command, CommandResult, Simulation};
use std::collections::BTreeMap;

/// The nodes and the routes of the large set at the start.
fn large_map() -> (NodeTable, RouteTable) {
    let (db, map) = load(fullscale_data_dir());
    let config = &db.config;
    let nodes = build_nodes(&map, config).unwrap();
    let tiles = map.tiles.as_ref().unwrap();
    let columns = tiles.land.as_ref().unwrap();
    let source = LandSource {
        map: &map,
        tiles,
        nodes: &nodes,
        config,
        holders: &TileHolders::new(columns, &nodes).unwrap(),
        land: &SettlementLand::new(tiles, &nodes, config),
        danger: &RegionDanger::new(&map, &nodes, config).unwrap(),
    };
    let tables = source
        .build(&TileRoads::new(columns).counted(), &[])
        .unwrap();
    (nodes, tables.routes)
}

fn nation(nodes: &NodeTable, node: i32) -> i32 {
    nodes.ancestor_at(node, WorldLevel::Nation)
}

/// The regions whose toll a route owes, in order, and the settlement that asks its surcharge.
fn owed(nodes: &NodeTable, levies: impl Iterator<Item = Levy>) -> (Vec<i32>, Vec<i32>) {
    let (mut tolls, mut surcharges) = (Vec::new(), Vec::new());
    for levy in levies {
        tolls.extend(levy.toll);
        surcharges.extend(levy.surcharge);
        if let Some(region) = levy.toll {
            assert_eq!(nodes.level_of(region), WorldLevel::Region);
            assert_eq!(levy.market, nodes.core[region as usize]);
        }
    }
    (tolls, surcharges)
}

#[test]
fn a_way_owes_a_toll_at_each_gate_and_a_landing_at_its_port() {
    let (nodes, routes) = large_map();
    let region = |node| nodes.ancestor_at(node, WorldLevel::Region);
    let (mut within, mut trails) = (0, 0);
    for r in 0..routes.count() {
        let to = routes.to[r];
        let (tolls, surcharges) = owed(&nodes, routes.levies(r));
        let Some(entry) = routes.entry(r) else {
            assert_eq!((tolls, surcharges), (vec![region(to)], vec![to]));
            continue;
        };
        let gates: Vec<i32> = entry.gates.iter().map(|gate| gate.region).collect();
        assert_eq!(tolls, gates);
        assert_eq!(surcharges.len(), usize::from(entry.arrives_by_road));
        assert!(!entry.road || entry.arrives_by_road);
        within += i32::from(entry.road && gates.is_empty());
        trails += i32::from(gates.is_empty() && region(entry.from) != region(to));
    }
    assert!(within > 0, "roads inside a region are free");
    assert!(trails > 0, "open ground into a region is free");
}

#[test]
fn each_border_post_asks_the_licence_of_the_nation_left() {
    let (nodes, routes) = large_map();
    let (mut through, mut back, mut open) = (0, 0, 0);
    for r in 0..routes.count() {
        let (from, to) = (routes.from[r], routes.to[r]);
        let posts: Vec<i32> = routes.border_posts(&nodes, r).collect();
        let crosses = nation(&nodes, from) != nation(&nodes, to);
        if routes.is_water(r) {
            assert_eq!(posts, vec![nation(&nodes, from); usize::from(crosses)]);
            continue;
        }
        let same_coin = trade_licenses_needed(&nodes, &routes, r).map(|(_, nation)| nation);
        assert_eq!(same_coin.collect::<Vec<_>>(), posts);
        if routes.entry(r).unwrap().road && crosses {
            assert_eq!(posts.first(), Some(&nation(&nodes, from)));
        }
        through += i32::from(posts.len() > 1);
        back += i32::from(!posts.is_empty() && !crosses);
        open += i32::from(posts.is_empty() && crosses);
    }
    assert!(through > 0 && back > 0 && open > 0);
}

/// The player at the start of `route` with money and 10 units of every good its gates trade.
fn set_out(sim: &mut Simulation, route: usize) {
    let ctx = sim.context_mut();
    let routes = ctx.services.get::<RouteTable>();
    let from = routes.from[route];
    let markets = ctx.world.get::<MarketStore>();
    let mut goods = Vec::new();
    for levy in routes.levies(route) {
        let start = markets.market_cell_start[levy.market as usize] as usize;
        let count = markets.market_cell_count[levy.market as usize] as usize;
        goods.extend(&markets.cell_good[start..start + count.min(3)]);
    }
    goods.sort_unstable();
    goods.dedup();
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = from;
    player.travel_destination = -1;
    player.coins.fill(1_000_000_000);
    let cargo = ctx.world.get_mut::<CargoTable>();
    for (good, _) in cargo.collect(PLAYER_CART) {
        cargo.change(PLAYER_CART, good, -cargo.quantity_of(PLAYER_CART, good));
    }
    for good in goods {
        cargo.change(PLAYER_CART, good, 1);
    }
}

/// What the cart owes on `route` by the rule, for the account of each nation.
fn due(sim: &Simulation, route: usize) -> BTreeMap<String, i64> {
    let services = &sim.context().services;
    let (nodes, rates) = (services.get::<NodeTable>(), services.get::<NodeTolls>());
    let markets = sim.world().get::<MarketStore>();
    let mut due = BTreeMap::new();
    for gate in &services.get::<RouteTable>().entry(route).unwrap().gates {
        let core = nodes.core[gate.region as usize];
        let account = state_account(nodes, services.get::<NodeBanks>(), core);
        for (good, quantity) in sim.world().get::<CargoTable>().collect(PLAYER_CART) {
            let cell =
                fes_sim::agents::production::lines::find_nearest_market(nodes, markets, core, good);
            let price = cell.map_or(0, |(_, cell)| markets.price[cell]);
            let rate = Fx::from_raw(rates.tariff[gate.region as usize]);
            *due.entry(format!("{account:?}")).or_insert(0) +=
                rate.mul_int(i64::from(quantity) * i64::from(price));
        }
    }
    due
}

#[test]
fn a_trip_pays_each_nation_its_own_toll_and_needs_each_licence() {
    let mut sim = build(fullscale_data_dir());
    let (nodes, routes) = {
        let services = &sim.context().services;
        (
            services.get::<NodeTable>().clone(),
            services.get::<RouteTable>().clone(),
        )
    };
    let gates = |r: usize| routes.entry(r).map_or(&[][..], |entry| &entry.gates);
    let route = (0..routes.count())
        .find(|&r| {
            let mut nations: Vec<i32> = gates(r).iter().map(|g| nation(&nodes, g.region)).collect();
            nations.dedup();
            nations.len() > 1 && routes.border_posts(&nodes, r).count() > 1
        })
        .expect("a way through two nations");
    set_out(&mut sim, route);
    // The surcharge of the settlement at the end is another levy.
    let surcharge = &mut sim.context_mut().services.get_mut::<NodeTolls>();
    surcharge.specialty_surcharge.fill(0);

    let posts: Vec<(i32, i32)> = trade_licenses_needed(&nodes, &routes, route).collect();
    for (kind, nation) in posts {
        assert!(!cargo_may_leave(sim.context(), route));
        let turn = sim.context().turn();
        let licences = sim.context_mut().world.get_mut::<LicenseTable>();
        licences.extend(kind, nation, turn + 52);
    }
    assert!(cargo_may_leave(sim.context(), route));

    let due = due(&sim, route);
    assert!(due.len() > 1 && due.values().all(|&toll| toll > 0));
    let destination = routes.to[route];
    let quote = try_quote(sim.context(), destination, Some(Way::Land), false, false).unwrap();
    assert_eq!(quote.toll, due.values().sum::<i64>());
    let travel = Travel {
        destination,
        way: Some(Way::Land),
        guards: false,
        insurance: false,
    };
    let before = sim.world().journal.records().len();
    assert_eq!(travel.validate(sim.context()), CommandResult::Ok);
    travel.apply(sim.context_mut());
    let mut paid = BTreeMap::new();
    for record in &sim.world().journal.records()[before..] {
        if record.kind == TransferKind::RoadToll && matches!(record.payer, Account::Player(_)) {
            *paid.entry(format!("{:?}", record.payee)).or_insert(0) += record.amount;
        }
    }
    assert_eq!(paid, due);

    a_pair_with_a_road_and_a_sea_lane_gives_the_way_asked_for(&mut sim, &routes);
}

fn a_pair_with_a_road_and_a_sea_lane_gives_the_way_asked_for(
    sim: &mut Simulation,
    routes: &RouteTable,
) {
    let (from, to) = (0..routes.count())
        .map(|r| (r, routes.from[r], routes.to[r]))
        .find(|&(r, from, to)| routes.is_water(r) && routes.between(from, to, Way::Land).is_some())
        .map(|(_, from, to)| (from, to))
        .expect("two ports with a road and a sea lane");
    sim.context_mut().world.get_mut::<PlayerState>().node = from;
    let asked = |way| {
        let quote = try_quote(sim.context(), to, way, false, false).unwrap();
        routes.is_water(quote.route as usize)
    };
    let ways = [Some(Way::Land), Some(Way::Water), None];
    assert_eq!(ways.map(asked), [false, true, false]);
}
