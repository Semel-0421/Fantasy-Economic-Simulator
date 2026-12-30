//! A place's carrying capacity is shared over its ways by what each would carry (capacity share
//! design): the flow job runs on one place with a few ways out of it.
use fes_core::Fx;
use fes_sim::agents::local_rule::toll::TollsTaken;
use fes_sim::agents::merchants::flow_job::{FlowJob, OwnedFlow};
use fes_sim::economy::markets::LotBook;
use fes_sim::stats::{Account, Journal};
use fes_sim::world::RouteTable;

const BUY: i32 = 10;
const DEAR: i32 = 40;
const PLENTY: i64 = 1_000_000_000;

/// A way out: the one good that is dear at its end (none when nothing is worth carrying).
#[derive(Clone, Copy)]
struct Way {
    good: Option<usize>,
    weeks: i32,
    abroad: bool,
    /// Share of a load lost on the way.
    loss_permille: i64,
}

fn way(good: usize, weeks: i32) -> Way {
    Way {
        good: Some(good),
        weeks,
        abroad: false,
        loss_permille: 0,
    }
}

fn idle() -> Way {
    Way {
        good: None,
        weeks: 1,
        abroad: false,
        loss_permille: 0,
    }
}

fn expected_losses(ways: &[Way]) -> Vec<i64> {
    let loss = |way: &Way| Fx::from_permille(way.loss_permille).raw();
    ways.iter().map(loss).collect()
}

/// What one week of the flow left.
#[derive(Debug, PartialEq)]
struct Week {
    /// Units that arrived by each way.
    moved: Vec<i64>,
    /// Units of each good still at the place.
    left: Vec<i64>,
    coins: i64,
}

/// One place with `stock` units of each good (each of weight `weights`) and its `ways`.
fn run(capacity: i64, stock: &[i32], weights: &[i32], ways: &[Way]) -> Week {
    run_across(Fx::ZERO, capacity, stock, weights, ways)
}

/// `run` with that share of the normal flow between continents.
fn run_across(cross_flow: Fx, capacity: i64, stock: &[i32], weights: &[i32], ways: &[Way]) -> Week {
    let mut purses = Purses::of(stock, ways.len() + 1);
    let table = RouteTable {
        to: (1..=ways.len() as i32).collect(),
        travel_turns: ways.iter().map(|w| w.weeks).collect(),
        terrain: vec![0; ways.len()],
        ..RouteTable::default()
    };
    purses.flow(cross_flow, capacity, weights, ways, &table);
    purses.week()
}

/// Every purse and shelf of the place (node 0) and the ends of its ways; one merchant at home in
/// each, those abroad to buy what arrives there.
struct Purses {
    goods: usize,
    nodes: usize,
    lots: LotBook,
    arrived: Vec<i32>,
    merchants: Vec<i64>,
    households: Vec<i64>,
    national: Vec<i64>,
    international: Vec<i64>,
}

impl Purses {
    fn of(stock: &[i32], nodes: usize) -> Self {
        let mut lots = LotBook::default();
        for (cell, &units) in stock.iter().enumerate() {
            assert!(lots.consign_at(cell, Account::Households(0), units, BUY));
        }
        Self {
            goods: stock.len(),
            nodes,
            lots,
            arrived: vec![0; stock.len() * nodes],
            merchants: vec![PLENTY; nodes],
            households: vec![0; nodes],
            national: vec![0; nodes],
            international: vec![PLENTY; 2],
        }
    }

    /// The buying price everywhere, except for the good each way is there for.
    fn prices(&self, ways: &[Way]) -> Vec<i32> {
        let mut price = vec![BUY; self.goods * self.nodes];
        for (k, way) in ways.iter().enumerate() {
            if let Some(good) = way.good {
                price[(k + 1) * self.goods + good] = DEAR;
            }
        }
        price
    }

