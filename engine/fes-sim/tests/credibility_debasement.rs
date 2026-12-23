//! Plan 4c Task 3 (spec D0 to D7, D1a): when a state lowers its coin, what its mint may strike then,
//! and the older coins it calls in.
use crate::common;

use common::coinage::{assert_ledger_matches_supply, assert_metal_identity, nations_of};
use common::credibility::assert_supply_accounts;
use common::pressed::{build_pressed, press_nation, press_year_end, sell_all_metal};
use common::{assert_conserved, assert_saved_and_loaded, build_sample, fiscal};
use fes_sim::economy::coinage::{Coinage, CoinageRules, MetalSource, ARGEN, COIN_LIMIT, SOLITH};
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
    assert!(should_debase_in_emergency(1, 500, false, 0, 300, 500));
    assert!(!should_debase_in_emergency(0, 1000, true, 0, 300, 500));
    assert!(!should_debase_in_emergency(1, 499, false, 0, 300, 500));
    assert!(!should_debase_in_emergency(1, 900, true, 300, 300, 500));
    assert!(should_debase_in_emergency(1, 900, false, 299, 300, 500));
    // Without a limit to reach, a deep deficit stands in for the ratio (D1, SC6).
    assert!(should_debase_in_emergency(1, 0, true, 299, 300, 500));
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

/// With no state bonds, or no tax to pledge to them, the debt ratio says nothing and the depth of
/// the deficit decides, in an emergency too; with a limit to reach it does not.
#[test]
fn without_a_debt_limit_a_deep_deficit_decides() {
    let (off, on) = (
        "credit.state_debt_permille,0",
        "credit.state_debt_permille,300",
    );
    for (switch, expected, no_limit) in [
        (off, 1_000_000, true),
        (on, 0, true),
        (on, 1_000_000, false),
    ] {
        for (emergency, part) in [(false, 499), (false, 500), (true, 499), (true, 500)] {
            let mut sim = build_sample(&[switch, "emergency.chance_permille,0"]);
            set_year_end(&mut sim, 1000 * part, 0);
            fiscal::give_expected(&mut sim, N, expected);
            if emergency {
                begin_emergency_week(&mut sim);
            }
            let steps = usize::from(no_limit && part < 500);
            let what = format!("{switch}, tax {expected}, emergency {emergency}, wallet {part}");
            assert_eq!(decided(&mut sim), steps, "{what}");
        }
    }
}

/// Unsold bonds stand in for the debt ratio (the user's decision of 2026-12-23): outside an
/// emergency the deficit must still be deep and in its second year; a nation behind is not covered.
/// Each decision starts the count again.
#[test]
fn unsold_bonds_stand_in_for_the_debt_limit() {
    for (unsold, part, years, behind, steps) in [
        (1, 499, 2, 0, 1),
        (0, 499, 2, 0, 0),
        (1, 500, 2, 0, 0),
        (1, 499, 1, 0, 0),
        (1, 499, 2, 1, 0),
    ] {
        let mut sim = build_sample(&["emergency.chance_permille,0"]);
        set_year_end(&mut sim, 1000 * part, 0);
        fiscal::give_expected(&mut sim, N, 1_000_000);
        let c = cred_mut(&mut sim);
        c.unsold_bonds[N] = unsold;
        c.deficit_years[N] = years;
        c.behind_at_year_end[N] = behind;
        let what = format!("unsold {unsold}, wallet {part}, years {years}, behind {behind}");
        assert_eq!(decided(&mut sim), steps, "{what}");
        assert_eq!(fiscal::unsold_of(&sim, N), 0, "{what}");
    }
}

/// D1a: in an emergency one shallow deficit year is enough with bonds the buyers left.
#[test]
fn unsold_bonds_debase_in_a_shallow_deficit_of_an_emergency() {
    for (unsold, behind, steps) in [(1, 0, 1), (0, 0, 0), (1, 1, 0)] {
        let mut sim = build_sample(&["emergency.chance_permille,0"]);
        set_year_end(&mut sim, 900_000, 0);
        fiscal::give_expected(&mut sim, N, 1_000_000);
        begin_emergency_week(&mut sim);
        let c = cred_mut(&mut sim);
        c.unsold_bonds[N] = unsold;
        c.behind_at_year_end[N] = behind;
        assert_eq!(decided(&mut sim), steps, "unsold {unsold}, behind {behind}");
    }
}

