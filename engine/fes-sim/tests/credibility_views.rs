//! Plan 4c Task 6: the figures of spec section 6 as the money card and the hoard counter read them.
use crate::common;

use common::bank_kit::{with, NATION};
use common::credibility::start_emergency;
use common::crisis::{Crisis, BILL};
use common::pressed::{build_pressed, press_nation};
use common::{assert_saved_and_loaded, build_sample};
use fes_core::Fx;
use fes_sim::agents::credit_system::state_spread;
use fes_sim::agents::PurseState;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::credibility::{Credibility, RECOINING, RECOIN_PAUSED};
use fes_sim::economy::credibility_math::{bond_spread, fiscal_score, yearly_average};
use fes_sim::economy::hoards::{hoard_in, row_premium};
use fes_sim::economy::CurrencyState;
use fes_sim::stats::Account;
use fes_sim::views::{self, CredibilityView, NationCredibility};
use fes_sim::Simulation;

const YEAR: i32 = 52;
const N: usize = NATION;

fn view(sim: &Simulation) -> CredibilityView {
    views::credibility(sim.context())
}

fn nation(sim: &Simulation, n: usize) -> NationCredibility {
    view(sim).nations[n].clone()
}

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn step_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().expect("step");
    }
}

/// A nation that has just debased in an emergency.
fn pressed() -> Simulation {
    let mut sim = build_pressed(&[]);
    press_nation(&mut sim, N);
    sim.step().expect("the new year");
    assert_eq!(cred(&sim).debased_this_year[N], 1);
    sim
}

#[test]
fn view_matches_the_state() {
    let sim = pressed();
    let (v, c) = (view(&sim), cred(&sim));
    let config = &sim.context().services.database.config;
    assert_eq!(v.nations.len(), c.nation_count());
    for (n, row) in v.nations.iter().enumerate() {
        assert_eq!(row.nation, n as i32);
        let purses = sim.world().get::<PurseState>();
        assert_eq!(row.continent, purses.continent_of(n));
        assert_eq!(row.fineness, c.fineness[n]);
        assert_eq!(row.deficit_years, c.deficit_years[n]);
        assert_eq!(row.clean_years, c.clean_years[n]);
        assert_eq!(row.debased_this_year, c.debased_this_year[n] != 0);
        assert_eq!(row.emergency_kind, c.emergency_kind[n]);
        assert_eq!(row.remint_gain, c.remint_gain[n]);
        assert_eq!(row.recoin_metal, c.recoin_metal[n]);
    }
    let pressed = &v.nations[N];
    assert!(pressed.debased_this_year && pressed.remint_gain > 0 && pressed.fineness < 1000);
    let rules = &config.hoard;
    let counter = (i64::from(v.hoard_fee_permille), i64::from(v.risk_permille));
    assert_eq!(counter, (rules.fee_permille, rules.risk_permille));
}

#[test]
fn a_paused_recoinage_is_not_shown_as_running() {
    let mut sim = build_sample(&[]);
    for (state, shown) in [
        (0, (false, false)),
        (RECOINING, (true, false)),
        (RECOIN_PAUSED, (false, true)),
    ] {
        let world = &mut sim.context_mut().world;
        world.get_mut::<Credibility>().recoining[N] = state;
        let row = &view(&sim).nations[N];
        assert_eq!((row.recoining, row.recoinage_paused), shown, "{state}");
    }
}

#[test]
fn credit_and_spreads_match_the_state() {
    let sim = pressed();
    let (v, c) = (view(&sim), cred(&sim));
    let config = &sim.context().services.database.config;
    let fx = Fx::from_permille;
    for (n, row) in v.nations.iter().enumerate() {
        let score = fiscal_score(
            c.year_end_debt_ratio[n],
            c.deficit_years[n],
            c.behind_at_year_end[n] != 0,
        );
        let raw = bond_spread(c.fiscal[n], config.credibility.bond_spread_permille);
        assert_eq!((row.coin, row.bonus), (fx(c.coin(n)), fx(c.bonus[n])));
        assert_eq!((row.fiscal, row.fiscal_score), (fx(c.fiscal[n]), fx(score)));
        assert_eq!(row.bond_spread, fx(state_spread(sim.world(), config, n)));
        assert_eq!(row.spread_before_relief, fx(raw));
    }
    assert!(v.nations[N].spread_before_relief > Fx::ZERO);
}

