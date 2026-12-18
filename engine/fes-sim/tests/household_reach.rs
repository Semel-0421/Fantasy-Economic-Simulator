//! Economy-flow spec 13.1: when a household's own cell for a good is short, the rest of its wish is
//! bought from its ancestor markets, nearest first, paid at that market's price to its seller; the signals are booked on the market that sold. The own cell goes first.
use crate::common;

use common::{assert_conserved, build_sample};
use fes_core::{GoodId, WorldLevel};
use fes_sim::agents::{GroupTable, HouseholdSpendingSystem};
use fes_sim::economy::{HouseholdCash, MarketStore, PricingSystem};
use fes_sim::world::{NodeTable, RoadDistances};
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
    let count = sim.world().get::<MarketStore>().cell_count();
    let m = sim.world().get::<MarketStore>();
    let start = m.market_cell_start[s.city] as usize;
    let city = start..start + m.market_cell_count[s.city] as usize;
    for cell in 0..count {
        let units = if cell == s.village_cell {
            own
        } else if city.contains(&cell) && cell != s.city_cell {
            0
        } else {
            FULL
        };
        common::set_market_offer(sim, cell, units);
    }
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    m.demand.fill(0);
    m.input_bid.fill(0);
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    cash.cash.fill(0);
    cash.cash[s.village] = 1_000_000_000;
}

/// The village's other shelves empty too: the good under test is all its households can buy.
fn only_the_good(sim: &mut Simulation, s: &Setup) {
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    let start = m.market_cell_start[s.village] as usize;
    for c in start..start + m.market_cell_count[s.village] as usize {
        if c != s.village_cell {
            common::clear_market_cell(m, c);
        }
    }
}

/// What a turn did to the households' reach purchases.
struct Turn {
    /// Units each market sold up the chain, by node.
    sold: Vec<i64>,
    /// Coins each market was paid for them, by node.
    paid: Vec<i64>,
}

/// One pricing step and the payment to the sellers. Units are the coins paid divided by the
/// price of the good at that market before the step.
fn one_turn(sim: &mut Simulation, s: &Setup) -> Turn {
    let before: Vec<i64> = {
        let m = sim.world().get::<MarketStore>();
        let nodes = sim.context().services.get::<NodeTable>();
        let good = m.cell_good[s.village_cell];
        (0..nodes.count())
            .map(|n| {
                m.try_find_cell(n, good)
                    .map_or(1, |c| i64::from(m.price[c]))
            })
            .collect()
    };
    PricingSystem::default()
        .execute(sim.context_mut())
        .expect("pricing");
    let paid = sim.world().get::<HouseholdCash>().reach_in.clone();
    HouseholdSpendingSystem
        .execute(sim.context_mut())
        .expect("household spending");
    let sold = paid.iter().zip(&before).map(|(p, b)| p / b).collect();
    Turn { sold, paid }
}

fn stock(sim: &Simulation, cell: usize) -> i64 {
    i64::from(sim.world().get::<MarketStore>().owned_units(cell))
}

fn villages(sim: &Simulation) -> Vec<usize> {
    let nodes = sim.context().services.get::<NodeTable>();
    (0..nodes.count())
        .filter(|&n| nodes.level_of(n as i32) == WorldLevel::Village)
        .collect()
}

/// Every village shelf empty: the households must reach up the chain.
fn drain(sim: &mut Simulation, villages: &[usize]) {
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    for &v in villages {
        let start = m.market_cell_start[v] as usize;
        for c in start..start + m.market_cell_count[v] as usize {
            common::clear_market_cell(m, c);
        }
    }
}

#[test]
fn household_buys_from_the_city_when_the_village_is_empty() {
    let mut sim = build_sample(&[]);
    let s = setup(&sim);
    isolate(&mut sim, &s, 0);
    let cash_before = sim.world().get::<HouseholdCash>().cash[s.village];
    let turn = one_turn(&mut sim, &s);
    assert!(
        turn.sold[s.city] > 0,
        "the village's households asked the city for the good"
    );
    let cash_after = sim.world().get::<HouseholdCash>().cash[s.village];
    assert!(cash_after < cash_before, "and paid for it");
}