/// Nation 0 is in an emergency after one deficit year and has no metal.
fn begin_emergency_week(sim: &mut Simulation) {
    let c = cred_mut(sim);
    c.deficit_years[N] = 1;
    c.in_emergency_this_week[N] = 1;
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    for metal in [SOLITH, ARGEN] {
        coinage.start[metal][N] = 0;
        coinage.bullion[metal][N] = 0;
    }
}

/// R6.
#[test]
fn a_nation_in_recoinage_does_not_debase() {
    for (recoining, steps) in [(0, 1), (1, 0)] {
        let mut sim = build_sample(&["emergency.chance_permille,0"]);
        set_year_end(&mut sim, 0, 1000);
        cred_mut(&mut sim).recoining[N] = recoining;
        assert_eq!(decided(&mut sim), steps);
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

/// 5 of 10 coins are called in and give no extra piece: they only change their fineness.
#[test]
fn a_remint_too_small_for_an_extra_piece_moves_the_coins() {
    let mut sim = build_sample(&[]);
    let continent = one_row(&mut sim);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.book(continent, N as i32, 1000, 10 - 10_000);
    coinage.book(continent, OTHER as i32, 1000, 10_000 - 10);
    cred_mut(&mut sim).fineness[N] = 900;
    cred_mut(&mut sim).debased_this_year[N] = 1;
    let (coins, wallet) = (supply(&sim), fiscal::wallet_of(&sim, N));
    run_remint(&mut sim);
    assert_eq!((row(&sim, N, 1000), row(&sim, N, 900)), (5, 5));
    assert_eq!((supply(&sim), fiscal::wallet_of(&sim, N)), (coins, wallet));
    assert_eq!(cred(&sim).remint_gain[N], 0);
}

/// D2 with its payees, by the coinage system itself: a nation at 900 with metal and room.
#[test]
fn a_debased_mint_books_its_coins_once_everywhere() {
    let rows = [
        "emergency.chance_permille,0",
        "coinage.remint_share_permille,0",
    ];
    let mut sim = fiscal::world_of_systems(&["economy.coinage"], &rows);
    cred_mut(&mut sim).fineness[N] = 900;
    common::metals::set_turn(&mut sim, YEAR);
    let c = fiscal::continent_of(&sim, N);
    let figures = |sim: &Simulation| {
        let coinage = sim.world().get::<Coinage>();
        [
            row(sim, N, 900),
            coinage.mint_gain[N],
            fiscal::crown_of(sim, N),
            fiscal::wallet_of(sim, N),
            supply(sim)[c],
            cred(sim).standard_minted[c],
        ]
    };
    let (was, struck) = (figures(&sim), sim.world().get::<Coinage>().struck.clone());
    sim.step().expect("the mint");
    let now = figures(&sim);
    let [coins, gain, purse, wallet, supply_up, standard] =
        [0, 1, 2, 3, 4, 5].map(|i| now[i] - was[i]);
    let coinage = sim.world().get::<Coinage>();
    let par = CoinageRules::of(&sim.context().services.database.config).par;
    let worth: i64 = [SOLITH, ARGEN]
        .iter()
        .map(|&m| (coinage.struck[m][N] - struck[m][N]) * par[m])
        .sum();
    assert!(worth > 0, "metal and room");
    assert_eq!(coins, coins_for_metal(worth, 900, 1000));
    assert_eq!((gain, purse, wallet), (coins - worth, gain, coins - gain));
    let all: i64 = coinage
        .minted_last_year
        .iter()
        .enumerate()
        .filter(|&(n, _)| fiscal::continent_of(&sim, n) == c)
        .map(|(_, coins)| coins)
        .sum();
    assert_eq!((supply_up, standard), (all, all));
    assert_supply_accounts(&sim, "debased mint");
    assert_ledger_matches_supply(&sim, "debased mint");
    assert_metal_identity(&sim, "debased mint");
    assert_conserved(&sim, "debased mint");
    assert_saved_and_loaded(&sim);
}

fn loads(sim: &Simulation) -> bool {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save()).is_ok()
}

#[test]
fn ledger_rows_the_mints_could_not_strike_are_refused() {
    let spoil: [fn(&mut Coinage); 6] = [
        |c| c.ledger_fineness[0] = 0,
        |c| c.ledger_fineness[0] = -900,
        |c| c.ledger_fineness[0] = 1001,
        |c| c.ledger_fineness[0] = 2_000_000_000,
        |c| c.ledger_coins[0] += 1,
        |c| c.path_target[0] = COIN_LIMIT + 1,
    ];
    for (i, spoil) in spoil.into_iter().enumerate() {
        let mut sim = build_sample(&[]);
        assert!(loads(&sim));
        spoil(sim.context_mut().world.get_mut::<Coinage>());
        assert!(!loads(&sim), "spoil {i}");
    }
}

/// The minimum bounds the steps of a debasement, not what a save may hold.
#[test]
fn a_fineness_under_the_minimum_loads() {
    let mut sim = build_sample(&["coinage.min_fineness_permille,400"]);
    cred_mut(&mut sim).fineness[N] = 300;
    run_remint(&mut sim);
    assert!(row(&sim, N, 300) > 0);
    assert!(loads(&sim));
}

/// D3: a nation's gain is its part of the continent's extra pieces.
#[test]
fn remint_gains_that_are_not_the_extra_pieces_are_refused() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).fineness[N] = 900;
    run_remint(&mut sim);
    let gain = cred(&sim).remint_gain[N];
    assert!(gain > 0 && loads(&sim));
    for other in [0, gain - 1, gain + 1, COIN_LIMIT, i64::MAX] {
        cred_mut(&mut sim).remint_gain[N] = other;
        assert!(!loads(&sim), "gain {other} of {gain}");
    }
}

