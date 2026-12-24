//! The trip search with what lies beyond a node remembered, against the search that walks every
//! way to its end.
use super::*;
use crate::agents::merchants::job::u;
use crate::agents::merchants::job_coins::GroupReach;
use crate::agents::GroupTable;
use crate::stats::Account;
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{DetRandom, QualityGrade, RouteTerrain, WorldLevel};
use std::path::PathBuf;

const RANDOM_MAPS: u64 = 200;

fn shipped(dir: PathBuf) -> Rig {
    let source = FileDataSource::new(dir);
    let mut db = fes_data::database::GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.world_sized_start = false;
    Rig::over(
        SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap(),
    )
}

fn flip(rng: &mut DetRandom) -> bool {
    rng.next_int(2) == 0
}

fn random_reach(rng: &mut DetRandom, anchor: i32) -> GroupReach {
    GroupReach {
        licensed: flip(rng),
        anchor,
        in_range: rng.next_int(4) == 0,
        may_cross: flip(rng),
        intercontinental: flip(rng),
        international: flip(rng),
    }
}

struct Way {
    ends: (i32, i32),
    terrain: RouteTerrain,
    turns: i32,
    fee: i32,
    /// Per unit, a raw `Fx`.
    charge: i64,
}

impl Rig {
    /// These ways in place of the map's.
    fn lay(&mut self, ways: &[Way]) {
        let routes = self.sim.context_mut().services.get_mut::<RouteTable>();
        let nodes = routes.out_start.len() as i32;
        *routes = RouteTable::default();
        for way in ways {
            routes.from.push(way.ends.0);
            routes.to.push(way.ends.1);
            routes.travel_turns.push(way.turns);
            routes.cost_per_unit.push(1);
            routes.base_fee.push(way.fee);
            routes.terrain.push(way.terrain as u8);
        }
        for node in 0..nodes {
            let first = routes.route_index.len() as i32;
            let out = (0..ways.len()).filter(|&r| ways[r].ends.0 == node);
            routes.route_index.extend(out.map(|r| r as i32));
            routes.out_start.push(first);
            routes
                .out_count
                .push(routes.route_index.len() as i32 - first);
        }
        let caches = &mut self.system.caches;
        caches.route_cost = ways.iter().map(|way| way.charge).collect();
        caches.route_danger = vec![Fx::from_permille(20).raw(); ways.len()];
        caches.route_expected_loss = vec![0; ways.len()];
    }

    /// Lays random ways between a few markets in place of the map's, and gives the group a home
    /// among them. Two markets may be joined by more than one way.
    fn lay_random_ways(&mut self, rng: &mut DetRandom) -> Vec<i32> {
        let ctx = self.sim.context_mut();
        let markets = ctx.world.get::<MarketStore>();
        let mut left: Vec<i32> = (0..markets.market_count() as i32)
            .filter(|&n| markets.market_cell_count[u(n)] > 0)
            .collect();
        let places: Vec<i32> = (0..rng.next_int_range(3, 11))
            .map(|_| left.swap_remove(u(rng.next_int(left.len() as i32))))
            .collect();
        let count = places.len() as i32;
        let mut pairs: Vec<(i32, i32)> = (1..count).map(|i| (i, rng.next_int(i))).collect();
        for _ in 0..rng.next_int(2 * count) {
            let a = rng.next_int(count);
            pairs.push((a, (a + rng.next_int_range(1, count)) % count));
        }
        let mut ways = Vec::new();
        for (a, b) in pairs {
            let terrain = if flip(rng) {
                RouteTerrain::Trail
            } else {
                RouteTerrain::Road
            };
            for (from, to) in [(a, b), (b, a)] {
                ways.push(Way {
                    ends: (places[u(from)], places[u(to)]),
                    terrain,
                    turns: rng.next_int_range(1, 4),
                    fee: rng.next_int(500),
                    charge: 100 * i64::from(rng.next_int(8 * Fx::ONE_RAW as i32)),
                });
            }
        }
        self.lay(&ways);
        let ctx = self.sim.context_mut();
        let tolls = ctx.services.get_mut::<NodeTolls>();
        for rate in &mut tolls.tariff {
            *rate = Fx::from_permille(i64::from(rng.next_int(400))).raw();
        }
        let home = places[u(rng.next_int(count))];
        ctx.world.get_mut::<AgentTable>().home[self.group] = home;
        places
    }

    fn first_village_good(&mut self) -> i32 {
        let ctx = self.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let first = u(nodes.level_start(WorldLevel::Village));
        let markets = ctx.world.get::<MarketStore>();
        markets.cell_good[u(markets.market_cell_start[first])]
    }

    /// The first `count` places of one continent, from this level down, that trade in `good`, and
    /// their cells.
    fn places_with(
        &mut self,
        level: WorldLevel,
        good: i32,
        count: usize,
    ) -> (Vec<i32>, Vec<usize>) {
        let ctx = self.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let markets = ctx.world.get::<MarketStore>();
        let first = nodes.level_start(level);
        let found: Vec<(i32, usize)> = (first..nodes.count() as i32)
            .filter(|&n| nodes.continent[u(n)] == nodes.continent[u(first)])
            .filter_map(|n| Some((n, markets.try_find_cell(u(n), good)?)))
            .take(count)
            .collect();
        assert_eq!(found.len(), count);
        found.into_iter().unzip()
    }

