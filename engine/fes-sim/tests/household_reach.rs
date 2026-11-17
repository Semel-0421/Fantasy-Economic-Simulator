//! Economy-flow spec 13.1: when a household's own cell for a good is short, the rest of its wish is
//! bought from its ancestor markets, nearest first, paid at that market's price into that market's
//! traders' float; the signals are booked on the market that sold. The own cell goes first.
mod common;

use common::{assert_conserved, build_sample};
use fes_core::{GoodId, WorldLevel};
use fes_sim::agents::{HouseholdSpendingSystem, PurseState};
use fes_sim::economy::{HouseholdCash, MarketStore, PricingSystem};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};

/// Plenty of units on a shelf.
const FULL: i32 = 1_000_000;

/// A village, its market town (the nearest ancestor that carries goods) and a household good both
/// carry.
struct Setup {
    village: usize,
    city: usize,
    village_cell: usize,
    city_cell: usize,
}

fn setup(sim: &Simulation) -> Setup {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    for village in 0..nodes.count() {
        if nodes.level_of(village as i32) != WorldLevel::Village {
            continue;
        }
        let mut city = nodes.parent[village];
        while city >= 0 && m.market_cell_count[city as usize] == 0 {
            city = nodes.parent[city as usize];
        }
        if city < 0 {
            continue;
        }
        let start = m.market_cell_start[village] as usize;
        let end = start + m.market_cell_count[village] as usize;
        let mut best: Option<Setup> = None;
        for vc in start..end {
            let good = m.cell_good[vc];
            // Bought, not grown at home.
            if m.good_base_demand[good as usize] <= 0
                || ctx.services.database.good(GoodId(good)).traits.home_output > 0
            {
                continue;
            }
            let Some(cc) = m.try_find_cell(city as usize, good) else {
                continue;
            };
            // The good the households wish most of, so that a wish is worth splitting.
            let wishes = |c: usize| m.good_base_demand[m.cell_good[c] as usize];
            if best
                .as_ref()
                .is_none_or(|b| wishes(vc) > wishes(b.village_cell))
            {
                best = Some(Setup {
                    village,
                    city: city as usize,
                    village_cell: vc,
                    city_cell: cc,
                });
            }
        }
        if let Some(best) = best {
            return best;
        }
    }
    panic!("a village whose market town carries one of its household goods");
}

/// Every shelf full except the village's cell of the good (`own` units) and every shelf of the
/// market town except its cell of the good (empty); only the village's households hold coins.
fn isolate(sim: &mut Simulation, s: &Setup, own: i32) {
    let w = &mut sim.context_mut().world;
    let m = w.get_mut::<MarketStore>();
    for c in 0..m.cell_count() {
        m.stock[c] = FULL;
        m.supply[c] = 0;
        m.demand[c] = 0;
        m.input_bid[c] = 0;
    }
    let city = s.city;
    let (start, count) = (
        m.market_cell_start[city] as usize,
        m.market_cell_count[city] as usize,
    );
    for c in start..start + count {
        m.stock[c] = 0;
    }
    m.stock[s.city_cell] = FULL;
    m.stock[s.village_cell] = own;
    let cash = w.get_mut::<HouseholdCash>();
    cash.cash.fill(0);
    cash.cash[s.village] = 1_000_000_000;
}

/// One pricing step and the hand-over to the floats; returns what the city's cell was asked for.
fn one_turn(sim: &mut Simulation, s: &Setup) -> i64 {
    PricingSystem::default()
        .execute(sim.context_mut())
        .expect("pricing");
    let asked = i64::from(sim.world().get::<MarketStore>().demand[s.city_cell]);
    HouseholdSpendingSystem
        .execute(sim.context_mut())
        .expect("household spending");
    asked
}

fn floats(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<PurseState>().float.clone()
}

#[test]
fn household_buys_from_the_city_when_the_village_is_empty() {
    let mut sim = build_sample(&[]);
    let s = setup(&sim);
    isolate(&mut sim, &s, 0);
    let cash_before = sim.world().get::<HouseholdCash>().cash[s.village];
    let asked = one_turn(&mut sim, &s);
    assert!(
        asked > 0,
        "the village's households asked the city for the good"
    );
    let cash_after = sim.world().get::<HouseholdCash>().cash[s.village];
    assert!(cash_after < cash_before, "and paid for it");
    // The signal is booked on the market that sold: the village's cell saw no sale.
    let m = sim.world().get::<MarketStore>();
    assert_eq!(
        0, m.demand[s.village_cell],
        "the village cell's demand is stepped away"
    );
}

/// The town trades through another purse than the village; returns the village's purse and the
/// town's.
fn split_purses(sim: &mut Simulation, s: &Setup) -> (usize, usize) {
    let purses = sim.context_mut().world.get_mut::<PurseState>();
    let village_float = purses.node_float[s.village] as usize;
    let other = 1 - village_float;
    purses.node_float[s.city] = other as i32;
    (village_float, other)
}

#[test]
fn payment_goes_to_the_selling_market_float() {
    let mut sim = build_sample(&[]);
    let s = setup(&sim);
    // Baseline: the shelf at home is full, so the village sells everything its households buy.
    isolate(&mut sim, &s, FULL);
    let (village_float, city_float) = split_purses(&mut sim, &s);
    let before = floats(&sim);
    assert_eq!(0, one_turn(&mut sim, &s));
    let at_home = floats(&sim)[village_float] - before[village_float];
    assert_eq!(before[city_float], floats(&sim)[city_float]);

    let mut sim = build_sample(&[]);
    isolate(&mut sim, &s, 0);
    split_purses(&mut sim, &s);
    let before = floats(&sim);
    let asked = one_turn(&mut sim, &s);
    assert!(asked > 0);
    let after = floats(&sim);
    let price = i64::from(sim.world().get::<MarketStore>().price[s.city_cell]);
    assert_eq!(
        asked * price,
        after[city_float] - before[city_float],
        "the units the town sold are paid at its price into its float"
    );
    assert!(
        after[village_float] - before[village_float] < at_home,
        "the village's float misses what the village did not sell"
    );
}

#[test]
fn money_is_conserved_with_household_reach() {
    let mut sim = build_sample(&[]);
    let villages: Vec<usize> = {
        let nodes = sim.context().services.get::<NodeTable>();
        (0..nodes.count())
            .filter(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
            .collect()
    };
    for t in 0..80 {
        // Empty every village shelf: the households must reach up the chain.
        let m = sim.context_mut().world.get_mut::<MarketStore>();
        for &v in &villages {
            let start = m.market_cell_start[v] as usize;
            for c in start..start + m.market_cell_count[v] as usize {
                m.stock[c] = 0;
                m.supply[c] = 0;
            }
        }
        sim.step().expect("step");
        assert_conserved(&sim, &format!("turn {t}"));
    }
}

#[test]
fn own_cell_first() {
    let s = setup(&build_sample(&[]));
    // Nothing on the village shelf: the town is asked for the whole wish.
    let mut empty = build_sample(&[]);
    isolate(&mut empty, &s, 0);
    let wish = one_turn(&mut empty, &s);
    assert!(wish > 1, "a wish worth splitting: {wish}");
    // A few units on the shelf: those first, the town is asked for the rest.
    let own = 1;
    let mut some = build_sample(&[]);
    isolate(&mut some, &s, own);
    assert_eq!(wish - i64::from(own), one_turn(&mut some, &s));
    // Plenty on the shelf: the town is not asked at all.
    let mut full = build_sample(&[]);
    isolate(&mut full, &s, FULL);
    assert_eq!(0, one_turn(&mut full, &s));
}