#[test]
fn continent_rows_match_the_ledger() {
    let mut sim = pressed();
    for _ in 0..10 {
        sim.step().expect("step");
    }
    let (v, c) = (view(&sim), cred(&sim));
    let config = &sim.context().services.database.config;
    let coinage = sim.world().get::<Coinage>();
    let mut hoarded = 0;
    for (at, m) in v.continents.iter().enumerate() {
        let continent = at as i32;
        let fx = Fx::from_permille;
        let premium = |row| fx(row_premium(sim.world(), config, continent, row));
        assert_eq!(m.continent, continent);
        assert_eq!(m.standard_issuer, c.standard_issuer[at]);
        assert_eq!(m.standard_fineness, c.standard_fineness[at]);
        let standard = (m.standard_issuer, m.standard_fineness);
        assert_eq!(m.standard_premium, premium(standard));
        assert_eq!((m.quality, m.trust), (fx(c.quality[at]), fx(c.trust[at])));
        assert_eq!(m.risk_markup, c.risk_markup[at] != 0);
        let rows: Vec<_> = (m.rows.iter())
            .map(|r| (r.issuer, r.fineness, r.circulating + r.hoarded))
            .collect();
        assert_eq!(rows, coinage.rows(continent).collect::<Vec<_>>());
        for r in &m.rows {
            let row = (r.issuer, r.fineness);
            assert_eq!(r.circulating, coinage.circulating_of(continent, row));
            assert_eq!(r.premium, premium(row));
            hoarded += r.hoarded;
        }
    }
    assert!(hoarded > 0, "households hoard after the debasement");
}

#[test]
fn bill_parts_sum_to_the_bills_due() {
    let mut x = Crisis::new(&["economy.coinage"], &["emergency.chance_permille,0"]);
    x.set_bullion(40, 0);
    x.set_excess(-2_000_000);
    x.begin(2 * YEAR);
    let mid = x.c.mid;
    x.buy(mid, 3);
    step_to(x.sim_mut(), YEAR);
    let row = nation(x.sim(), x.n);
    let due = |r: &NationCredibility| {
        r.bill_from_excess
            + r.bill_from_grant
            + r.bill_from_bonds
            + r.bill_from_wallet
            + r.bill_dropped
    };
    assert_eq!((due(&row), row.metal_receipts), (0, 0), "no year has ended");
    x.sim_mut().step().expect("the new year");
    let row = nation(x.sim(), x.n);
    assert_eq!(due(&row), BILL * i64::from(YEAR));
    assert!(row.bill_from_wallet > 0);
    let sold = (row.sold_solith, row.sold_argen, row.sold_pieces);
    assert_eq!((row.metal_receipts, sold), (30_000, (3, 0, 0)));
    assert_saved_and_loaded(x.sim());
}

#[test]
fn a_crowns_pieces_count_in_the_years_sales() {
    let mut x = Crisis::new(&["economy.coinage"], &["emergency.chance_permille,0"]);
    x.open_room();
    x.give_plate(9);
    x.begin(1);
    let plate = x.plate;
    x.buy(plate, 3);
    step_to(x.sim_mut(), YEAR + 1);
    let row = nation(x.sim(), x.n);
    assert_eq!((row.metal_receipts, row.sold_pieces), (30_000, 3));
    assert_eq!(row.bill_from_grant, BILL);
}

#[test]
fn the_last_years_part_stands_beside_the_sum() {
    let mut sim = pressed();
    let first = cred(&sim).remint_gain[N];
    let row = nation(&sim, N);
    assert_eq!((row.remint_gain, row.remint_gain_year), (first, 0));
    step_to(&mut sim, 2 * YEAR + 1);
    let row = nation(&sim, N);
    assert_eq!(row.remint_gain_year, first, "the year that began with it");
    assert!(row.remint_gain > first, "the new year has its own");
    let metal = cred(&sim).recoin_metal[N];
    cred_mut(&mut sim).recoin_metal[N] = metal + 70;
    step_to(&mut sim, 3 * YEAR + 1);
    assert_eq!(nation(&sim, N).recoin_metal_year, 70);
}