    /// Trails from each place to the next and back, in place of the map's ways.
    fn lay_trails(&mut self, places: &[i32]) {
        let ways: Vec<Way> = places
            .windows(2)
            .flat_map(|pair| [(pair[0], pair[1]), (pair[1], pair[0])])
            .map(|ends| Way {
                ends,
                terrain: RouteTerrain::Trail,
                turns: 1,
                fee: 0,
                charge: 100 * Fx::ONE_RAW,
            })
            .collect();
        self.lay(&ways);
    }

    /// Random prices, stock in one cell of four and a dealer at two places of three.
    fn stock_markets(&mut self, rng: &mut DetRandom) {
        let ctx = self.sim.context_mut();
        let groups = ctx.world.get::<GroupTable>().count() as i32;
        for dealer in &mut self.system.caches.dealer {
            *dealer = if rng.next_int(3) > 0 {
                rng.next_int(groups)
            } else {
                -1
            };
        }
        let markets = ctx.world.get_mut::<MarketStore>();
        for cell in 0..markets.price.len() {
            markets.price[cell] = rng.next_int_range(100, 12_000);
            let units = markets.consign_room(cell).min(rng.next_int_range(1, 60));
            if rng.next_int(4) == 0 && units > 0 {
                markets.consign_owned(cell, Account::Group(rng.next_int(groups)), units);
            }
        }
    }

    /// Runs `f` on a job whose places want and can pay for some of the goods.
    fn with_random_buyers<T>(
        &mut self,
        rng: &mut DetRandom,
        f: impl FnOnce(&mut DetailedJob, usize, &mut DetRandom) -> T,
    ) -> T {
        self.stock_markets(rng);
        self.with_job(CART, None, true, |job, a| {
            job.x.household_need = (0..job.p.price.len())
                .map(|_| i64::from(rng.next_int(3) * 50))
                .collect();
            for cash in job.s.household_cash.iter_mut().chain(&mut job.s.group_cash) {
                *cash = i64::from(rng.next_int(3)) * 400_000;
            }
            job.reset_scratch();
            job.s.cash[a] = 500_000;
            f(job, a, rng)
        })
    }
}

fn free_reach(anchor: i32) -> GroupReach {
    GroupReach {
        licensed: true,
        anchor,
        in_range: false,
        may_cross: true,
        intercontinental: true,
        international: true,
    }
}

type Choice = (i32, i32, [i64; 4], Vec<i32>);

#[derive(Default)]
struct Tally {
    searches: u64,
    loads: u64,
    bids: u64,
    walked: u64,
    remembered: u64,
}

impl Tally {
    /// Both searches from `node`: the same load, value and bids. Leaves the job's bids as found.
    fn compare(&mut self, job: &mut DetailedJob, a: usize, node: i32, reach: GroupReach) {
        let (walked, before) = search(job, a, node, reach, true);
        let (remembered, after) = search(job, a, node, reach, false);
        assert_eq!(remembered, walked, "search from {node} with {reach:?}");
        assert!(after <= before, "{before} walks became {after}");
        self.searches += 1;
        self.loads += u64::from(walked.0 >= 0);
        self.bids += u64::from(walked.3 != job.s.input_bid);
        self.walked += before;
        self.remembered += after;
    }

    fn report(&self, name: &str) {
        println!(
            "{name}: {} searches, {} with a load, {} with a bid; walks {} -> {}",
            self.searches, self.loads, self.bids, self.walked, self.remembered
        );
        assert!(self.loads > 0 && self.bids > 0);
        assert!(self.remembered < self.walked);
    }
}

/// The load and the bids of a search from `node`, and the walks it took.
fn search(
    job: &mut DetailedJob,
    a: usize,
    node: i32,
    reach: GroupReach,
    walk_again: bool,
) -> (Choice, u64) {
    let probe = job.p.probe;
    let sampled = probe.sampled(crate::probe::Counter::MerchantStep, 1);
    let bids = job.s.input_bid.clone();
    job.x.node_values.reset_stops(job.p.price.len());
    job.x.node_values.walk_again = walk_again;
    job.x.node_values.walks = 0;
    let mut search = job.new_search(a, node);
    search.reach = reach;
    job.weigh_stocked_cells(a, node, &mut search, &sampled);
    job.bid_for_what_is_missing(a, search.profit, &search);
    let found = [search.quantity, search.score, search.wanted, search.profit];
    let bids = std::mem::replace(&mut job.s.input_bid, bids);
    let choice = (search.route, search.cell, found, bids);
    (choice, job.x.node_values.walks)
}

