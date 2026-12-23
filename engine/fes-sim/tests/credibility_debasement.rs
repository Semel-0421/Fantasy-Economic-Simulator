//! Plan 4c Task 3 (spec D0 to D7, D1a): when a state lowers its coin, what its mint may strike then,
//! and the older coins it calls in.
use crate::common;

use common::coinage::{assert_ledger_matches_supply, assert_metal_identity, nations_of};
use common::credibility::assert_supply_accounts;
use common::pressed::{build_pressed, press_nation, press_year_end, sell_all_metal};
use common::{assert_conserved, assert_saved_and_loaded, build_sample, fiscal};
use fes_sim::economy::coinage::{Coinage, CoinageRules, MetalSource, ARGEN, SOLITH};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::credibility_math::{
    coins_for_metal, extra_pieces, metal_budget, should_debase, should_debase_in_emergency,
};
use fes_sim::economy::debasement::{remint, Debased};
use fes_sim::economy::metal_purchases::offer_bullion_lots;
use fes_sim::economy::CurrencyState;
use fes_sim::Simulation;

const YEAR: i32 = 52;
const N: usize = 0;
/// Another nation whose coins circulate on the continent of nation 0.
const OTHER: usize = 1;

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn supply(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<CurrencyState>().coin_supply.clone()
}

/// Runs the first week of the year; the debasements it published.
fn new_year(sim: &mut Simulation) -> Vec<Debased> {
    assert_eq!(sim.turn() % YEAR, 0);
    sim.step().expect("the new year");
    let log = sim.context().events.turn_log();
    log.iter()
        .filter_map(|e| (**e).as_any().downcast_ref::<Debased>().copied())
        .collect()
}

#[test]
fn extra_pieces_examples() {
    assert_eq!(extra_pieces(1000, 1000, 900), 111);
    assert_eq!(extra_pieces(1000, 900, 800), 125);
    assert_eq!(extra_pieces(5, 1000, 900), 0);
    assert_eq!(extra_pieces(1 << 60, 1000, 500), 1 << 60);
}

#[test]
fn debased_share_uses_less_metal() {
    assert_eq!(metal_budget(100, 900, 1000), 90);
    assert_eq!(metal_budget(7, 900, 1000), 6);
    assert_eq!(metal_budget(i64::MAX, 1000, 1000), i64::MAX);
}

#[test]
fn debased_coins_are_backed_by_the_metal_chosen() {
    assert_eq!(coins_for_metal(90, 900, 1000), 100);
    assert_eq!(coins_for_metal(80, 900, 1000), 88);
    assert_eq!(coins_for_metal(0, 900, 1000), 0);
    assert_eq!(coins_for_metal(100, 1000, 1000), 100);
}

#[test]
fn debase_rule_examples() {
    assert!(should_debase(2, 900, false, false, 2));
    assert!(!should_debase(1, 1000, false, false, 2));
    assert!(!should_debase(2, 899, false, true, 2));
    assert!(should_debase(2, 0, true, true, 2));
    assert!(!should_debase(2, 0, true, false, 2));
}

#[test]
fn emergency_rule_examples() {
    assert!(should_debase_in_emergency(1, 500, 0, 300, 500));
    assert!(!should_debase_in_emergency(0, 1000, 0, 300, 500));
    assert!(!should_debase_in_emergency(1, 499, 0, 300, 500));
    assert!(!should_debase_in_emergency(1, 900, 300, 300, 500));
    assert!(should_debase_in_emergency(1, 900, 299, 300, 500));
}

#[test]
fn debased_mint_issues_only_what_its_metal_backs() {
    let rules = CoinageRules {
        k_permille: 30,
        par: [100, 80],
        bullion_years_permille: 1500,
        fineness: 1000,
    };
    let mut c = Coinage::new(1, 1);
    c.path_target[0] = 1000;
    c.add_fine(0, SOLITH, 1_000, 0, MetalSource::Bought);
    // A share of 100 at 900 may spend 90: no solith of 100.
    assert!(c.plan_mint(0, 930, &[(0, 900)], &rules).is_empty());
    assert_eq!(c.bullion[SOLITH][0], 1);
    let mut c = Coinage::new(1, 1);
    c.path_target[0] = 1000;
    c.add_fine(0, SOLITH, 1_000, 0, MetalSource::Bought);
    c.add_fine(0, ARGEN, 1_000, 0, MetalSource::Bought);
    assert_eq!(c.plan_mint(0, 930, &[(0, 900)], &rules), [(0, 0, 1)]);
    assert_eq!(c.strike((0, 900), 0, (0, 1), &rules), 88);
    assert_eq!(c.circulating(0).collect::<Vec<_>>(), [(0, 900, 88)]);
    assert_eq!((c.minted_last_year[0], c.mint_gain[0]), (88, 88));
}

