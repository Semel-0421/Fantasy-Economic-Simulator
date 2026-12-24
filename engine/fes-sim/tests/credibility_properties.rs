//! Plan 4c C1 rework: properties of credibility and custody over seeded random inputs, drawn with
//! the engine's own `DetRandom` (no property-test dependency).
use crate::common;

use common::banks::assert_full_reserve;
use common::credibility::book_hoard;
use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::DetRandom;
use fes_sim::agents::BankState;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::credibility_math::{
    bond_spread, counted, custody_move, entrusted_share, hoard_cost, hoard_fee, hoard_offer,
    player_part, premium, quality, relieved_spread, trust,
};
use fes_sim::economy::currency::GoldStandardCurrencyModel;
use fes_sim::economy::CurrencyState;
use fes_sim::Simulation;

const CASES: usize = 20_000;

/// A draw in `0..bound` (bound > 0).
fn below(rng: &mut DetRandom, bound: u64) -> i64 {
    (rng.next_u64() % bound) as i64
}

/// Small values and edges more often than a flat draw would give them.
fn amount(rng: &mut DetRandom) -> i64 {
    match below(rng, 4) {
        0 => below(rng, 4),
        1 => below(rng, 2_000),
        2 => below(rng, 1_000_000_000),
        _ => below(rng, 1 << 50),
    }
}

fn permille(rng: &mut DetRandom) -> i64 {
    match below(rng, 5) {
        0 => 0,
        1 => 1000,
        _ => below(rng, 1001),
    }
}

/// Claims are whole: not negative, held at a nation exactly when above 0.
fn assert_claims_sound(sim: &Simulation, what: &str) {
    let bank = sim.world().get::<BankState>();
    let nations = bank.reserve.len() as i32;
    for (g, (&coins, &at)) in bank
        .group_custody
        .iter()
        .zip(&bank.group_custody_nation)
        .enumerate()
    {
        assert!(coins >= 0, "{what}: group {g} claim {coins}");
        assert_eq!(coins > 0, (0..nations).contains(&at), "{what}: group {g}");
        assert_eq!(coins == 0, at == -1, "{what}: group {g}");
    }
}

#[test]
fn full_reserve_and_conservation_hold_every_turn() {
    // Random custody shares each turn (the year-end step sets its own at turn 52).
    let mut rng = DetRandom::new(0xC1_0001);
    let mut sim = build_sample(&[]);
    let mut held = 0;
    for turn in 0..60 {
        for share in &mut sim
            .context_mut()
            .world
            .get_mut::<Credibility>()
            .custody_share
        {
            *share = permille(&mut rng);
        }
        sim.step().expect("step");
        let what = format!("turn {turn}");
        assert_full_reserve(&sim, &what);
        assert_conserved(&sim, &what);
        assert_claims_sound(&sim, &what);
        held += sim
            .world()
            .get::<BankState>()
            .group_custody
            .iter()
            .sum::<i64>();
    }
    assert!(held > 0, "some group entrusted coins");
}

#[test]
fn custody_moves_stay_in_their_bounds() {
    let mut rng = DetRandom::new(0xC1_0002);
    for case in 0..CASES {
        let (custody, target, placing, short) = (
            amount(&mut rng),
            amount(&mut rng),
            amount(&mut rng),
            if below(&mut rng, 3) == 0 {
                amount(&mut rng)
            } else {
                0
            },
        );
        let behind = below(&mut rng, 4) == 0;
        let flight = 1 + below(&mut rng, 1000);
        let m = custody_move(custody, target, placing, short, behind, flight);
        let what = format!(
            "case {case}: custody {custody}, target {target}, placing {placing}, short {short}, \
             behind {behind}, flight {flight} -> {m}"
        );
        assert!(-custody <= m && m <= placing, "{what}");
        if behind || short > 0 {
            assert!(m <= 0, "{what}");
        }
        if behind && custody > 0 {
            assert!(m <= -1, "{what}");
        }
        if short > 0 {
            assert!(m <= -short.min(custody), "{what}");
        }
    }
}