    fn flow(
        &mut self,
        cross_flow: Fx,
        capacity: i64,
        weights: &[i32],
        ways: &[Way],
        table: &RouteTable,
    ) {
        let (goods, nodes, routes) = (self.goods, self.nodes, ways.len());
        let price = self.prices(ways);
        let (one, none) = (vec![Fx::ONE_RAW; nodes], vec![0i64; nodes]);
        let at_place = |value: i64| -> Vec<i64> {
            (0..nodes).map(|n| if n == 0 { value } else { 0 }).collect()
        };
        let ends = ways.iter().map(|w| i32::from(w.abroad));
        let continent: Vec<i32> = std::iter::once(0).chain(ends).collect();
        let row = |count: usize| -> Vec<i32> { (0..count as i32).collect() };
        let job = FlowJob {
            category_count: 1,
            flow_share_raw: Fx::from_permille(500).raw(),
            licensed_share_raw: Fx::ONE_RAW,
            base_good_count: goods as i32,
            cross_flow_raw: cross_flow.raw(),
            continent_count: 2,
            coin_rate: &[Fx::ONE_RAW; 4],
            exchange_fee_raw: 0,
            international: &mut self.international,
            national: &mut self.national,
            wage_raw: Fx::from_permille(200).raw(),
            household_cash: &mut self.households,
            detail: &vec![0; nodes],
            continent: &continent,
            parent: &vec![-1; nodes],
            capacity: &at_place(capacity),
            spend_raw: &one,
            min_margin_raw: &none,
            vehicle_unit_raw: &one,
            vehicle_danger_raw: &one,
            category_specialty: &vec![0; nodes],
            tariff: &none,
            surcharge: &none,
            out_start: &vec![0; nodes],
            out_count: &at_place(routes as i64)
                .iter()
                .map(|&c| c as i32)
                .collect::<Vec<_>>(),
            route_index: &row(routes),
            routes: table,
            route_cost_raw: &one[..routes],
            route_budget: &mut vec![0; routes],
            route_expected_loss: &expected_losses(ways),
            cell_start: &row(nodes)
                .iter()
                .map(|n| n * goods as i32)
                .collect::<Vec<_>>(),
            cell_count: &vec![goods as i32; nodes],
            cell_good: &row(goods).repeat(nodes),
            good_category: &vec![0; goods],
            good_weight: weights,
            license_row: &vec![0; nodes],
            licensed: &vec![0; goods],
            price: &price,
            node_float: &row(nodes),
            imports: &mut vec![0; nodes],
            tolls_taken: &mut TollsTaken::default(),
        };
        let home = row(nodes);
        let mut carriers: Vec<_> = (0..nodes).map(|n| vec![(n, PLENTY)]).collect();
        let owners = OwnedFlow {
            cutoff: u64::MAX,
            lots: &mut self.lots,
            sold: &mut vec![0; goods * nodes],
            deposited: &mut self.arrived,
            carriers: &mut carriers,
            merchant_cash: &mut self.merchants,
            merchant_home: &home,
            facility_cash: &mut [],
            group_cash: &mut [],
            liens: &mut Default::default(),
            player_cash: &mut [],
            merchant_group: &[],
            facility_group: &[],
            sovereign: &mut Default::default(),
            names: &Default::default(),
        };
        let mut job = job;
        job.execute_recording(&mut Journal::default(), 1, None, owners);
    }

    fn week(&self) -> Week {
        let here = |cell| i64::from(self.lots.owned_by(cell, Account::Households(0)));
        let arrived = |end: &[i32]| end.iter().map(|&units| i64::from(units)).sum();
        let purses = [
            &self.merchants,
            &self.households,
            &self.national,
            &self.international,
        ];
        Week {
            moved: self
                .arrived
                .chunks(self.goods)
                .skip(1)
                .map(arrived)
                .collect(),
            left: (0..self.goods).map(here).collect(),
            coins: purses.into_iter().flatten().sum(),
        }
    }
}

#[test]
fn a_way_with_nothing_worth_carrying_takes_no_part() {
    let alone = run(120, &[1000], &[1], &[way(0, 2)]);
    let crowded = run(120, &[1000], &[1], &[idle(), way(0, 2), idle(), idle()]);
    assert_eq!(alone.moved, [60]);
    assert_eq!(crowded.moved, [0, 60, 0, 0]);
}

#[test]
fn wants_that_fit_are_not_cut() {
    let ways = [way(0, 1), way(1, 3), idle()];
    let free = run(PLENTY, &[1000, 20], &[2, 1], &ways);
    let load = |week: &Week| 2 * week.moved[0] + 3 * week.moved[1];
    assert!(free.moved[0] > 10 * free.moved[1] && free.moved[1] > 0);
    assert_eq!(run(load(&free), &[1000, 20], &[2, 1], &ways), free);
    assert_ne!(run(load(&free) - 1, &[1000, 20], &[2, 1], &ways), free);
}