/// What lies beyond every place, for every good, node before it and number of hops.
fn compare_values(job: &mut DetailedJob, a: usize, places: &[i32], reach: &GroupReach) {
    let before: Vec<i32> = places.iter().copied().chain([-1]).collect();
    let asked: Vec<(i32, i32, i32)> = [3, 1, 4, 2]
        .into_iter()
        .flat_map(|hops| places.iter().map(move |&at| (hops, at)))
        .flat_map(|(hops, at)| before.iter().map(move |&from| (hops, at, from)))
        .collect();
    let mut memo = std::mem::take(&mut job.x.node_values);
    memo.walk_again = false;
    memo.begin_search(job.p.route_index.len());
    for good in 0..job.p.good_weight.len() as i32 {
        memo.begin(job.p.continent.len());
        for &(hops, at, from) in &asked {
            assert_eq!(
                job.beyond_with(&mut memo, a, at, from, good, reach, hops),
                job.beyond(a, at, from, good, reach, hops),
                "good {good} beyond {at} from {from} in {hops} hops with {reach:?}"
            );
        }
    }
    job.x.node_values = memo;
}

#[test]
fn a_remembered_search_chooses_as_a_walked_one_on_random_maps() {
    let mut rig = Rig::new();
    let mut tally = Tally::default();
    for case in 0..RANDOM_MAPS {
        let mut rng = DetRandom::new(case);
        let places = rig.lay_random_ways(&mut rng);
        rig.with_random_buyers(&mut rng, |job, a, rng| {
            let reach = random_reach(rng, places[0]);
            compare_values(job, a, &places, &reach);
            for &node in &places {
                tally.compare(job, a, node, reach);
            }
        });
    }
    tally.report("random maps");
}

#[test]
fn with_three_hops_a_buyer_two_trails_past_the_next_place_draws_the_load() {
    let mut rig = Rig::new();
    let good = rig.first_village_good();
    let (places, cells) = rig.places_with(WorldLevel::Village, good, 4);
    let ctx = rig.sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cells[0], Account::Group(0), 5));
    for (k, &cell) in cells.iter().enumerate() {
        markets.price[cell] = if k == 3 { 10_000 } else { 1_000 };
    }
    ctx.world.get_mut::<AgentTable>().home[rig.group] = places[0];
    rig.system.caches.dealer.fill(-1);
    rig.lay_trails(&places);
    let reach = free_reach(places[0]);
    let routes = [1, 2, 3].map(|hops| {
        let database = &mut rig.sim.context_mut().services.database;
        std::sync::Arc::make_mut(database)
            .config
            .merchant_judge_hops = hops;
        rig.with_job(CART, None, true, |job, a| {
            job.x.household_need = vec![0; job.p.price.len()];
            job.x.household_need[cells[3]] = 1_000;
            job.s.household_cash.fill(100_000_000);
            job.reset_scratch();
            job.s.cash[a] = 500_000;
            search(job, a, places[0], reach, false).0 .0
        })
    });
    assert_eq!(routes, [-1, -1, 0]);
}

/// From every place, once within the group's own reach and once with every licence.
fn every_start(name: &str, dir: PathBuf) {
    let mut rig = shipped(dir);
    let mut tally = Tally::default();
    rig.with_random_buyers(&mut DetRandom::new(7), |job, a, _| {
        assert_eq!(job.r.judge_hops, 3);
        for node in 0..job.p.cell_start.len() as i32 {
            let own = job.reach_of(a, node);
            for reach in [own, free_reach(own.anchor)] {
                tally.compare(job, a, node, reach);
            }
        }
    });
    tally.report(name);
}

#[test]
fn a_remembered_search_chooses_as_a_walked_one_on_free() {
    every_start("free", free_data_dir());
}

#[test]
fn a_remembered_search_chooses_as_a_walked_one_on_fullscale() {
    every_start("fullscale", fullscale_data_dir());
}

/// A margin above 32,767 silver a unit (327 gold) does not fit a raw `Fx` of 32 bits.
#[test]
fn a_dear_load_is_worth_its_whole_margin() {
    let mut rig = Rig::new();
    let database = &rig.sim.context_mut().services.database;
    let good = database
        .try_get_good("solith_jewellery", QualityGrade::Best)
        .unwrap();
    let base = database.goods[u(good.0)].base_price;
    let (places, cells) = rig.places_with(WorldLevel::City, good.0, 2);
    let ctx = rig.sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(cells[0], Account::Group(0), 1));
    markets.price[cells[0]] = base / 3;
    markets.price[cells[1]] = base;
    ctx.world.get_mut::<AgentTable>().home[rig.group] = places[0];
    rig.system.caches.dealer.fill(-1);
    rig.lay_trails(&places);
    let [quantity, _, _, profit] = rig.with_job(CART, None, true, |job, a| {
        job.x.household_need = vec![0; job.p.price.len()];
        job.x.household_need[cells[1]] = 1_000;
        job.s.household_cash.fill(100_000_000);
        job.reset_scratch();
        job.s.cash[a] = 100_000_000;
        search(job, a, places[0], free_reach(places[0]), false).0 .2
    });
    let margin = i64::from(base - base / 3);
    assert_eq!(quantity, 1);
    assert!(margin > 32_767);
    assert!(
        profit > margin * 9 / 10 && profit < margin,
        "{profit} of {margin}"
    );
}
