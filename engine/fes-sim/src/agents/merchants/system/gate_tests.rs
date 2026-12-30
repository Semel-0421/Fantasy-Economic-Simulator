//! Merchants at the gates of a way over the tiles: every territory takes its own toll, and the sum
//! weighed is the sum paid (tile territory, spec 7.5).
use super::*;
use crate::agents::buildings::BuildingState;
use crate::agents::merchants::job::u;
use crate::agents::merchants::job_beyond::NodeValues;
use crate::agents::merchants::job_coins::GroupReach;
use crate::agents::money_ledger::state_account;
use crate::agents::PolicyState;
use crate::stats::{Account, TransferKind};
use crate::world::{Gate, Levy, NodeBanks};
use fes_core::testing::flat_free_data_dir;
use fes_core::WorldLevel;
use std::collections::BTreeMap;

const REACH: GroupReach = GroupReach {
    licensed: true,
    anchor: 0,
    in_range: false,
    may_cross: true,
    intercontinental: true,
    international: true,
};

/// A rig on the tiles whose way passes two regions, each with a price and a rate of its own.
fn rig() -> Rig {
    let mut rig = Rig::over(world(flat_free_data_dir()));

    let services = &mut rig.sim.context_mut().services;
    let nodes = services.get::<NodeTable>().clone();
    let routes = services.get_mut::<RouteTable>();
    let region = |node| nodes.ancestor_at(node, WorldLevel::Region);
    let land = routes.land.as_mut().expect("land entries");
    let at = land
        .entries
        .iter()
        .position(|way| way.road && way.gates.len() == 1)
        .expect("a road with a gate");
    let route = land.first_route + at;
    // The way out of the own region leads through a gate back into it.
    let back = Gate {
        region: region(land.entries[at].from),
        leaves: -1,
    };
    land.entries[at].gates.push(back);
    land.levies[route] = Levy::of_way(&nodes, &land.entries[at]);
    let (from, regions) = (
        land.entries[at].from,
        land.entries[at].gates.iter().map(|gate| gate.region),
    );
    let regions: Vec<i32> = regions.collect();
    let tolls = services.get_mut::<NodeTolls>();
    tolls.specialty_surcharge.fill(0);
    for (k, &region) in regions.iter().enumerate() {
        tolls.tariff[u(region)] = Fx::from_ratio(1, 4 << k).raw();
    }
    let world = &mut rig.sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    let start = |region: i32| u(markets.market_cell_start[u(nodes.core[u(region)])]);
    let cells = [start(regions[0]), start(regions[1])];
    rig.good = markets.cell_good[cells[0]];
    markets.price.fill(1_000);
    markets.price[cells[1]] = 3_000;
    let agents = world.get_mut::<AgentTable>();
    agents.home[rig.group] = from;
    agents.node[rig.group] = from;
    agents.cash[rig.group] = 1_000_000_000;
    (rig.node, rig.route) = (from, route as i32);
    rig
}

fn regions(rig: &Rig) -> Vec<i32> {
    let routes = rig.sim.context().services.get::<RouteTable>();
    let gates = &routes.entry(u(rig.route)).unwrap().gates;
    gates.iter().map(|gate| gate.region).collect()
}

#[test]
fn each_region_takes_its_rate_of_the_price_at_its_core() {
    let mut rig = rig();
    let nodes = rig.sim.context().services.get::<NodeTable>().clone();
    let cores: Vec<i32> = regions(&rig).iter().map(|&r| nodes.core[u(r)]).collect();
    let (route, good) = (rig.route, rig.good);
    let due = rig.with_job(CART, 10, false, |job, a| {
        job.reset_scratch();
        job.collect_rows(a);
        let charges = job.trip_charges(a, route);
        assert_eq!(charges.tolls, charges.toll_due.values().sum::<i64>());
        let price = |core: i32| job.p.price[u(job.find_nearest_cell(core, good))];
        assert_eq!([price(cores[0]), price(cores[1])], [1_000, 3_000]);
        charges.toll_due
    });
    // A quarter of 10 x 1,000 and an eighth of 10 x 3,000.
    let expected = BTreeMap::from([(cores[0], 2_500), (cores[1], 3_750)]);
    assert_eq!(due, expected);
}

