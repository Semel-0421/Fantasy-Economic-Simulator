//! Plan 4c Task 2: the standard coin, quality, trust and the exchange rate (spec S1–S5, S3a, S3b).
use crate::common;

use common::coinage::nations_of;
use common::credibility::{book_hoard, build_two_nations};
use common::{build, build_sample, sample_config};
use fes_core::Fx;
use fes_data::{DataError, DataSource};
use fes_sim::economy::coinage::{Coinage, NO_ISSUER};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::credibility_math::{premium, quality, trust};
use fes_sim::economy::currency::GoldStandardCurrencyModel;
use fes_sim::economy::currency_system::CurrencySystem;
use fes_sim::economy::standard_coin::{refresh_standard, StandardCoinChanged};
use fes_sim::economy::CurrencyState;
use fes_sim::pipeline::System;
use fes_sim::{SimEventRecord, Simulation};

fn refresh(sim: &mut Simulation) -> Vec<StandardCoinChanged> {
    let db = std::sync::Arc::clone(&sim.context().services.database);
    refresh_standard(&mut sim.context_mut().world, &db.config, 1)
}

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

/// A continent with a nation, and its nations. The sample has one nation per continent, so a
/// rival row is the same nation's coin at another fineness.
fn shared_continent(sim: &Simulation) -> (usize, Vec<usize>) {
    let continents = cred(sim).standard_issuer.len();
    (0..continents)
        .map(|c| (c, nations_of(sim, c)))
        .find(|(_, nations)| !nations.is_empty())
        .expect("a continent with a nation")
}

/// A state with `indices` as price indices (permille) and full rates updated with `trust`.
fn rates(indices: &[i64], trust: &[i64]) -> CurrencyState {
    let mut state = CurrencyState::new(indices.len());
    for (c, &index) in indices.iter().enumerate() {
        state.baseline_money_total[c] = 1000;
        state.money_total[c] = index;
    }
    GoldStandardCurrencyModel::update_rates(&mut state, trust);
    state
}

fn raw(state: &CurrencyState) -> Vec<i64> {
    state.exchange_rate.iter().map(|r| r.raw()).collect()
}

/// `Fx` division of raw values: (a << 16) / b.
fn quotient(a: i64, b: i64) -> i64 {
    (a << 16) / b
}

#[test]
fn quality_is_the_weighted_value() {
    assert_eq!(quality(&[(600, 1000), (400, 720)]), 888);
}

#[test]
fn empty_circulation_has_quality_one() {
    assert_eq!(quality(&[]), 1000);
    assert_eq!(quality(&[(0, 500)]), 1000);
}

#[test]
fn quality_leaves_the_bonus_out() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).bonus.fill(100);
    refresh(&mut sim);
    assert!(cred(&sim).quality.iter().all(|&q| q == 1000));
}

#[test]
fn premium_never_under_one() {
    assert_eq!(premium(720, 888), 1000);
    assert_eq!(premium(1000, 900), 1111);
}

#[test]
fn standard_starts_at_the_lowest_numbered_nation() {
    let sim = build_sample(&[]);
    for c in 0..cred(&sim).standard_issuer.len() {
        let lowest = nations_of(&sim, c).first().map_or(NO_ISSUER, |&n| n as i32);
        assert_eq!(cred(&sim).standard_issuer[c], lowest, "continent {c}");
    }
}

#[test]
fn standard_needs_a_minimum_share() {
    let mut sim = build_sample(&[]);
    let (c, nations) = shared_continent(&sim);
    let total = sim.world().get::<Coinage>().issued(c as i32);
    // A row worth 1.1 with 4% of the circulating coins.
    let rival = nations[0] as i32;
    let coins = total * 4 / 96;
    sim.context_mut()
        .world
        .get_mut::<Coinage>()
        .book(c as i32, rival, 1100, coins);
    assert!(refresh(&mut sim).is_empty());
    assert_eq!(cred(&sim).standard_issuer[c], nations[0] as i32);
}