/// A negative gain is refused though another nation's makes up for it in the continent's sum.
#[test]
fn a_negative_remint_gain_offset_by_a_neighbour_is_refused() {
    let mut sim = common::credibility::build_two_nations(&[]);
    let continent = fiscal::continent_of(&sim, N);
    let other = (N + 1..cred(&sim).nation_count())
        .find(|&n| fiscal::continent_of(&sim, n) == continent)
        .expect("a second nation on the continent");
    cred_mut(&mut sim).fineness[N] = 900;
    run_remint(&mut sim);
    assert!(cred(&sim).remint_gain[N] > 0 && loads(&sim));
    for (gain, passes) in [(0, true), (1, true), (-1, false)] {
        let c = cred_mut(&mut sim);
        c.remint_gain[N] -= gain;
        c.remint_gain[other] += gain;
        assert_eq!(loads(&sim), passes, "{gain} moved");
        let c = cred_mut(&mut sim);
        c.remint_gain[N] += gain;
        c.remint_gain[other] -= gain;
    }
}

/// At the ceiling a save loads, the path stands still and no remint passes it; over it the save is
/// refused.
#[test]
fn the_supply_stops_at_its_ceiling() {
    let mut sim = build_sample(&[]);
    let c = fiscal::continent_of(&sim, N);
    let missing = COIN_LIMIT - supply(&sim)[c];
    common::credibility::add_supply(&mut sim.context_mut().world, c, missing);
    let rules = CoinageRules::of(&sim.context().services.database.config);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.path_target[c] = COIN_LIMIT;
    assert!(coinage
        .plan_mint(c, COIN_LIMIT, &[(N, 1000)], &rules)
        .is_empty());
    assert_eq!(coinage.path_target[c], COIN_LIMIT);
    assert!(loads(&sim));
    cred_mut(&mut sim).fineness[N] = 400;
    let rows = row(&sim, N, 1000);
    run_remint(&mut sim);
    assert_eq!(supply(&sim)[c], COIN_LIMIT);
    assert_eq!((row(&sim, N, 1000), row(&sim, N, 400)), (rows, 0));
    assert!(loads(&sim));
    common::credibility::add_supply(&mut sim.context_mut().world, c, 1);
    assert!(!loads(&sim));
}