#[test]
fn reach_pays_the_owner_at_the_selling_market() {
    let mut sim = build_sample(&["households.luxury_tax_permille,0"]);
    let s = setup(&sim);
    isolate(&mut sim, &s, 0);
    let fes_sim::stats::Account::Group(seller) = common::market_seller(&mut sim, s.city) else {
        unreachable!()
    };
    let before = sim.world().get::<GroupTable>().cash[seller as usize];
    let turn = one_turn(&mut sim, &s);
    assert!(turn.sold[s.city] > 0);
    assert_eq!(
        sim.world().get::<GroupTable>().cash[seller as usize] - before,
        turn.paid[s.city]
    );
}

#[test]
#[ignore = "long gate: 80 turns, with a save/load copy for 20 of them"]
fn money_is_conserved_with_household_reach() {
    let mut sim = build_sample(&[]);
    let villages = villages(&sim);
    let mut reached = 0i64;
    for t in 0..80 {
        drain(&mut sim, &villages);
        if t < 20 {
            // The same turn's pricing alone, on a copy, shows what was bought up the chain.
            let services = &sim.context().services;
            let mut copy = Simulation::load(
                (*services.database).clone(),
                (*services.map).clone(),
                &sim.save(),
            )
            .expect("load");
            PricingSystem::default()
                .execute(copy.context_mut())
                .expect("pricing");
            reached += copy
                .world()
                .get::<HouseholdCash>()
                .reach_in
                .iter()
                .sum::<i64>();
        }
        sim.step().expect("step");
        assert_conserved(&sim, &format!("turn {t}"));
    }
    assert!(reached > 0, "households bought up the chain");
}

#[test]
fn own_cell_first() {
    let s = setup(&build_sample(&[]));
    // Nothing on the village shelf: the town is asked for the whole wish.
    let mut empty = build_sample(&[]);
    isolate(&mut empty, &s, 0);
    let wish = one_turn(&mut empty, &s).sold[s.city];
    assert!(wish > 1, "a wish worth splitting: {wish}");
    // A few units on the shelf: those first, the town is asked for the rest.
    let own = 1;
    let mut some = build_sample(&[]);
    isolate(&mut some, &s, own);
    assert_eq!(wish - i64::from(own), one_turn(&mut some, &s).sold[s.city]);
    // Plenty on the shelf: the town is not asked at all.
    let mut full = build_sample(&[]);
    isolate(&mut full, &s, FULL);
    assert_eq!(0, one_turn(&mut full, &s).sold[s.city]);
}

#[test]
fn reach_is_limited_by_the_coins_the_households_hold() {
    let s = setup(&build_sample(&[]));
    let mut rich = build_sample(&[]);
    isolate(&mut rich, &s, 0);
    only_the_good(&mut rich, &s);
    let wish = one_turn(&mut rich, &s).sold[s.city];
    assert!(wish > 1);

    // Coins for one unit and a half: one unit is bought, none unpaid.
    let mut poor = build_sample(&[]);
    isolate(&mut poor, &s, 0);
    only_the_good(&mut poor, &s);
    let price = i64::from(poor.world().get::<MarketStore>().price[s.city_cell]);
    let coins = price + price / 2;
    poor.context_mut().world.get_mut::<HouseholdCash>().cash[s.village] = coins;
    let stock_before = stock(&poor, s.city_cell);
    let turn = one_turn(&mut poor, &s);
    assert_eq!(1, turn.sold[s.city], "only what the coins pay for");
    assert_eq!(price, turn.paid[s.city]);
    assert_eq!(
        coins - price,
        poor.world().get::<HouseholdCash>().cash[s.village]
    );
    // What left the town's shelf beyond its own households' units is the one paid unit.
    let mut baseline = build_sample(&[]);
    isolate(&mut baseline, &s, FULL);
    only_the_good(&mut baseline, &s);
    common::set_market_offer(&mut baseline, s.village_cell, FULL);
    one_turn(&mut baseline, &s);
    let drop_poor = stock_before - stock(&poor, s.city_cell);
    let drop_base = i64::from(FULL) - stock(&baseline, s.city_cell);
    assert_eq!(
        1,
        drop_poor - drop_base,
        "one unit left the shelf, paid for"
    );
}