#[test]
fn standard_changes_only_past_the_margin() {
    let mut sim = build_sample(&[]);
    let (c, nations) = shared_continent(&sim);
    let n = nations[0] as i32;
    let coins = sim.world().get::<Coinage>().issued(c as i32) / 4;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.book(c as i32, n, 1000, -2 * coins);
    coinage.book(c as i32, n, 1040, coins);
    assert!(refresh(&mut sim).is_empty(), "40‰ is inside the margin");
    sim.context_mut()
        .world
        .get_mut::<Coinage>()
        .book(c as i32, n, 1060, coins);
    let changed = refresh(&mut sim);
    assert_eq!(
        changed,
        vec![StandardCoinChanged {
            continent: c as i32,
            issuer: n,
            fineness: 1060,
            year: 1
        }]
    );
    assert_eq!(cred(&sim).standard_fineness[c], 1060);
}

#[test]
fn the_margin_is_added_to_the_current_value() {
    // S2: higher by more than the margin in permille of value, not by a share of the current value.
    // The current standard is worth 900; a rival at 946 is 46 over (a 5% share would be 45).
    for (rival, changes) in [(946, false), (950, false), (951, true)] {
        let mut sim = build_sample(&[]);
        let (c, nations) = shared_continent(&sim);
        let n = nations[0] as i32;
        // Every coin of the continent moves to the two rows, half each.
        let coinage = sim.context_mut().world.get_mut::<Coinage>();
        let rows: Vec<(i32, i32, i64)> = coinage.rows(c as i32).collect();
        let total: i64 = rows.iter().map(|r| r.2).sum();
        for (issuer, fineness, coins) in rows {
            coinage.book(c as i32, issuer, fineness, -coins);
        }
        coinage.book(c as i32, n, 900, total / 2);
        coinage.book(c as i32, n, rival, total - total / 2);
        let held_now = cred_mut(&mut sim);
        held_now.standard_issuer[c] = n;
        held_now.standard_fineness[c] = 900;
        let changed = refresh(&mut sim);
        assert_eq!(!changed.is_empty(), changes, "rival {rival}");
        let held = if changes { rival } else { 900 };
        assert_eq!(cred(&sim).standard_fineness[c], held, "rival {rival}");
    }
}

#[test]
fn a_standard_under_the_minimum_share_is_replaced_even_by_a_lower_row() {
    let mut sim = build_sample(&[]);
    let (c, nations) = shared_continent(&sim);
    let n = nations[0] as i32;
    let total = sim.world().get::<Coinage>().issued(c as i32);
    let min = sim
        .context()
        .services
        .database
        .config
        .credibility
        .standard_min_share_permille;
    // The current row keeps under the minimum share; a row worth 0.9 holds the rest.
    let kept = total * (min - 1).max(0) / 1000;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.book(c as i32, n, 1000, kept - total);
    coinage.book(c as i32, n, 900, total - kept);
    let changed = refresh(&mut sim);
    assert_eq!(changed.len(), 1);
    assert_eq!(
        (
            cred(&sim).standard_issuer[c],
            cred(&sim).standard_fineness[c]
        ),
        (n, 900)
    );
}

#[test]
fn a_tie_goes_to_the_lowest_issuer() {
    // A continent with two nations: equal rows of both, the current standard held by neither.
    let mut sim = build_two_nations(&[]);
    let c = (0..cred(&sim).standard_issuer.len())
        .find(|&c| nations_of(&sim, c).len() == 2)
        .expect("a continent with two nations");
    let nations = nations_of(&sim, c);
    let (low, high) = (nations[0] as i32, nations[1] as i32);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    let rows: Vec<(i32, i32, i64)> = coinage.rows(c as i32).collect();
    for (issuer, fineness, coins) in rows {
        coinage.book(c as i32, issuer, fineness, -coins);
    }
    coinage.book(c as i32, high, 1000, 5000);
    coinage.book(c as i32, low, 1000, 5000);
    let held_now = cred_mut(&mut sim);
    held_now.standard_issuer[c] = high;
    held_now.standard_fineness[c] = 900;
    let changed = refresh(&mut sim);
    assert_eq!(changed.len(), 1);
    assert_eq!(cred(&sim).standard_issuer[c], low);
    assert_eq!(cred(&sim).standard_fineness[c], 1000);
}