#[test]
fn wants_above_the_capacity_are_cut_in_the_same_proportion() {
    let ways = [way(0, 1), way(1, 1)];
    let free = run(PLENTY, &[3000, 1000], &[1, 1], &ways);
    let cut = run(400, &[3000, 1000], &[1, 1], &ways);
    let total: i64 = free.moved.iter().sum();
    assert!(total > 400);
    let parts: Vec<i64> = free.moved.iter().map(|w| 400 * w / total).collect();
    assert_eq!(cut.moved, parts);
}

#[test]
fn equal_wants_above_the_capacity_get_equal_parts() {
    // A way of more weeks wants more capacity for the same units, so the weeks are equal here.
    let ways = [way(0, 2), way(1, 2), way(2, 2)];
    let week = run(100, &[1000; 3], &[1; 3], &ways);
    assert_eq!(week.moved, [100 / 3 / 2; 3]);
}

#[test]
fn the_parts_never_pass_the_capacity() {
    let ways = [way(0, 1), way(1, 5), way(0, 3), way(2, 8), idle()];
    let (stock, weights) = ([900, 400, 7], [1, 4, 9]);
    for capacity in [1, 2, 17, 100, 999, 5000, 50_000] {
        let week = run(capacity, &stock, &weights, &ways);
        let good = [0, 1, 0, 2];
        let used: i64 = (0..4)
            .map(|k| week.moved[k] * i64::from(weights[good[k]]) * i64::from(ways[k].weeks))
            .sum();
        assert!(used <= capacity, "{used} of {capacity}");
        if capacity >= 100 {
            assert!(used > 0);
        }
    }
}

#[test]
fn a_way_abroad_wants_nothing_while_that_flow_is_off() {
    let abroad = Way {
        abroad: true,
        ..way(1, 1)
    };
    let week = run(100, &[1000, 1000], &[1, 1], &[abroad, way(0, 1)]);
    assert_eq!(week.moved, [0, 100]);
}

#[test]
fn a_want_abroad_that_fits_is_not_cut() {
    let ways = [
        Way {
            abroad: true,
            ..way(0, 2)
        },
        way(1, 1),
    ];
    let half = |capacity| {
        run_across(
            Fx::from_permille(500),
            capacity,
            &[1000, 500],
            &[2, 1],
            &ways,
        )
    };
    let free = half(PLENTY);
    assert!(free.moved[0] > 0 && free.moved[1] > 0);
    assert_eq!(half(4 * free.moved[0] + free.moved[1]), free);
}

#[test]
fn coins_and_goods_are_conserved_and_two_runs_are_equal() {
    let lossy = |good, weeks, abroad, loss_permille| Way {
        abroad,
        loss_permille,
        ..way(good, weeks)
    };
    // One way for each good, so what left the place went by it.
    let ways = [
        way(0, 1),
        lossy(1, 2, false, 200),
        lossy(2, 1, true, 0),
        lossy(3, 3, true, 300),
        idle(),
    ];
    let stock = [777, 333, 500, 900];
    let week = || run_across(Fx::from_permille(500), 900, &stock, &[1, 3, 2, 1], &ways);
    let after = week();
    // A purse for every place, and two reserves.
    assert_eq!(after.coins, (ways.len() as i64 + 3) * PLENTY);
    for (k, way) in ways.iter().enumerate().take(stock.len()) {
        let sent = i64::from(stock[k]) - after.left[k];
        let lost = sent - after.moved[k];
        let due = sent * way.loss_permille;
        assert!(
            (lost * 1000 - due).abs() < 1000,
            "way {k}: {lost} of {sent}"
        );
        assert!(sent > 0 && (lost > 0) == (due > 0), "way {k}");
    }
    assert_eq!(after, week());
}

/// A want past the number range is the greatest there is, and takes the whole capacity.
#[test]
fn a_want_past_the_number_range_stays_a_want() {
    let ways = [way(0, i32::MAX), way(1, 1)];
    let week = run(1000, &[i32::MAX, 1000], &[i32::MAX, 1], &ways);
    assert_eq!(week.moved, [0, 0]);
}