#[test]
fn units_leave_the_sellers_stock_in_the_turn_they_are_paid() {
    let s = setup(&build_sample(&[]));
    let mut base = build_sample(&[]);
    isolate(&mut base, &s, FULL);
    one_turn(&mut base, &s);
    let base_drop = i64::from(FULL) - stock(&base, s.city_cell);
    let base_weekly = base.world().get::<MarketStore>().weekly_demand[s.city_cell];

    let mut sim = build_sample(&[]);
    isolate(&mut sim, &s, 0);
    let turn = one_turn(&mut sim, &s);
    let asked = turn.sold[s.city];
    assert!(asked > 0);
    assert_eq!(
        asked,
        (i64::from(FULL) - stock(&sim, s.city_cell)) - base_drop,
        "the town's stock dropped this turn by the units sold"
    );
    let m = sim.world().get::<MarketStore>();
    assert_eq!(0, m.demand[s.city_cell], "its demand was stepped this turn");
    assert_eq!(
        asked,
        i64::from(m.weekly_demand[s.city_cell] - base_weekly),
        "and the sale shows in its weekly demand"
    );
}

#[test]
fn the_nearest_ancestor_sells_first() {
    let mut sim = build_sample(&[]);
    let s = setup(&sim);
    // A second market town above the first (the first hangs under it for this test).
    let second = {
        let nodes = sim.context().services.get::<NodeTable>();
        let roads = sim.context().services.get::<RoadDistances>();
        (0..nodes.count())
            .find(|&n| {
                n != s.city
                    && nodes.level_of(n as i32) == WorldLevel::City
                    && roads.cost(s.village as i32, n as i32).is_some()
            })
            .expect("a second town within the village's road reach")
    };
    sim.context_mut().services.get_mut::<NodeTable>().parent[s.city] = second as i32;
    // What the town's own households take, which comes before the village's.
    let own_use = {
        let mut base = build_sample(&[]);
        isolate(&mut base, &s, FULL);
        one_turn(&mut base, &s);
        i64::from(FULL) - stock(&base, s.city_cell)
    };
    isolate(&mut sim, &s, 0);
    let good = sim.world().get::<MarketStore>().cell_good[s.village_cell];
    let second_cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(second, good)
        .expect("the second town carries the good");
    {
        // The nearest town holds one unit beyond its own households' use, the second plenty.
        common::set_market_offer(&mut sim, s.city_cell, own_use as i32 + 1);
        common::set_market_offer(&mut sim, second_cell, FULL);
    }
    let turn = one_turn(&mut sim, &s);
    assert_eq!(1, turn.sold[s.city], "the nearest town sells what it has");
    assert!(
        turn.sold[second] > 0,
        "the second town sells the rest of the wish"
    );
}

#[test]
fn save_load_mid_run_with_reach_continues() {
    let mut sim = build_sample(&[]);
    let villages = villages(&sim);
    for _ in 0..12 {
        drain(&mut sim, &villages);
        sim.step().expect("step");
    }
    let services = &sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load");
    assert_eq!(sim.world_hash(), loaded.world_hash());
    for t in 0..12 {
        drain(&mut sim, &villages);
        drain(&mut loaded, &villages);
        sim.step().expect("step");
        loaded.step().expect("step");
        assert_eq!(
            sim.world_hash(),
            loaded.world_hash(),
            "turn {t} after the load"
        );
    }
}

#[test]
fn slow_ancestor_never_keeps_payment_for_undelivered_units() {
    for level in [
        WorldLevel::Region,
        WorldLevel::Nation,
        WorldLevel::Continent,
    ] {
        let mut sim = build_sample(&[]);
        let s = setup(&sim);
        // Use the existing road-connected seller with a slow tier's actual cadence.
        sim.context_mut().services.get_mut::<NodeTable>().level[s.city] = level as u8;
        sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn = 1;
        assert!(!sim.context().is_due(level));
        isolate(&mut sim, &s, 0);
        only_the_good(&mut sim, &s);
        let before = stock(&sim, s.city_cell);
        let money: Vec<_> = (0..common::continent_count(&sim))
            .map(|c| common::continent_money(&sim, c))
            .collect();
        let turn = one_turn(&mut sim, &s);
        let after: Vec<_> = (0..common::continent_count(&sim))
            .map(|c| common::continent_money(&sim, c))
            .collect();
        assert_eq!(money, after, "reach settlement conserves money");
        assert_eq!(
            turn.sold[s.city],
            before - stock(&sim, s.city_cell),
            "every paid unit must leave the slow seller this turn: {level:?}"
        );
        let m = sim.context_mut().world.get_mut::<MarketStore>();
        // A later producer may consume everything left; no household payment may remain booked.
        common::clear_market_cell(m, s.city_cell);
        assert_eq!(
            0, turn.paid[s.city],
            "no payment waits for a later delivery"
        );
    }
}