#[test]
fn pressed_nation_debases_after_one_deficit_year() {
    let mut sim = build_pressed(&[]);
    press_nation(&mut sim, N);
    assert_eq!(cred(&sim).fineness[N], 1000);
    let debased = Debased {
        nation: N as i32,
        old_fineness: 1000,
        new_fineness: 900,
        year: 1,
    };
    assert_eq!(new_year(&mut sim), [debased]);
    assert_eq!(cred(&sim).deficit_years[N], 1);
    assert_eq!(cred(&sim).fineness[N], 900);
    assert_supply_accounts(&sim, "debased");
    assert_ledger_matches_supply(&sim, "debased");
    assert_conserved(&sim, "debased");
    assert_metal_identity(&sim, "debased");
    assert_saved_and_loaded(&sim);
}

#[test]
fn emergency_drawn_at_a_new_year_does_not_debase_that_year() {
    let mut sim = build_pressed(&["emergency.chance_permille,1000"]);
    press_year_end(&mut sim, N, false, 600);
    assert_eq!(new_year(&mut sim), []);
    let c = cred(&sim);
    assert_eq!((c.deficit_years[N], c.fineness[N]), (1, 1000));
    assert!(c.emergency_weeks_left[N] > 0, "drawn this new year");
    press_year_end(&mut sim, N, false, 600);
    new_year(&mut sim);
    assert_eq!(cred(&sim).fineness[N], 900);
}

#[test]
fn nation_with_metal_to_sell_does_not_debase() {
    let mut sim = build_pressed(&[]);
    press_nation(&mut sim, N);
    let bill = cred(&sim).year_end_target[N] * 300 / 52_000;
    let par = CoinageRules::of(&sim.context().services.database.config).par[SOLITH];
    let units = 100 * bill / par + 1;
    let c = sim.context_mut().world.get_mut::<Coinage>();
    c.start[SOLITH][N] += units;
    c.bullion[SOLITH][N] += units;
    assert_eq!(new_year(&mut sim), []);
    assert_eq!(cred(&sim).fineness[N], 1000);
}

#[test]
fn outside_an_emergency_two_deficit_years_are_needed() {
    let mut sim = build_pressed(&[]);
    press_year_end(&mut sim, N, false, 900);
    assert_eq!(new_year(&mut sim), []);
    assert_eq!(cred(&sim).deficit_years[N], 1);
    press_year_end(&mut sim, N, false, 900);
    assert_eq!(new_year(&mut sim).len(), 1);
    assert_eq!(
        (cred(&sim).deficit_years[N], cred(&sim).fineness[N]),
        (2, 900)
    );
}

/// With no state bonds at all the debt ratio says nothing and the depth of the deficit decides.
#[test]
fn without_a_debt_limit_a_deep_deficit_decides() {
    for (part, steps) in [(499, 1), (500, 0)] {
        let mut sim = build_sample(&[
            "credit.state_debt_permille,0",
            "emergency.chance_permille,0",
        ]);
        set_year_end(&mut sim, 1000 * part, 0);
        assert_eq!(decided(&mut sim), steps, "a wallet at {part} of 1000");
    }
}

/// Nation 0 ended its second deficit year with `wallet` of a target of 1,000,000.
fn set_year_end(sim: &mut Simulation, wallet: i64, ratio: i64) {
    let c = cred_mut(sim);
    c.year_end_debt_ratio.fill(0);
    c.year_end_excess.fill(0);
    c.year_end_target[N] = 1_000_000;
    c.year_end_excess[N] = wallet - 1_000_000;
    c.year_end_debt_ratio[N] = ratio;
    c.deficit_years[N] = 2;
}

/// How many nations the decision of a new year debases.
fn decided(sim: &mut Simulation) -> usize {
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let world = &mut sim.context_mut().world;
    fes_sim::economy::debasement::decide(world, &db.config, 1).len()
}

#[test]
fn sound_nation_never_debases() {
    let mut sim = build_sample(&[]);
    while sim.turn() <= 3 * YEAR {
        sim.step().expect("step");
        assert!(cred(&sim).fineness.iter().all(|&f| f == 1000));
    }
    assert!(cred(&sim).extra_pieces.iter().all(|&coins| coins == 0));
    assert_supply_accounts(&sim, "three years");
}