#[test]
fn entrusted_share_and_the_player_cap() {
    let mut rng = DetRandom::new(0xC1_0003);
    for case in 0..CASES {
        let money = amount(&mut rng);
        let custody = below(&mut rng, money as u64 + 1);
        let (deposit, debt, cap) = (amount(&mut rng), amount(&mut rng), amount(&mut rng));
        let what = format!(
            "case {case}: custody {custody}, money {money}, deposit {deposit}, debt {debt}, cap {cap}"
        );
        let alone = entrusted_share(custody, money);
        assert!((0..=1000).contains(&alone), "{what}");
        let part = player_part(deposit, debt, cap);
        assert!((0..=cap).contains(&part), "{what}");
        assert_eq!(
            part,
            player_part((deposit - debt).max(0).min(cap), 0, cap),
            "{what}"
        );
        assert_eq!(player_part(deposit, debt, 0), 0, "{what}");
        let with = entrusted_share(custody + part, money + part);
        assert!((0..=1000).contains(&with), "{what}");
        assert!(with >= alone, "{what}: the player lowered the share");
        assert_eq!(
            entrusted_share(custody + player_part(0, debt, cap), money),
            alone,
            "{what}"
        );
        let more = debt.saturating_add(1 + below(&mut rng, 1000));
        let later = player_part(deposit, more, cap);
        assert!(
            entrusted_share(custody + later, money + later) <= with,
            "{what}: more debt raised the share"
        );
        let (c, p) = counted(custody, money, debt);
        assert!((0..=custody).contains(&c) && p == money, "{what}");
    }
}

#[test]
fn spread_and_relief_are_monotone() {
    let mut rng = DetRandom::new(0xC1_0004);
    for case in 0..CASES {
        let (fiscal, national, spread, relief) = (
            permille(&mut rng),
            permille(&mut rng),
            permille(&mut rng),
            permille(&mut rng),
        );
        let what = format!(
            "case {case}: fiscal {fiscal}, national {national}, spread {spread}, relief {relief}"
        );
        let plain = bond_spread(fiscal, spread);
        let relieved = relieved_spread(plain, national, relief);
        assert!(0 <= relieved && relieved <= plain, "{what}");
        assert_eq!(bond_spread(1000, spread), 0, "{what}");
        assert_eq!(relieved_spread(plain, 0, relief), plain, "{what}");
        let (f2, n2) = (
            (fiscal + below(&mut rng, 1001)).min(1000),
            (national + below(&mut rng, 1001)).min(1000),
        );
        assert!(bond_spread(f2, spread) <= plain, "{what}: fiscal {f2}");
        assert!(
            relieved_spread(bond_spread(f2, spread), n2, relief) <= relieved,
            "{what}: fiscal {f2}, national {n2}"
        );
    }
}

#[test]
fn quality_trust_and_premium_stay_in_range() {
    let mut rng = DetRandom::new(0xC1_0005);
    for case in 0..CASES / 10 {
        let rows: Vec<(i64, i64)> = (0..below(&mut rng, 6))
            .map(|_| (amount(&mut rng) - 1, 1 + below(&mut rng, 1500)))
            .collect();
        let weighted: Vec<i64> = rows.iter().filter(|r| r.0 > 0).map(|r| r.1).collect();
        let what = format!("case {case}: {rows:?}");
        let q = quality(&rows);
        let t = trust(&rows);
        match (weighted.iter().min(), weighted.iter().max()) {
            (Some(&lo), Some(&hi)) => {
                assert!((lo..=hi).contains(&q), "{what}: quality {q}");
                assert!(
                    (lo.min(1000)..=hi.min(1000)).contains(&t),
                    "{what}: trust {t}"
                );
            }
            _ => assert_eq!((q, t), (1000, 1000), "{what}"),
        }
        let value = below(&mut rng, 3000);
        assert!(premium(value, q) >= 1000, "{what}");
        assert!(premium(value, below(&mut rng, 3)) >= 1000, "{what}");
    }
}

/// `coins` cut into up to four orders of at least one coin.
fn orders(rng: &mut DetRandom, coins: i64) -> Vec<i64> {
    let mut left = coins;
    let mut parts = Vec::new();
    while left > 1 && parts.len() < 3 {
        let part = 1 + below(rng, left as u64 - 1);
        parts.push(part);
        left -= part;
    }
    parts.push(left);
    parts
}