/// The counterpart of the test above: on the slow tier's own due turn the village's households do
/// reach the seller, every paid unit leaves its shelf, and money is conserved.
#[test]
fn slow_ancestor_sells_to_the_village_on_its_due_turn() {
    for level in [
        WorldLevel::Region,
        WorldLevel::Nation,
        WorldLevel::Continent,
    ] {
        let mut sim = build_sample(&[]);
        let s = setup(&sim);
        sim.context_mut().services.get_mut::<NodeTable>().level[s.city] = level as u8;
        let due_turn = (0..8)
            .find(|&t| {
                sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn = t;
                sim.context().is_due(level)
            })
            .expect("a due turn within the slowest period");
        sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn = due_turn;
        isolate(&mut sim, &s, 0);
        only_the_good(&mut sim, &s);
        let before = stock(&sim, s.city_cell);
        let money: Vec<_> = (0..common::continent_count(&sim))
            .map(|c| common::continent_money(&sim, c))
            .collect();
        let turn = one_turn(&mut sim, &s);
        let after: Vec<_> = (0..common::continent_count(&sim))
            .map(|c| common::continent_money(&sim, c))
            .collect();
        assert_eq!(money, after, "reach settlement conserves money: {level:?}");
        assert!(
            turn.sold[s.city] > 0 && turn.paid[s.city] > 0,
            "the village reaches the slow seller on its due turn: {level:?}"
        );
        assert!(
            before - stock(&sim, s.city_cell) >= turn.sold[s.city],
            "every paid unit leaves the shelf: {level:?}"
        );
    }
}

#[test]
fn necessities_count_only_deliveries_from_the_shared_ancestor() {
    use fes_sim::economy::HouseholdState;
    use fes_sim::stats::Account;

    for due in [true, false] {
        let mut sim = build_sample(&["market.decay_permille,0"]);
        let s = setup(&sim);
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let roads = ctx.services.get::<RoadDistances>();
        let m = ctx.world.get::<MarketStore>();
        let good = m.cell_good[s.city_cell] as usize;
        let other = (0..nodes.count())
            .find(|&n| {
                n != s.village
                    && nodes.level_of(n as i32) == WorldLevel::Village
                    && nodes.parent[n] == s.city as i32
                    && roads.cost(n as i32, s.city as i32).is_some()
                    && m.try_find_cell(n, good as i32).is_some()
            })
            .expect("two villages with the same reachable market");
        if !due {
            ctx.services.get_mut::<NodeTable>().level[s.city] = WorldLevel::Region as u8;
            ctx.clock_mut().turn = 1;
            assert!(!ctx.is_due(WorldLevel::Region));
        }
        let m = ctx.world.get_mut::<MarketStore>();
        for cell in 0..m.cell_count() {
            common::clear_market_cell(m, cell);
        }
        m.demand.fill(0);
        m.good_base_demand.fill(0);
        m.good_base_demand[good] = 100_000;
        assert!(m.consign_owned(s.city_cell, Account::Households(s.city as i32), 1));
        let cash = ctx.world.get_mut::<HouseholdCash>();
        cash.cash.fill(0);
        cash.cash[s.village] = 1_000_000;
        cash.cash[other] = 1_000_000;
        cash.desired.fill(0);
        cash.desired_necessity.fill(0);
        // Prevent the ancestor households from withdrawing their own test lot.
        let households = ctx.world.get_mut::<HouseholdState>();
        households.population[s.city] = 0;
        households.necessity_met.fill(0);
        households.necessity_wanted.fill(0);
        ctx.world.journal.clear();
        PricingSystem::default().execute(ctx).unwrap();
        HouseholdSpendingSystem.execute(ctx).unwrap();
        let households = ctx.world.get::<HouseholdState>();
        let mut total = 0;
        for village in [s.village, other] {
            assert!(households.necessity_wanted[village] > 0);
            let delivered: i64 = ctx
                .world
                .journal
                .goods()
                .iter()
                .filter(|sale| {
                    sale.good == good as i32 && sale.buyer == Account::Households(village as i32)
                })
                .map(|sale| sale.qty)
                .sum();
            assert_eq!(
                households.necessity_met[village], delivered,
                "village {village}, due {due}"
            );
            total += delivered;
        }
        assert_eq!(total, i64::from(due));
    }
}
