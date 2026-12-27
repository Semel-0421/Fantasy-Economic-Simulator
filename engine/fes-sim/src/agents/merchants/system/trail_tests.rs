//! The back-way rules in the detailed job: the same route weighed as a road and as a trail.
use super::*;
use crate::agents::merchants::job::u;
use crate::agents::merchants::job_beyond::NodeValues;
use crate::agents::merchants::job_coins::GroupReach;
use crate::stats::{Account, TransferKind};
use crate::world::RoadDistances;
use fes_core::RouteTerrain;
use std::sync::Arc;

const REACH: GroupReach = GroupReach {
    licensed: true,
    anchor: 0,
    in_range: false,
    may_cross: true,
    intercontinental: true,
    international: true,
};

impl Rig {
    /// A rig whose places all levy half the value of what arrives.
    fn with_tariffs() -> Self {
        let mut rig = Self::new();
        let tolls = rig.sim.context_mut().services.get_mut::<NodeTolls>();
        tolls.tariff.fill(Fx::from_ratio(1, 2).raw());
        tolls.specialty_surcharge.fill(0);
        let ctx = rig.sim.context_mut();
        ctx.world.get_mut::<MarketStore>().price.fill(2_000);
        let routes = ctx.services.get::<RouteTable>();
        let nodes = ctx.services.get::<NodeTable>();
        let markets = ctx.world.get::<MarketStore>();
        let route = (0..routes.count())
            .find(|&r| {
                let (from, to) = (u(routes.from[r]), u(routes.to[r]));
                nodes.continent[from] == nodes.continent[to] && markets.market_cell_count[to] > 0
            })
            .expect("a route to a market");
        rig.route = route as i32;
        rig.node = routes.from[route];
        rig.good = markets.cell_good[u(markets.market_cell_start[u(routes.to[route])])];
        let agents = ctx.world.get_mut::<AgentTable>();
        agents.home[rig.group] = rig.node;
        agents.node[rig.group] = rig.node;
        rig
    }

    /// `with_job` once its cells and the group's `units` are indexed, as at the job's start.
    fn at_market<T>(&mut self, units: i32, f: impl FnOnce(&mut DetailedJob, usize) -> T) -> T {
        self.with_job(CART, units, false, |job, a| {
            job.reset_scratch();
            job.collect_rows(a);
            job.x.household_need.clear();
            job.x.household_need.resize(job.p.price.len(), 1_000);
            job.s.household_cash.fill(100_000_000);
            f(job, a)
        })
    }

    fn pave(&mut self, route: i32, terrain: RouteTerrain) {
        let routes = self.sim.context_mut().services.get_mut::<RouteTable>();
        routes.terrain[u(route)] = terrain as u8;
    }

    /// `measure` on the rig's route as a road, then as a trail.
    fn twice<T>(&mut self, measure: impl Fn(&mut Self) -> T) -> [T; 2] {
        [RouteTerrain::Road, RouteTerrain::Trail].map(|terrain| {
            self.pave(self.route, terrain);
            measure(self)
        })
    }
}

#[test]
fn merchant_trip_charges_carry_no_tariff_on_a_trail() {
    let mut rig = Rig::with_tariffs();
    let [road, trail] = rig.twice(|rig| {
        let route = rig.route;
        rig.at_market(100, |job, a| {
            let c = job.trip_charges(a, route);
            (c.fee, c.tolls, c.toll_due.values().sum::<i64>())
        })
    });
    assert!(road.1 > 0 && road.2 > 0);
    assert_eq!(trail, (road.0, 0, 0));
}

#[test]
fn a_load_is_weighed_without_the_tariff_of_a_trail() {
    let mut rig = Rig::with_tariffs();
    let [road, trail] = rig.twice(|rig| {
        let (node, route) = (rig.node, rig.route);
        rig.at_market(25, |job, a| {
            (
                job.carry_worth(a, node, route, &REACH).1,
                job.trip_charges(a, route).fee,
            )
        })
    });
    assert!(road.0 > road.1);
    assert_eq!(trail.0, trail.1);
}