/// H5: at one premium no cut of an order pays less or gets more than the whole order, and nobody
/// sells a hoard back for more than it cost.
#[test]
fn no_split_and_no_round_trip_gains_at_the_money_changer() {
    let mut rng = DetRandom::new(0xC3_0001);
    for case in 0..CASES {
        let coins = 1 + amount(&mut rng);
        let premium = 1000 + below(&mut rng, 1500);
        let (markup, fee) = (permille(&mut rng), permille(&mut rng));
        let paid = |coins: i64| {
            let price = hoard_cost(coins, premium, markup);
            price + hoard_fee(price, fee)
        };
        let got = |coins: i64| {
            let price = hoard_offer(coins, premium);
            price - hoard_fee(price, fee)
        };
        let bought: i64 = orders(&mut rng, coins).into_iter().map(paid).sum();
        let sold: i64 = orders(&mut rng, coins).into_iter().map(got).sum();
        let what = format!("case {case}: {coins} at {premium}, markup {markup}, fee {fee}");
        assert!(bought >= paid(coins), "{what}: bought for {bought}");
        assert!(sold <= got(coins), "{what}: sold for {sold}");
        assert!(sold <= bought, "{what}: {bought} to {sold}");
        assert!(fee == 0 || hoard_fee(1, fee) == 1, "{what}: no free order");
        assert!(got(coins) >= 0, "{what}");
    }
}

#[test]
fn exchange_rates_never_panic_and_full_trust_is_neutral() {
    let mut rng = DetRandom::new(0xC1_0006);
    for case in 0..CASES / 10 {
        let n = below(&mut rng, 5) as usize;
        let mut state = CurrencyState::new(n);
        for c in 0..n {
            state.baseline_money_total[c] = 1 + below(&mut rng, 1 << 40);
            state.money_total[c] = below(&mut rng, 1 << 40);
        }
        let trust: Vec<i64> = (0..n).map(|_| below(&mut rng, 1001)).collect();
        let mut drawn = state.clone();
        GoldStandardCurrencyModel::update_rates(&mut drawn, &trust);
        let (mut full, mut none) = (state.clone(), state);
        GoldStandardCurrencyModel::update_rates(&mut full, &vec![1000; n]);
        GoldStandardCurrencyModel::update_rates(&mut none, &[]);
        assert_eq!(full.exchange_rate, none.exchange_rate, "case {case}");
        assert!(
            drawn.exchange_rate.iter().all(|r| r.raw() >= 0),
            "case {case}"
        );
    }
}

#[test]
fn saves_round_trip_with_and_without_claims() {
    let mut sim = build_sample(&[]);
    // Before any claim.
    assert_saved_and_loaded(&sim);
    let mut held = 0;
    for _ in 0..30 {
        sim.context_mut()
            .world
            .get_mut::<Credibility>()
            .custody_share
            .fill(800);
        sim.step().expect("step");
        held = sim.world().get::<BankState>().group_custody.iter().sum();
        if held > 0 {
            break;
        }
    }
    assert!(held > 0, "claims exist");
    check_round_trip(&mut sim, "with claims");
    // Every claim drains at a share of 0.
    sim.context_mut()
        .world
        .get_mut::<Credibility>()
        .custody_share
        .fill(0);
    sim.step().expect("step");
    sim.context_mut()
        .world
        .get_mut::<Credibility>()
        .custody_share
        .fill(0);
    sim.step().expect("step");
    let bank = sim.world().get::<BankState>();
    assert!(bank.group_custody.iter().all(|&c| c == 0), "claims drained");
    check_round_trip(&mut sim, "drained");
    // A hoarded coin (Coinage version 4).
    let half = sim.world().get::<Coinage>().ledger_coins[0] / 2;
    book_hoard(&mut sim, 0, half);
    check_round_trip(&mut sim, "hoarded");
}

/// Saves and loads, then steps both twice: the same hash at each point and equal bank state.
fn check_round_trip(sim: &mut Simulation, what: &str) {
    let s = &sim.context().services;
    let mut loaded = Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
        .unwrap_or_else(|e| panic!("{what}: load: {e:?}"));
    assert_eq!(sim.world_hash(), loaded.world_hash(), "{what}");
    assert_eq!(
        sim.world().get::<BankState>(),
        loaded.world().get::<BankState>(),
        "{what}"
    );
    for step in 0..2 {
        sim.step().expect("step");
        loaded.step().expect("step");
        assert_eq!(sim.world_hash(), loaded.world_hash(), "{what}, step {step}");
    }
}