#[test]
fn the_mint_publishes_a_change_of_standard() {
    let mut sim = build_sample(&[]);
    while sim.turn() < 52 {
        sim.step().expect("step");
    }
    let (c, nations) = shared_continent(&sim);
    let n = nations[0] as i32;
    let coins = sim.world().get::<Coinage>().issued(c as i32) / 4;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.book(c as i32, n, 1000, -coins);
    coinage.book(c as i32, n, 1060, coins);
    let events = sim.step().expect("new year").events;
    let published: Vec<StandardCoinChanged> = events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::StandardCoinChanged(change) => Some(*change),
            _ => None,
        })
        .collect();
    assert_eq!(published.len(), 1, "{published:?}");
    assert_eq!(
        (
            published[0].continent,
            published[0].issuer,
            published[0].fineness
        ),
        (c as i32, n, 1060)
    );
    assert_eq!(cred(&sim).standard_fineness[c], 1060);
}

#[test]
fn the_currency_system_reads_the_years_trust() {
    let week = |trust: Option<i64>| {
        let mut sim = build_sample(&[]);
        if let Some(t) = trust {
            cred_mut(&mut sim).trust[1] = t;
        }
        let before = sim.world().get::<CurrencyState>().clone();
        let trust = cred(&sim).trust.clone();
        CurrencySystem
            .execute(sim.context_mut())
            .expect("the rates' week");
        let mut expected = before;
        GoldStandardCurrencyModel::update_rates(&mut expected, &trust);
        let after = sim.world().get::<CurrencyState>();
        assert_eq!(raw(after), raw(&expected));
        raw(after)
    };
    assert_ne!(week(Some(800)), week(None), "lost trust moves the rates");
}

#[test]
fn trust_is_the_weighted_credibility() {
    assert_eq!(trust(&[(600, 1000), (400, 500)]), 800);
    assert_eq!(trust(&[(100, 1100)]), 1000);
}

#[test]
fn lost_trust_weakens_the_exchange_rate() {
    let state = rates(&[1000, 1000], &[1000, 800]);
    let effective = [65536, 81920];
    let average = (effective[0] + effective[1]) / 2;
    assert_eq!(
        raw(&state),
        vec![
            quotient(average, effective[0]),
            quotient(average, effective[1])
        ]
    );
    assert_eq!(state.exchange_rate[0], Fx::from_permille(1125));
    assert_eq!(state.exchange_rate[1].raw(), 58982);
}

#[test]
fn fineness_alone_does_not_move_the_rate() {
    let mut sim = build_sample(&[]);
    let (c, nations) = shared_continent(&sim);
    let coins = sim.world().get::<Coinage>().issued(c as i32) / 4;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.book(c as i32, nations[0] as i32, 1000, -coins);
    coinage.book(c as i32, nations[0] as i32, 900, coins);
    refresh(&mut sim);
    assert_eq!(cred(&sim).trust[c], 1000);
    assert!(cred(&sim).quality[c] < 1000);
    let trust = cred(&sim).trust.clone();
    assert_eq!(
        raw(&rates(&[1000, 2000], &trust[..2])),
        raw(&rates(&[1000, 2000], &[1000, 1000]))
    );
}

#[test]
fn full_trust_leaves_rates_as_before() {
    assert_eq!(
        raw(&rates(&[1000, 2000], &[1000, 1000])),
        vec![98304, 49152]
    );
    let effective = [65536 * 1000 / 700, 131072 * 1000 / 700];
    let average = (effective[0] + effective[1]) / 2;
    let expected = vec![
        quotient(average, effective[0]),
        quotient(average, effective[1]),
    ];
    assert_eq!(raw(&rates(&[1000, 2000], &[700, 700])), expected);
    assert_eq!(expected, vec![98304, 49151]);
}

/// The sample map with a continent that has no nation.
struct EmptyContinent(common::Sample);

impl DataSource for EmptyContinent {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        Ok(match name {
            "map_nodes.csv" => format!(
                "{}\ncor,Coralia,Continent,,,,,,,,,temperate,south\n",
                text.trim_end()
            ),
            _ => text,
        })
    }
}