#[test]
fn what_lies_beyond_is_worth_more_without_a_gate() {
    let mut rig = Rig::with_tariffs();
    let database = &mut rig.sim.context_mut().services.database;
    Arc::make_mut(database).config.merchant_judge_coin_units = 0;
    // Only the rig's route leaves the place.
    let (node, route) = (rig.node, rig.route);
    let routes = rig.sim.context_mut().services.get_mut::<RouteTable>();
    let slot = routes.route_index.iter().position(|&r| r == route);
    routes.out_start[u(node)] = slot.unwrap() as i32;
    routes.out_count[u(node)] = 1;
    let beyond = |rig: &mut Rig| {
        let good = rig.good;
        rig.at_market(0, |job, a| {
            let mut memo = NodeValues::default();
            memo.begin_search(job.p.route_index.len());
            memo.begin(job.p.cell_start.len());
            let worth = job.beyond(a, node, -1, good, &REACH, 1);
            let remembered = job.beyond_with(&mut memo, a, node, -1, good, &REACH, 1);
            assert_eq!(remembered, worth);
            worth
        })
    };
    let [road, trail] = rig.twice(beyond);
    let tolls = rig.sim.context_mut().services.get_mut::<NodeTolls>();
    tolls.tariff.fill(0);
    rig.pave(route, RouteTerrain::Road);
    assert!(road < trail, "{road} by road, {trail} by trail");
    assert_eq!(trail, beyond(&mut rig));
}

/// Puts a border on a route inside a continent, the group at home before it.
fn border(rig: &mut Rig) -> (i32, i32) {
    let ctx = rig.sim.context_mut();
    let routes = ctx.services.get::<RouteTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let route = (0..routes.count())
        .find(|&r| {
            let (from, to) = (routes.from[r], routes.to[r]);
            nodes.continent[u(from)] == nodes.continent[u(to)] && nodes.parent[u(to)] != from
        })
        .expect("a route inside a continent");
    let ends = (routes.from[route], routes.to[route]);
    let nation = &mut rig.system.statics.as_mut().unwrap().license_row;
    nation[u(ends.1)] = nation[u(ends.0)] + 1;
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.home[rig.group] = ends.0;
    agents.node[rig.group] = ends.0;
    rig.route = route as i32;
    ends
}

#[test]
fn merchant_without_a_licence_crosses_a_border_by_trail_only() {
    let mut rig = Rig::new();
    border(&mut rig);
    let may = |rig: &mut Rig, international| {
        let route = rig.route;
        rig.at_market(0, |job, a| {
            let reach = GroupReach {
                international,
                ..REACH
            };
            job.may_go(a, route, &reach)
        })
    };
    assert_eq!(rig.twice(|rig| may(rig, false)), [false, true]);
    assert_eq!(rig.twice(|rig| may(rig, true)), [true, true]);
}

/// No map gives one pair both, so a route of other places is laid beside the rig's.
#[test]
fn a_trail_beside_a_road_does_not_open_the_road() {
    let mut rig = Rig::new();
    let (from, to) = border(&mut rig);
    let road = rig.route;
    let routes = rig.sim.context_mut().services.get_mut::<RouteTable>();
    let apart = |r: &usize| routes.from[*r] != from && routes.to[*r] != to;
    let trail = (0..routes.count()).find(apart).expect("another route");
    routes.from[trail] = from;
    routes.to[trail] = to;
    routes.rebuild_out_lists(routes.out_start.len());
    rig.pave(road, RouteTerrain::Road);
    rig.pave(trail as i32, RouteTerrain::Trail);
    let may = rig.at_market(0, |job, a| {
        let reach = GroupReach {
            international: false,
            ..REACH
        };
        [road, trail as i32].map(|route| job.may_go(a, route, &reach))
    });
    assert_eq!(may, [false, true]);
}