/// Eight pressed years: the coin falls to the floor and stays there; supply passes the path, and
/// only by the extra pieces.
#[test]
fn no_debasement_below_the_floor_and_supply_passes_the_path_only_by_extra_pieces() {
    let mut sim = build_pressed(&[]);
    let mut over = false;
    for (year, expected) in [900, 800, 700, 600, 500, 400, 400, 400].iter().enumerate() {
        press_nation(&mut sim, N);
        // A running emergency of three years is left alone; a new one follows its end.
        let weeks = 3 * YEAR - (year as i32 % 3) * YEAR;
        assert_eq!(cred(&sim).emergency_weeks_left[N], weeks);
        let (before, was) = (supply(&sim), cred(&sim).clone());
        let steps = new_year(&mut sim).len();
        let what = format!("year {}", year + 1);
        let c = cred(&sim);
        assert_eq!(c.fineness[N], *expected, "{what}");
        assert_eq!(steps, usize::from(was.fineness[N] != *expected), "{what}");
        assert_eq!(c.in_emergency_this_week[N], 1, "{what}: the emergency rule");
        assert!(c.deficit_years[N] >= 1);
        assert_supply_accounts(&sim, &what);
        assert_ledger_matches_supply(&sim, &what);
        assert_conserved(&sim, &what);
        let path = &sim.world().get::<Coinage>().path_target;
        for (i, &now) in supply(&sim).iter().enumerate() {
            let minted = c.standard_minted[i] - was.standard_minted[i];
            let extra = c.extra_pieces[i] - was.extra_pieces[i];
            assert!(
                minted <= (path[i] - before[i]).max(0),
                "{what}: only into room"
            );
            assert_eq!(now - before[i], minted + extra, "{what}");
            over |= now > path[i];
        }
    }
    assert!(over, "the extra pieces took supply over the path");
}

/// The fixture takes unsold metal back before it sells everything.
#[test]
fn pressing_sells_what_is_on_offer_and_what_is_held() {
    let mut sim = build_pressed(&[]);
    let ctx = sim.context_mut();
    let coinage = ctx.world.get_mut::<Coinage>();
    for (metal, units) in [(SOLITH, 10), (ARGEN, 0)] {
        coinage.start[metal][N] += units - coinage.bullion[metal][N];
        coinage.bullion[metal][N] = units;
    }
    assert_eq!(offer_bullion_lots(ctx, N, SOLITH, 2), 2);
    let sold = ctx.world.get::<Coinage>().sold[SOLITH][N];
    sell_all_metal(ctx, N);
    let coinage = ctx.world.get::<Coinage>();
    assert_eq!(coinage.sold[SOLITH][N] - sold, 10);
    assert_eq!(
        (coinage.bullion[SOLITH][N], coinage.offered[SOLITH][N]),
        (0, 0)
    );
    assert_metal_identity(&sim, "sold out");
    assert_conserved(&sim, "sold out");
}

/// Leaves nation 0 with one row of 10,000 at 1000; `OTHER` takes the rest of its coins.
fn one_row(sim: &mut Simulation) -> i32 {
    let continent = fiscal::continent_of(sim, N) as i32;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    let held = coinage
        .rows(continent)
        .find(|&(i, f, _)| (i, f) == (N as i32, 1000));
    let spare = held.expect("a row").2 - 10_000;
    assert!(spare >= 0);
    coinage.book(continent, N as i32, 1000, -spare);
    coinage.book(continent, OTHER as i32, 1000, spare);
    continent
}

fn row(sim: &Simulation, issuer: usize, fineness: i32) -> i64 {
    let continent = fiscal::continent_of(sim, N) as i32;
    let mut rows = sim.world().get::<Coinage>().rows(continent);
    rows.find(|&(i, f, _)| (i, f) == (issuer as i32, fineness))
        .map_or(0, |r| r.2)
}

fn run_remint(sim: &mut Simulation) {
    let db = std::sync::Arc::clone(&sim.context().services.database);
    remint(&mut sim.context_mut().world, &db.config);
}