#[test]
fn a_save_with_a_year_over_the_sum_is_refused() {
    let spoil: [fn(&mut Credibility); 3] = [
        |c| c.year_start[N].remint_gain = c.remint_gain[N] + 1,
        |c| c.last_year[N].bill_bonds = c.year_start[N].bill_bonds + 1,
        |c| c.last_year[N].sold_pieces = -1,
    ];
    for (i, spoil) in spoil.into_iter().enumerate() {
        let mut sim = build_sample(&[]);
        assert_saved_and_loaded(&sim);
        spoil(cred_mut(&mut sim));
        let s = &sim.context().services;
        let loaded = Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save());
        assert!(loaded.is_err(), "spoil {i}");
    }
}

/// The player's hoard in the first nation's continent, worth a premium that leaves a remainder.
#[test]
fn hoard_value_uses_the_years_premium() {
    let mut sim = build_sample(&[]);
    let c = sim.world().get::<PurseState>().continent_of(N);
    let row = (N as i32, 1000);
    with(&mut sim, |w, _| {
        hoard_in(w, Account::Player(c), Account::PlayerHoard(c), c, row, 77)
    });
    cred_mut(&mut sim).quality[c as usize] = 900;
    let config = &sim.context().services.database.config;
    let premium = row_premium(sim.world(), config, c, row);
    assert!(premium > 1000 && 77 * premium % 1000 != 0);
    let hoards = view(&sim).player_hoards;
    let [h] = &hoards[..] else {
        panic!("one row: {hoards:?}")
    };
    assert_eq!((h.continent, h.issuer, h.fineness), (c, row.0, row.1));
    assert_eq!((h.coins, h.value), (77, 77 * premium / 1000));
    assert_eq!(h.premium, Fx::from_permille(premium));
}

#[test]
fn emergency_year_counts_from_one() {
    let mut sim = build_sample(&[]);
    assert_eq!(nation(&sim, N).emergency_year, 0);
    let years = sim.context().services.database.config.emergency.years;
    assert_eq!(years, 3);
    for (weeks, year) in [(156, 1), (105, 1), (104, 2), (53, 2), (52, 3), (1, 3)] {
        start_emergency(&mut sim, N, weeks);
        let row = nation(&sim, N);
        assert_eq!((row.emergency_kind, row.emergency_year), (1, year));
    }
}

#[test]
fn over_path_is_zero_on_or_under_the_path() {
    let mut sim = build_sample(&[]);
    let supply = sim.world().get::<CurrencyState>().coin_supply[0];
    for (path, over) in [(supply + 5, 0), (supply, 0), (supply - 5, 5)] {
        let world = &mut sim.context_mut().world;
        world.get_mut::<Coinage>().path_target[0] = path;
        assert_eq!(view(&sim).continents[0].over_path, over);
    }
}

#[cfg(feature = "serde")]
#[test]
fn view_round_trips_through_serde() {
    let v = view(&pressed());
    let json = serde_json::to_string(&v).expect("serialize");
    let back: CredibilityView = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, v);
}

#[test]
fn national_figures_match_the_count() {
    let mut sim = build_sample(&["emergency.chance_permille,0"]);
    step_to(&mut sim, YEAR);
    let was = cred(&sim).clone();
    assert!(was.placeable_sum.iter().any(|&sum| sum > 0));
    sim.step().expect("the new year");
    let c = cred(&sim);
    let nations = view(&sim).nations;
    assert_eq!(nations.len(), c.nation_count());
    for (n, row) in nations.iter().enumerate() {
        let weeks = was.entrusted_weeks[n];
        assert_eq!(weeks, YEAR);
        let average = |sums: &[i64]| yearly_average(sums[n], weeks);
        assert_eq!(row.group_custody, average(&was.group_custody_sum));
        assert_eq!(row.player_custody, average(&was.player_custody_sum));
        assert_eq!(row.placeable, average(&was.placeable_sum));
        assert_eq!(row.player_cut, average(&was.player_cut_sum));
        assert_eq!(row.debt_netted, average(&was.debt_netted_sum));
        assert_eq!(row.behind_weeks, was.behind_weeks[n]);
        let national = Fx::from_permille(average(&was.entrusted_sum));
        assert_eq!(row.national, national);
        assert_eq!(row.custody_share, Fx::from_permille(c.custody_share[n]));
        assert_eq!(row.net_yield, Fx::from_permille(c.last_net_yield[n]));
        assert_eq!(row.loss_rate, Fx::from_permille(c.last_loss_rate[n]));
    }
}