#[test]
fn a_merchant_out_of_range_still_may_not_go() {
    let mut rig = Rig::new();
    let (from, _) = border(&mut rig);
    let may = rig.twice(|rig| {
        let route = rig.route;
        rig.at_market(0, |job, a| {
            let reach = GroupReach {
                anchor: from,
                in_range: true,
                ..REACH
            };
            job.may_go(a, route, &reach)
        })
    });
    assert_eq!(may, [false, false]);
}

/// `(policies, guards)` bought for a rich load on the rig's route at even odds of an encounter.
fn protection(terrain: RouteTerrain) -> (i64, i64) {
    let mut rig = Rig::with_tariffs();
    let (node, route, group) = (rig.node, rig.route, rig.group);
    rig.pave(route, terrain);
    rig.system.caches.route_danger[u(route)] = Fx::from_ratio(1, 2).raw();
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<AgentTable>().cash[group] = 1_000_000;
    ctx.world.journal.clear();
    let bought = rig.at_market(200, |job, a| {
        job.depart(a, node, route);
        (job.x.trip_stats[2], job.x.trip_stats[1])
    });
    let journal = &rig.sim.world().journal;
    let paid = journal
        .records()
        .iter()
        .filter(|r| r.kind == TransferKind::Premium)
        .count();
    assert_eq!(paid as i64, bought.0);
    bought
}

#[test]
fn a_merchant_buys_no_insurance_on_a_trail() {
    assert_eq!(protection(RouteTerrain::Road).0, 1);
    assert_eq!(protection(RouteTerrain::Trail), (0, 1));
}

#[test]
fn a_facility_load_pays_no_toll_by_trail() {
    let mut rig = Rig::with_tariffs();
    let home = {
        let ctx = rig.sim.context();
        let nodes = ctx.services.get::<NodeTable>();
        let to = ctx.services.get::<RouteTable>().to[u(rig.route)];
        let facilities = ctx.world.get::<crate::agents::FacilityTable>();
        (0..facilities.count())
            .find(|&f| nodes.continent[u(facilities.node[f])] == nodes.continent[u(to)])
            .expect("a facility on the continent")
    };
    let facilities = rig
        .sim
        .context_mut()
        .world
        .get_mut::<crate::agents::FacilityTable>();
    facilities.cash[home] = 1_000_000;
    let paid = rig.twice(|rig| {
        let (route, good) = (rig.route, rig.good);
        rig.at_market(0, |job, _| {
            job.pay_facility_load_toll(Account::Facility(home as i32), route, good, 10)
        })
    });
    assert!(paid[0] > 0);
    assert_eq!(paid[1], 0);
}

#[test]
fn a_request_delivery_pays_the_tariff_of_its_road_legs_only() {
    let mut rig = Rig::with_tariffs();
    let (from, to, first) = {
        let ctx = rig.sim.context_mut();
        let terrain = &mut ctx.services.get_mut::<RouteTable>().terrain;
        terrain.fill(RouteTerrain::Road as u8);
        let routes = ctx.services.get::<RouteTable>();
        let roads = ctx.services.get::<RoadDistances>();
        let nodes = ctx.services.get::<NodeTable>();
        let count = nodes.count() as i32;
        (0..count)
            .flat_map(|a| (0..count).map(move |c| (a, c)))
            .filter(|&(a, c)| a != c && nodes.continent[u(a)] == nodes.continent[u(c)])
            .find_map(|(a, c)| {
                let first = roads.next_hop(routes, a, c)?;
                let second = roads.next_hop(routes, routes.to[u(first)], c)?;
                (routes.to[u(second)] == c).then_some((a, c, first))
            })
            .expect("a way of two routes")
    };
    rig.sim.context_mut().world.get_mut::<AgentTable>().home[rig.group] = from;
    rig.route = first;
    let half = Fx::from_ratio(1, 2).raw();
    let legs = rig.twice(|rig| {
        let good = rig.good;
        rig.at_market(0, |job, a| {
            let leg = job
                .walk(a, (from, to), 8, (good, 1), &REACH)
                .expect("a way");
            (leg.turns, leg.toll_raw)
        })
    });
    assert_eq!(legs, [(legs[0].0, 2 * half), (legs[0].0, half)]);
}