#[test]
fn nationless_continent_has_quality_one() {
    // Review Focus 5.
    let mut sim = build(&EmptyContinent(sample_config(&[])), 42);
    let c = (0..cred(&sim).standard_issuer.len())
        .find(|&c| nations_of(&sim, c).is_empty())
        .expect("a continent with no nation");
    let credibility = cred_mut(&mut sim);
    credibility.quality[c] = 1;
    credibility.trust[c] = 1;
    refresh(&mut sim);
    let credibility = cred(&sim);
    assert_eq!((credibility.quality[c], credibility.trust[c]), (1000, 1000));
    assert_eq!(credibility.standard_issuer[c], NO_ISSUER);
    let standard = sim
        .context()
        .services
        .database
        .config
        .currency_standard_fineness_permille;
    assert_eq!(credibility.standard_fineness[c], standard);
}

#[test]
fn trust_never_reaches_zero() {
    let mut sim = build_sample(&["credibility.coin_floor_permille,400"]);
    cred_mut(&mut sim).base.fill(400);
    refresh(&mut sim);
    let (c, nations) = shared_continent(&sim);
    assert_eq!(cred(&sim).trust[c], 400);
    for n in nations {
        cred_mut(&mut sim).bonus[n] = 5;
    }
    refresh(&mut sim);
    assert_eq!(cred(&sim).trust[c], 405);
    let state = rates(&[1000, 3000], &[400, 400]);
    let effective = [163840, 491520];
    let average = 327680;
    assert_eq!((effective[0] + effective[1]) / 2, average);
    assert_eq!(
        raw(&state),
        vec![
            quotient(average, effective[0]),
            quotient(average, effective[1])
        ]
    );
    assert_eq!(raw(&state), vec![131072, 43690]);
    let zero = rates(&[0, 1000], &[400, 400]);
    assert_eq!(zero.exchange_rate[0], Fx::ZERO);
}

#[test]
fn standard_and_quality_hold_for_the_year() {
    let mut sim = build_sample(&[]);
    let (c, _) = shared_continent(&sim);
    let before = (
        cred(&sim).standard_issuer.clone(),
        cred(&sim).quality.clone(),
    );
    let coinage = sim.world().get::<Coinage>();
    let row = (0..coinage.ledger_coins.len())
        .find(|&i| coinage.ledger_continent[i] == c as i32)
        .expect("a row");
    let half = coinage.ledger_coins[row] / 2;
    book_hoard(&mut sim, row, half);
    for _ in 0..3 {
        sim.step().expect("step");
    }
    assert_eq!(
        (
            cred(&sim).standard_issuer.clone(),
            cred(&sim).quality.clone()
        ),
        before
    );
    common::assert_saved_and_loaded(&sim);
}

#[test]
fn hoarded_coins_are_saved_only_when_held_and_checked_at_load() {
    use fes_sim::world::Component;
    let load = |sim: &Simulation| {
        let s = &sim.context().services;
        Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save())
    };
    let mut sim = build_sample(&[]);
    assert_eq!(
        sim.world().get::<Coinage>().version(),
        3,
        "no hoard: version 3"
    );
    // Version 4 is written only with a hoard: one whose hoards are all 0 is refused.
    use fes_core::io::{DotNetReader, DotNetWriter};
    let plain = sim.world().get::<Coinage>().clone();
    let mut w = DotNetWriter::new(Vec::new());
    plain.write(&mut w);
    let _ = w.write_i32(plain.ledger_hoarded.len() as i32);
    for _ in &plain.ledger_hoarded {
        let _ = w.write_i64(0);
    }
    let bytes = w.into_inner();
    assert!(plain
        .clone()
        .read(&mut DotNetReader::new(&bytes), 4)
        .is_err());
    let whole = sim.world().get::<Coinage>().ledger_coins[0];
    book_hoard(&mut sim, 0, whole);
    assert_eq!(sim.world().get::<Coinage>().version(), 4);
    assert!(load(&sim).is_ok(), "a whole hoard loads");
    for spoil in [1, -1] {
        let mut sim = build_sample(&[]);
        let coinage = sim.context_mut().world.get_mut::<Coinage>();
        coinage.ledger_hoarded[0] = if spoil > 0 {
            coinage.ledger_coins[0] + 1
        } else {
            -1
        };
        assert!(load(&sim).is_err(), "hoard spoiled by {spoil}");
    }
}
