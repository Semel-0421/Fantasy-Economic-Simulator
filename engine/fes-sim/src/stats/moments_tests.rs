use crate::economy::MarketStore;
use crate::stats::aggregate::{current_quarter, QuarterStats, Scope, Sold};
use crate::stats::journal_tests::fixture;
use crate::stats::series::demand_moments::{close_quarter, observe_week, week_units, DemandBook};
use crate::stats::series::price_moments::PriceMoments;
use crate::stats::{Account, GoodsRecord};
use crate::world::NodeTable;
use crate::Simulation;
use fes_core::{Fx, WorldLevel};
use std::collections::BTreeMap;

const LAMBDA_WEEK: i64 = 948;
const LAMBDA_QUARTER: i64 = 841;
const Q32: f64 = 4_294_967_296.0;

/// One market cell of the fixture, priced by hand.
struct Rig {
    sim: Simulation,
    moments: PriceMoments,
    period: u32,
}

impl Rig {
    fn new(period: u32) -> Self {
        Self {
            sim: fixture(),
            moments: PriceMoments::default(),
            period,
        }
    }

    fn week(&mut self, before: i32, now: i32, due: bool) {
        let ctx = self.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let markets = ctx.world.get_mut::<MarketStore>();
        (markets.prev_price[0], markets.price[0]) = (before, now);
        let lambda = Fx::from_permille(LAMBDA_WEEK);
        let (due, periods) = ([due; WorldLevel::COUNT], [self.period; WorldLevel::COUNT]);
        self.moments
            .observe_week(nodes, markets, due, periods, lambda);
    }

    /// Mean and variance of cell 0 as numbers.
    fn figures(&self) -> (f64, f64) {
        (
            self.moments.mean[0] as f64 / Q32,
            self.moments.var[0] as f64 / Q32,
        )
    }

    fn alternate(&mut self, a: i32, b: i32, steps: usize) {
        for step in 0..steps {
            let (before, now) = if step % 2 == 0 { (a, b) } else { (b, a) };
            self.week(before, now, true);
        }
    }
}

#[test]
fn a_steady_price_has_zero_mean_and_variance() {
    let mut rig = Rig::new(1);
    for _ in 0..20 {
        rig.week(500, 500, true);
    }
    assert_eq!(rig.moments.of(0), Some((0, 0)));
}

#[test]
fn a_price_that_doubles_every_step_has_mean_ln2_per_period() {
    for period in [1, 4] {
        let mut rig = Rig::new(period);
        for step in 0..20 {
            rig.week(1 << step, 1 << (step + 1), true);
        }
        let (mean, var) = rig.figures();
        let near = 2.0_f64.powi(-10);
        let off = mean * f64::from(period) - std::f64::consts::LN_2;
        assert!(off.abs() < near, "{off}");
        assert!((0.0..near).contains(&var), "{var}");
    }
}

#[test]
fn a_four_week_cell_moves_only_on_its_step() {
    let mut rig = Rig::new(4);
    rig.week(100, 150, true);
    rig.week(150, 120, true);
    let before = rig.moments.clone();
    for _ in 0..3 {
        rig.week(150, 120, false);
        assert_eq!(rig.moments, before);
    }
    rig.week(120, 130, true);
    assert_ne!(rig.moments, before);
    assert_eq!(rig.moments.weeks[0], 12);
}

#[test]
fn weeks_stop_at_52() {
    for period in [1, 4] {
        let mut rig = Rig::new(period);
        rig.alternate(100, 101, 60);
        assert_eq!(rig.moments.weeks[0], 52);
    }
}

#[test]
fn no_figure_under_13_weeks() {
    let mut rig = Rig::new(1);
    assert_eq!(rig.moments.of(0), None);
    rig.alternate(100, 101, 12);
    assert_eq!(rig.moments.of(0), None);
    rig.alternate(100, 101, 1);
    assert!(rig.moments.of(0).is_some());
}

#[test]
fn an_alternating_price_has_positive_variance_and_near_zero_mean() {
    let mut rig = Rig::new(1);
    // The first change alone sets the mean, so the pair starts from a steady week.
    rig.week(100, 100, true);
    rig.alternate(100, 200, 40);
    let (mean, var) = rig.figures();
    assert!(var > 0.0);
    // The mean m of moves of +-ln 2 settles where m = (1 - l) ln 2 - l m, so it swings between
    // plus and minus (1 - l) / (1 + l) ln 2.
    let taken = 1.0 - LAMBDA_WEEK as f64 / 1000.0;
    let swing = taken / (2.0 - taken) * std::f64::consts::LN_2;
    assert!(mean.abs() < 1.2 * swing && swing < 0.02, "{mean}");
}

/// `(2l / (1 + l))^2 * ln(ratio)^2`: the limit of the variance of a move that turns every week.
fn check_alternating_variance(high: i32) {
    let mut rig = Rig::new(1);
    rig.alternate(10_000, high, 200);
    let lambda = LAMBDA_WEEK as f64 / 1000.0;
    let expected = (2.0 * lambda / (1.0 + lambda) * (f64::from(high) / 10_000.0).ln()).powi(2);
    let (_, var) = rig.figures();
    assert!((var / expected - 1.0).abs() < 0.1, "{var} for {expected}");
}

#[test]
fn a_one_percent_move_has_its_variance() {
    check_alternating_variance(10_100);
}

#[test]
fn a_tenth_of_a_percent_move_has_its_variance() {
    check_alternating_variance(10_010);
}

#[test]
fn moments_do_not_overflow_at_the_price_limits() {
    for period in [1, 4] {
        let mut rig = Rig::new(period);
        rig.alternate(1, i32::MAX, 200);
        assert!((0..i64::MAX).contains(&rig.moments.var[0]));
        assert!(rig.moments.var[0] > 0);
    }
}