#[test]
fn remint_pays_the_extra_into_the_wallet() {
    let mut sim = build_sample(&[]);
    let continent = one_row(&mut sim) as usize;
    let others = row(&sim, OTHER, 1000);
    let (wallet, purse) = (fiscal::wallet_of(&sim, N), fiscal::crown_of(&sim, N));
    let start = supply(&sim)[continent];
    cred_mut(&mut sim).fineness[N] = 900;
    cred_mut(&mut sim).debased_this_year[N] = 1;
    run_remint(&mut sim);
    assert_eq!((row(&sim, N, 1000), row(&sim, N, 900)), (5_000, 5_555));
    assert_eq!(fiscal::wallet_of(&sim, N) - wallet, 555);
    cred_mut(&mut sim).debased_this_year[N] = 0;
    run_remint(&mut sim);
    assert_eq!((row(&sim, N, 1000), row(&sim, N, 900)), (4_000, 6_666));
    assert_eq!(fiscal::wallet_of(&sim, N) - wallet, 666);
    assert_eq!(fiscal::crown_of(&sim, N), purse, "not the crown's income");
    assert_eq!(fiscal::fiscal(&sim).receipts_year[N], 0, "no tax");
    assert_eq!(cred(&sim).remint_gain[N], 666);
    assert_eq!(supply(&sim)[continent], start + 666);
    assert_eq!(row(&sim, OTHER, 1000), others, "a neighbour's coins stay");
    assert_supply_accounts(&sim, "reminted");
    assert_ledger_matches_supply(&sim, "reminted");
    assert_conserved(&sim, "reminted");
}

#[test]
fn remint_skips_hoarded_coins() {
    let mut sim = build_sample(&[]);
    let continent = one_row(&mut sim);
    let c = sim.context_mut().world.get_mut::<Coinage>();
    let own = (0..c.ledger_coins.len())
        .find(|&i| c.ledger_continent[i] == continent && c.ledger_issuer[i] == N as i32)
        .expect("the row");
    c.ledger_hoarded[own] = 10_000;
    cred_mut(&mut sim).fineness[N] = 900;
    cred_mut(&mut sim).debased_this_year[N] = 1;
    let wallet = fiscal::wallet_of(&sim, N);
    run_remint(&mut sim);
    assert_eq!((row(&sim, N, 1000), row(&sim, N, 900)), (10_000, 0));
    assert_eq!(fiscal::wallet_of(&sim, N), wallet);
}

#[test]
fn nobody_mints_standard_coin_over_the_path() {
    let mut sim = build_sample(&["emergency.chance_permille,0"]);
    while sim.turn() < YEAR {
        sim.step().expect("step");
    }
    let c = fiscal::continent_of(&sim, N);
    let over = supply(&sim)[c] * 9 / 10;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.path_target[c] = over;
    assert!(coinage.bullion[SOLITH].iter().any(|&units| units > 0));
    let struck = coinage.struck.clone();
    let minted = cred(&sim).standard_minted[c];
    new_year(&mut sim);
    let coinage = sim.world().get::<Coinage>();
    assert!(coinage.path_target[c] < supply(&sim)[c]);
    assert_eq!(cred(&sim).standard_minted[c], minted);
    for n in nations_of(&sim, c) {
        for metal in [SOLITH, ARGEN] {
            assert_eq!(coinage.struck[metal][n], struck[metal][n]);
        }
    }
}

#[test]
fn debasement_drops_the_bonus_and_the_base_at_once() {
    // The same year with and without a floor that forbids the step.
    let [stepped, kept] = ["400", "1000"].map(|floor| {
        let row = format!("coinage.min_fineness_permille,{floor}");
        let mut sim = build_pressed(&[&row]);
        press_nation(&mut sim, N);
        cred_mut(&mut sim).base[N] = 1000;
        cred_mut(&mut sim).bonus[N] = 100;
        let own = row_total(&sim);
        new_year(&mut sim);
        (sim, own)
    });
    let (now, own) = stepped;
    let c = cred(&now);
    assert_eq!((c.base[N], c.bonus[N], c.clean_years[N]), (800, 0, 0));
    assert_eq!(c.debased_this_year[N], 1);
    let called = own / 2;
    assert_eq!(
        c.remint_gain[N],
        extra_pieces(called, 1000, 900),
        "in the same new year"
    );
    let k = cred(&kept.0);
    assert_eq!(
        (k.base[N], k.bonus[N], k.debased_this_year[N]),
        (1000, 100, 0)
    );
    assert_eq!(
        c.fiscal[N], k.fiscal[N],
        "fiscal credit is untouched by the step"
    );
}

/// The coins of nation 0's row at the standard fineness.
fn row_total(sim: &Simulation) -> i64 {
    row(sim, N, 1000)
}