#[test]
fn what_is_weighed_is_what_is_paid() {
    let mut rig = rig();
    let (node, route, good) = (rig.node, rig.route, rig.good);
    let first = rig.sim.world().journal.records().len();
    let weighed = rig.with_job(CART, 10, false, |job, a| {
        job.reset_scratch();
        job.collect_rows(a);
        job.x.household_need = vec![1_000; job.p.price.len()];
        job.s.household_cash.fill(100_000_000);
        let fee = job.trip_charges(a, route).fee;
        let carried = job.carry_worth(a, node, route, &REACH).1 - fee;
        let each = job.toll_on(route, good, 1_000, |price| price);
        let leg = job
            .walk(a, (node, job.p.route_to[u(route)]), 0, (good, 1), &REACH)
            .expect("a way");
        let mut memo = NodeValues::default();
        memo.begin_search(job.p.route_index.len());
        memo.begin(job.p.cell_start.len());
        assert_eq!(
            job.beyond_with(&mut memo, a, node, -1, good, &REACH, 1),
            job.beyond(a, node, -1, good, &REACH, 1)
        );
        let walked = (leg.toll_raw, each);
        job.depart(a, node, route);
        (carried, walked)
    });
    let ctx = rig.sim.context();
    let records = &ctx.world.journal.records()[first..];
    let toll = |kind| matches!(kind, TransferKind::RoadToll | TransferKind::ShipperToll);
    let tolls = records.iter().filter(|r| toll(r.kind));
    let paid: Vec<i64> = tolls.clone().map(|record| record.amount).collect();
    assert_eq!(paid.len(), 2, "one payment a region: {records:?}");
    assert!(paid.contains(&2_500) && paid.contains(&3_750), "{paid:?}");
    assert_eq!(weighed.0, 6_250);
    assert_eq!(weighed.1 .1, 625);
    let (nodes, banks) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    for (record, region) in tolls.zip(regions(&rig)) {
        assert_eq!(record.payer, Account::Merchant(rig.group as i32));
        assert_eq!(record.payee, state_account(nodes, banks, region));
    }
}

/// Goods that nobody buys at the end of the way pay at its gates like any others.
#[test]
fn goods_without_a_sale_at_the_end_are_weighed_with_their_tolls() {
    for licensed in [true, false] {
        let mut rig = rig();
        let ctx = rig.sim.context_mut();
        if licensed {
            let end = ctx.services.get::<RouteTable>().to[u(rig.route)];
            let markets = ctx.world.get_mut::<MarketStore>();
            markets.market_cell_count[u(end)] = 0;
        } else {
            ctx.world.get_mut::<PolicyState>().licensed.fill(1);
        }
        let (node, route) = (rig.node, rig.route);
        let reach = GroupReach { licensed, ..REACH };
        let (weighed, charges) = rig.with_job(CART, 10, false, |job, a| {
            job.reset_scratch();
            job.collect_rows(a);
            let charges = job.trip_charges(a, route);
            (job.carry_worth(a, node, route, &reach), charges)
        });
        assert!(charges.tolls > 0);
        assert_eq!(weighed, (0, charges.fee + charges.tolls), "{licensed}");
    }
}

#[test]
fn a_border_post_on_the_way_turns_back_a_group_without_a_licence() {
    let mut rig = rig();
    let (route, reach) = (
        rig.route,
        GroupReach {
            international: false,
            ..REACH
        },
    );
    let mut may = |leaves: i32| {
        let services = &mut rig.sim.context_mut().services;
        let nation = {
            let nodes = services.get::<NodeTable>();
            nodes.ancestor_at(rig.node, WorldLevel::Nation)
        };
        let land = services.get_mut::<RouteTable>().land.as_mut().unwrap();
        let first = land.first_route;
        land.entries[u(route) - first].gates[0].leaves = if leaves < 0 { -1 } else { nation };
        rig.with_job(CART, 0, false, |job, a| {
            [job.may_go(a, route, &reach), job.may_go(a, route, &REACH)]
        })
    };
    assert_eq!(may(-1), [true, true]);
    assert_eq!(may(1), [false, true], "through another nation and home");
}

/// Where the same way has no gates the group pays nothing, and the books say what it owed where.
#[test]
fn what_comes_in_without_a_gate_is_counted_by_its_tile() {
    let mut rig = rig();
    let (node, route) = (rig.node, rig.route);
    let cores = {
        let nodes = rig.sim.context().services.get::<NodeTable>();
        let core = |&region: &i32| (region, nodes.core[u(region)]);
        regions(&rig).iter().map(core).collect::<Vec<_>>()
    };
    let services = &mut rig.sim.context_mut().services;
    let land = services.get_mut::<RouteTable>().land.as_mut().unwrap();
    let entry = &mut land.entries[u(route) - land.first_route];
    entry.gates.clear();
    let levy = |(region, market)| Levy {
        toll: Some(region),
        surcharge: None,
        market,
    };
    let levies = cores.into_iter().map(levy);
    entry.untolled = [7, 9].into_iter().zip(levies).collect();
    land.levies[u(route)].clear();
    let first = rig.sim.world().journal.records().len();
    rig.with_job(CART, 10, false, |job, a| {
        job.reset_scratch();
        job.depart(a, node, route);
    });
    let world = rig.sim.world();
    let records = &world.journal.records()[first..];
    let toll = |kind| matches!(kind, TransferKind::RoadToll | TransferKind::ShipperToll);
    assert!(!records.iter().any(|record| toll(record.kind)));
    let missed = |rig: &Rig| rig.sim.world().get::<BuildingState>().untolled_year.clone();
    assert_eq!(missed(&rig), BTreeMap::from([(7, 2_500), (9, 3_750)]));
    // A workshop that sends its own goods is counted alike.
    let good = rig.good;
    let paid = rig.with_job(CART, 10, false, |job, _| {
        job.pay_facility_load_toll(Account::Facility(0), route, good, 10)
    });
    assert_eq!(paid, 0);
    assert_eq!(missed(&rig), BTreeMap::from([(7, 5_000), (9, 7_500)]));
}