#[test]
fn a_good_without_base_demand_has_a_volatility() {
    let mut sim = fixture();
    for _ in 0..30 {
        sim.step().unwrap();
    }
    let markets = sim.world().get::<MarketStore>();
    let moments = &sim.world().stats_series.prices;
    let found = (0..markets.cell_count())
        .filter(|&cell| markets.good_base_demand[markets.cell_good[cell] as usize] == 0)
        .filter_map(|cell| moments.of(cell))
        .any(|(_, var)| var > 0);
    assert!(found);
}

#[test]
fn the_demand_variance_of_constant_sales_is_zero() {
    let mut book = DemandBook::new();
    let units = BTreeMap::from([((Scope::World, 3), 40)]);
    for _ in 0..60 {
        observe_week(&mut book, &units, Fx::from_permille(LAMBDA_WEEK));
    }
    let row = book[&(Scope::World, 3)];
    assert_eq!((row.mean_units, row.var_units), (40 * Fx::ONE_RAW, 0));
    assert_eq!(row.weeks, 52);
    observe_week(&mut book, &BTreeMap::new(), Fx::from_permille(LAMBDA_WEEK));
    let quiet = book[&(Scope::World, 3)];
    assert!(quiet.mean_units < row.mean_units && quiet.var_units > 0);
}

/// A quarter in which one good sold so many units for so many coins.
fn sold(units: i64, value: i64) -> QuarterStats {
    QuarterStats {
        seller_units: BTreeMap::from([((Scope::World, 3, -1), Sold { units, value })]),
        ..Default::default()
    }
}

fn closed(quarters: impl IntoIterator<Item = (i64, i64)>) -> DemandBook {
    let mut book = DemandBook::new();
    for (units, value) in quarters {
        let lambda = Fx::from_permille(LAMBDA_QUARTER);
        close_quarter(&mut book, &sold(units, value), lambda);
    }
    book
}

#[test]
fn a_falling_price_with_rising_sales_gives_a_negative_cov() {
    let book = closed((0..8).map(|n| (100 + 20 * n, (100 + 20 * n) * (50 - 4 * n))));
    let row = book[&(Scope::World, 3)];
    assert_eq!(row.quarters, 8);
    assert!(row.cov < 0 && row.var_ln_p > 0, "{row:?}");
}

#[test]
fn a_constant_elasticity_is_recovered() {
    let prices = [1000_i64, 1250, 800, 1100].into_iter().cycle().take(12);
    let book = closed(prices.map(|p| (10_000_000_000 / (p * p), 10_000_000_000 / (p * p) * p)));
    let row = book[&(Scope::World, 3)];
    let elasticity = row.cov as f64 / row.var_ln_p as f64;
    assert!((elasticity + 2.0).abs() < 0.04, "{elasticity}");
}

#[test]
fn a_quarter_of_zero_value_changes_no_moment() {
    let before = closed([(100, 500), (120, 540)]);
    // Given away, and a unit value under one raw step.
    let after = closed([(100, 500), (120, 540), (90, 0), (1 << 40, 3)]);
    assert_eq!(after, before);
    assert!(closed([(90, 0)]).is_empty());
}

#[test]
fn the_weekly_units_of_a_quarter_sum_to_its_seller_units() {
    let mut sim = fixture();
    for _ in 0..13 {
        sim.step().unwrap();
    }
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let quarter = seller_units(ctx.world.stats_history.quarters.back().unwrap());
    let period = ctx.world.journal_archive.read_period(12).unwrap().unwrap();
    ctx.world.journal = period.journal;
    let mut weekly = BTreeMap::new();
    for week in (0..13).rev() {
        for (key, units) in week_units(&ctx.world, nodes, week) {
            *weekly.entry(key).or_insert(0) += units;
        }
        // The pass reads the tail only.
        ctx.world.journal.goods.retain(|sale| sale.turn < week);
    }
    assert!(quarter
        .keys()
        .any(|(scope, _)| matches!(scope, Scope::Region(_))));
    assert_eq!(weekly, quarter);
}

fn seller_units(stats: &QuarterStats) -> BTreeMap<(Scope, i32), i64> {
    let mut units = BTreeMap::new();
    for (&(scope, good, _), sold) in &stats.seller_units {
        *units.entry((scope, good)).or_insert(0) += sold.units;
    }
    units
}

#[test]
fn a_sale_before_a_move_stays_at_the_old_node() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    world.journal.clear();
    let merchant = Account::Merchant(0);
    let old = merchant.node(world);
    let region = |node| nodes.ancestor_at(node, WorldLevel::Region);
    let new = (0..nodes.count() as i32)
        .find(|&node| {
            let same_continent = nodes.continent[node as usize] == nodes.continent[old as usize];
            same_continent && region(node) >= 0 && region(node) != region(old)
        })
        .unwrap();
    let mut sale = GoodsRecord {
        seller: merchant,
        buyer: Account::Households(old),
        good: 0,
        qty: 3,
        value: 9,
        turn: 0,
    };
    world.journal.record_goods(sale);
    world.journal.record_relocation_location(merchant, old, 0);
    world.get_mut::<crate::agents::AgentTable>().home[0] = new;
    sale.qty = 5;
    world.journal.record_goods(sale);
    let weekly = week_units(world, nodes, 0);
    assert_eq!(weekly, seller_units(&current_quarter(world, nodes)));
    assert_eq!(weekly[&(Scope::Region(region(old)), 0)], 3);
    assert_eq!(weekly[&(Scope::Region(region(new)), 0)], 5);
    assert_eq!(weekly[&(Scope::World, 0)], 8);
}
