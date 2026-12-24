//! Plan 4c Task 5: a sound state buys in its debased coin at its own cost (spec R1 to R7, H7).
use crate::common;

use common::bank_kit::{banks, with, NATION};
use common::banks::player_at_branch;
use common::coinage::{assert_ledger_matches_supply, assert_metal_identity, nations_of};
use common::credibility::{assert_hoard_identity, assert_supply_accounts};
use common::metals::assert_physical_balance;
use common::pressed::{build_pressed, press_nation, sell_all_metal};
use common::{assert_conserved, assert_saved_and_loaded, build_sample, sample_config};
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_sim::agents::private_banks::invest::liquidity_floor;
use fes_sim::agents::PurseState;
use fes_sim::commands::hoard::SellHoard;
use fes_sim::economy::coinage::{Coinage, MetalSource, ARGEN, SOLITH};
use fes_sim::economy::credibility::{Credibility, RECOIN_PAUSED};
use fes_sim::economy::credibility_math::{coins_covered, metal_needed};
use fes_sim::economy::debasement::{decide, Debased};
use fes_sim::economy::hoards::{hoard_in, HouseholdHoards, PlayerHoards};
use fes_sim::economy::metal_flows::MetalFlows;
use fes_sim::economy::recoinage::{recoin, RecoinageCompleted, RecoinageStarted, Recoinages};
use fes_sim::economy::standard_coin::StandardCoinChanged;
use fes_sim::economy::CurrencyState;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::Component;
use fes_sim::{Command, CommandResult, Simulation, SimulationBuilder};

const YEAR: i32 = 52;
const N: usize = NATION;
const OTHER: usize = 0;
/// The coins of a unit of solith.
const PAR: i64 = 10_000;

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn coinage(sim: &Simulation) -> &Coinage {
    sim.world().get::<Coinage>()
}

fn continent(sim: &Simulation) -> i32 {
    let continents = common::coinage::nation_continents(sim);
    continents[N]
}

/// The nation's coins, hoarded ones included, at a fineness.
fn coins_at(sim: &Simulation, fineness: i32) -> i64 {
    let rows = coinage(sim).rows(continent(sim));
    rows.filter(|&(issuer, f, _)| (issuer, f) == (N as i32, fineness))
        .map(|(_, _, coins)| coins)
        .sum()
}

/// The nation has these debased coins out, has had two sound years and holds `[solith, argen]`.
fn scene(debased: &[(i32, i64)], bullion: [i64; 2]) -> Simulation {
    let mut sim = build_sample(&[]);
    let c = continent(&sim);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    for &(fineness, coins) in debased {
        coinage.book(c, N as i32, 1000, -coins);
        coinage.book(c, N as i32, fineness, coins);
    }
    for metal in [SOLITH, ARGEN] {
        coinage.start[metal][N] = bullion[metal];
        coinage.bullion[metal][N] = bullion[metal];
        coinage.carry[metal][N] = 0;
        coinage.cost[metal][N] = bullion[metal] * 1000;
    }
    let cred = cred_mut(&mut sim);
    cred.fineness[N] = debased.iter().map(|&(f, _)| f).min().unwrap_or(1000);
    cred.sound_years[N] = 2;
    assert_metal_identity(&sim, "the scene");
    sim
}

fn recoin_year(sim: &mut Simulation) -> Recoinages {
    let supply = sim.world().get::<CurrencyState>().coin_supply.clone();
    let accounts: Vec<_> = Account::balances(sim.world()).collect();
    let (minted, extra) = (
        cred(sim).standard_minted.clone(),
        cred(sim).extra_pieces.clone(),
    );
    let events = with(sim, |w, c| recoin(w, c, 7));
    assert_eq!(sim.world().get::<CurrencyState>().coin_supply, supply);
    let after: Vec<_> = Account::balances(sim.world()).collect();
    assert_eq!(after, accounts, "nobody's wallet changes");
    assert_eq!(
        (&cred(sim).standard_minted, &cred(sim).extra_pieces),
        (&minted, &extra)
    );
    assert_conserved(sim, "recoinage");
    assert_ledger_matches_supply(sim, "recoinage");
    assert_metal_identity(sim, "recoinage");
    assert_hoard_identity(sim, "recoinage");
    events
}

fn started() -> Vec<RecoinageStarted> {
    vec![RecoinageStarted {
        nation: N as i32,
        year: 7,
    }]
}

fn completed() -> Vec<RecoinageCompleted> {
    vec![RecoinageCompleted {
        nation: N as i32,
        year: 7,
    }]
}

#[test]
fn metal_examples() {
    assert_eq!(metal_needed(1000, 900, 1000), 100);
    assert_eq!(metal_needed(7, 900, 1000), 1);
    assert_eq!(coins_covered(100, 900, 1000), 1000);
    assert_eq!(coins_covered(99, 900, 1000), 990);
    assert_eq!(metal_needed(i64::MAX, 400, 1000), 5_534_023_222_112_865_485);
    assert_eq!(coins_covered(i64::MAX, 900, 1000), i64::MAX);
}

#[test]
fn recoinage_is_bounded_by_the_metal_chosen() {
    let mut sim = scene(&[(900, 100_000)], [0, 1]);
    let events = recoin_year(&mut sim);
    assert_eq!(coins_at(&sim, 900), 20_000);
    assert_eq!((events.started, events.completed), (started(), vec![]));
    assert_eq!(cred(&sim).recoin_metal[N], 8000);

    let mut sim = scene(&[(900, 100_000)], [1, 0]);
    let gain = coinage(&sim).mint_gain.clone();
    let events = recoin_year(&mut sim);
    assert_eq!(coins_at(&sim, 900), 0);
    assert_eq!((events.started, events.completed), (started(), completed()));
    assert_eq!(cred(&sim).recoin_metal[N], 10_000);
    let c = coinage(&sim);
    assert_eq!((c.struck[SOLITH][N], c.cost[SOLITH][N]), (1, 0));
    assert_eq!(c.mint_gain, gain, "a recoinage books no gain");
}

/// The metal chosen is worth 8,000 of the 10,000 needed; one more unit covers the rest.
#[test]
fn one_more_unit_covers_what_the_choice_left() {
    let mut sim = scene(&[(900, 100_000)], [0, 5]);
    let events = recoin_year(&mut sim);
    assert_eq!(events.completed, completed());
    assert_eq!(coinage(&sim).struck[ARGEN][N], 2);
}

#[test]
fn last_coins_cost_one_whole_unit() {
    let mut sim = scene(&[(900, 700)], [3, 1]);
    let events = recoin_year(&mut sim);
    assert_eq!(coins_at(&sim, 900), 0);
    assert_eq!(events.completed, completed());
    let struck = &coinage(&sim).struck;
    assert_eq!((struck[SOLITH][N], struck[ARGEN][N]), (0, 1));
}

#[test]
fn recoinage_waits_for_two_sound_years() {
    let mut sim = scene(&[(900, 100_000)], [1, 0]);
    cred_mut(&mut sim).sound_years[N] = 1;
    assert_eq!(recoin_year(&mut sim), Recoinages::default());
    assert_eq!(
        (coins_at(&sim, 900), cred(&sim).fineness[N]),
        (100_000, 900)
    );
    cred_mut(&mut sim).sound_years[N] = 2;
    assert_eq!(recoin_year(&mut sim).started, started());
}

#[test]
fn recoinage_waits_for_a_quarter_of_the_metal() {
    // 321,000 coins need 32,100, a quarter of it is 8,025.
    let mut sim = scene(&[(900, 321_000)], [0, 1]);
    assert_eq!(recoin_year(&mut sim), Recoinages::default());
    let mut sim = scene(&[(900, 320_000)], [0, 1]);
    assert_eq!(recoin_year(&mut sim).started, started());
}

#[test]
fn fineness_returns_to_standard_at_the_start() {
    let mut sim = scene(&[(800, 100_000)], [0, 1]);
    recoin_year(&mut sim);
    let c = cred(&sim);
    assert_eq!((c.fineness[N], c.recoining[N]), (1000, 1));
    assert_eq!(coins_at(&sim, 800), 60_000);
}

#[test]
fn a_coin_at_the_standard_needs_no_recoinage() {
    let mut sim = scene(&[], [5, 5]);
    assert_eq!(recoin_year(&mut sim), Recoinages::default());
}

#[test]
fn lowest_fineness_is_recoined_first() {
    let mut sim = scene(&[(900, 100_000), (800, 50_000)], [1, 0]);
    recoin_year(&mut sim);
    assert_eq!((coins_at(&sim, 800), coins_at(&sim, 900)), (0, 100_000));
}

/// The nation's own metal at the start of the world, so that every ounce is accounted for.
#[test]
fn metal_identity_holds_through_a_recoinage() {
    let mut sim = build_sample(&[]);
    let c = continent(&sim);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.book(c, N as i32, 1000, -900_000);
    coinage.book(c, N as i32, 700, 900_000);
    let cred = cred_mut(&mut sim);
    cred.fineness[N] = 700;
    cred.sound_years[N] = 2;
    assert_eq!(recoin_year(&mut sim).completed, completed());
    assert_physical_balance(&sim, "a recoinage");
    assert!(cred_mut(&mut sim).recoin_metal[N] >= 270_000);
    assert_saved_and_loaded(&sim);
}

#[test]
fn short_bullion_spreads_the_recoinage_over_years() {
    let mut sim = scene(&[(900, 300_000)], [1, 0]);
    let first = recoin_year(&mut sim);
    assert_eq!((first.started, first.completed), (started(), vec![]));
    assert_eq!(coins_at(&sim, 900), 200_000);
    assert_eq!(recoin_year(&mut sim), Recoinages::default(), "no metal");
    assert_eq!((coins_at(&sim, 900), cred(&sim).recoining[N]), (200_000, 1));
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.add_fine(N, SOLITH, 2_000, 0, MetalSource::Bought);
    let last = recoin_year(&mut sim);
    assert_eq!((last.started, last.completed), (vec![], completed()));
    assert_eq!((coins_at(&sim, 900), cred(&sim).recoining[N]), (0, 0));
}

#[test]
fn completion_restores_coin_credibility_to_seven_tenths() {
    for (base, after) in [(400, 700), (800, 800)] {
        let mut sim = scene(&[(900, 100_000)], [1, 0]);
        cred_mut(&mut sim).base[N] = base;
        cred_mut(&mut sim).clean_years[N] = 3;
        recoin_year(&mut sim);
        assert_eq!((cred(&sim).base[N], cred(&sim).clean_years[N]), (after, 0));
    }
    let mut sim = scene(&[(900, 100_000)], [0, 1]);
    cred_mut(&mut sim).base[N] = 400;
    recoin_year(&mut sim);
    assert_eq!(cred(&sim).base[N], 400, "not before the end");
}

/// A new year of the nation after a deficit or a sound year: D1, then the recoinage.
fn new_year(sim: &mut Simulation, deficit: bool) -> (Vec<Debased>, Recoinages) {
    let c = cred_mut(sim);
    c.year_end_target[N] = 100_000_000;
    c.year_end_excess[N] = -100_000_000 * i64::from(deficit);
    c.year_end_debt_ratio[N] = 1000 * i64::from(deficit);
    c.deficit_years[N] = 2 * i32::from(deficit);
    c.sound_years[N] = i32::from(!deficit);
    let debased = with(sim, |w, c| decide(w, c, 7));
    (debased, recoin_year(sim))
}

#[test]
fn deficit_pauses_the_recoinage() {
    let mut sim = scene(&[(900, 300_000)], [1, 0]);
    recoin_year(&mut sim);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    coinage.add_fine(N, SOLITH, 1_000, 0, MetalSource::Bought);
    // It was in recoinage as the year ended, so it does not debase yet.
    let (debased, events) = new_year(&mut sim, true);
    assert_eq!((debased, events), (vec![], Recoinages::default()));
    assert_eq!(coins_at(&sim, 900), 200_000, "paused");
    // A sound year: it goes on, without a new start.
    let (_, events) = new_year(&mut sim, false);
    assert_eq!(events, Recoinages::default());
    assert_eq!(coins_at(&sim, 900), 100_000);
}

#[test]
fn a_paused_recoinage_is_saved_and_loaded() {
    let mut sim = scene(&[(900, 300_000)], [1, 0]);
    recoin_year(&mut sim);
    new_year(&mut sim, true);
    assert_eq!(cred(&sim).recoining[N], RECOIN_PAUSED);
    let mut w = DotNetWriter::new(Vec::new());
    cred(&sim).write(&mut w);
    let bytes = w.into_inner();
    let mut read = Credibility::new(cred(&sim).nation_count(), cred(&sim).quality.len(), 1000);
    let version = cred(&sim).version();
    read.read(&mut DotNetReader::new(&bytes), version)
        .expect("a paused recoinage is a valid state");
    assert_eq!(&read, cred(&sim));
}

#[test]
fn a_second_deficit_year_ends_a_paused_recoinage_in_a_debasement() {
    let mut sim = scene(&[(900, 300_000)], [1, 0]);
    recoin_year(&mut sim);
    let (debased, _) = new_year(&mut sim, true);
    assert_eq!(debased, []);
    let (debased, events) = new_year(&mut sim, true);
    assert_eq!((debased.len(), cred(&sim).fineness[N]), (1, 900));
    assert_eq!(
        (events, cred(&sim).recoining[N]),
        (Recoinages::default(), 0)
    );
    // Its way back begins with R1 again.
    let (_, events) = new_year(&mut sim, false);
    assert_eq!(events, Recoinages::default());
}

/// The node that keeps the money of the capital's households.
fn capital_home(sim: &Simulation) -> i32 {
    let node = sim.world().get::<PurseState>().nation_nodes[N][0];
    let nodes = sim.context().services.get::<fes_sim::world::NodeTable>();
    nodes.core[node as usize]
}

fn pay_player(sim: &mut Simulation, coins: i64) {
    pay(sim, Account::Player(continent(sim)), coins);
}

fn pay(sim: &mut Simulation, to: Account, coins: i64) {
    let from = Account::Households(capital_home(sim));
    let paid = with(sim, |w, _| {
        transfer(w, from, to, coins, TransferKind::Transfer)
    });
    assert_eq!(paid, coins);
}

#[test]
fn hoards_follow_the_recoinage_after_the_circulating_coins() {
    let mut sim = scene(&[(900, 100_000)], [0, 1]);
    player_at_branch(&mut sim, N);
    let c = continent(&sim);
    let home = capital_home(&sim);
    pay_player(&mut sim, 10_000);
    let row = (N as i32, 900);
    with(&mut sim, |w, _| {
        let (purse, hoard) = (Account::Households(home), Account::HouseholdHoard(home));
        assert_eq!(hoard_in(w, purse, hoard, c, row, 30_000), 30_000);
        let (purse, hoard) = (Account::Player(c), Account::PlayerHoard(c));
        assert_eq!(hoard_in(w, purse, hoard, c, row, 10_000), 10_000);
    });
    // 80,000 move: the 60,000 in circulation, then 20,000 of the households' 30,000.
    recoin_year(&mut sim);
    let homes = &sim.world().get::<HouseholdHoards>().hoards;
    let rows: Vec<_> = homes.rows_of(home).collect();
    assert_eq!(rows, [(row, 10_000), ((row.0, 1000), 20_000)]);
    let player = &sim.world().get::<PlayerHoards>().hoards;
    assert_eq!(player.held(c, row), 10_000);
    assert_saved_and_loaded(&sim);
}

#[test]
fn players_hoard_follows_the_recoinage() {
    let mut sim = scene(&[(900, 100_000)], [1, 0]);
    player_at_branch(&mut sim, N);
    let c = continent(&sim);
    pay_player(&mut sim, 10_000);
    let row = (N as i32, 900);
    with(&mut sim, |w, _| {
        hoard_in(
            w,
            Account::Player(c),
            Account::PlayerHoard(c),
            c,
            row,
            10_000,
        )
    });
    recoin_year(&mut sim);
    let player = &sim.world().get::<PlayerHoards>().hoards;
    let rows: Vec<_> = player.rows_of(c).collect();
    assert_eq!(rows, [((row.0, 1000), 10_000)]);
    let [_, bank] = banks(&sim);
    let short = with(&mut sim, |w, c| {
        liquidity_floor(w, c, bank) + 100_000 - Account::Group(bank).spendable(w).unwrap_or(0)
    });
    pay(&mut sim, Account::Group(bank), short.max(0));
    let sale = SellHoard {
        bank,
        issuer: row.0,
        fineness: 1000,
        coins: 10_000,
    };
    assert_eq!(sale.validate(sim.context()), CommandResult::Ok);
    sale.apply(sim.context_mut());
    let player = &sim.world().get::<PlayerHoards>().hoards;
    assert_eq!(player.rows_of(c).count(), 0);
}

#[test]
fn recoin_config_out_of_range_is_refused() {
    for line in [
        "recoin.sound_years,-1",
        "recoin.min_cover_permille,1001",
        "recoin.restored_permille,-1",
        "recoin.restored_permille,1001",
    ] {
        let built = SimulationBuilder::from_data(&sample_config(&[line]), 42);
        assert!(built.is_err(), "{line}");
    }
}

fn events_of<E: Copy + 'static>(sim: &Simulation) -> Vec<E> {
    let log = sim.context().events.turn_log();
    log.iter()
        .filter_map(|e| (**e).as_any().downcast_ref::<E>().copied())
        .collect()
}

fn check(sim: &Simulation, what: &str) {
    assert_conserved(sim, what);
    assert_supply_accounts(sim, what);
    assert_metal_identity(sim, what);
    assert_hoard_identity(sim, what);
    assert_physical_balance(sim, what);
}

/// Plays the rest of the year and makes it one without a deficit.
fn sound_year(sim: &mut Simulation) {
    while sim.turn() % YEAR != 0 {
        sim.step().expect("step");
        check(sim, "a sound year");
    }
    let c = cred_mut(sim);
    c.year_end_excess[N] = 0;
    c.behind_at_year_end[N] = 0;
    c.year_end_debt_ratio[N] = 0;
}

/// The scripted case of spec section 7.
#[test]
fn pressed_then_sound_nation_goes_full_circle() {
    let mut sim = build_pressed(&[]);
    assert_eq!(nations_of(&sim, continent(&sim) as usize), [N]);
    press_nation(&mut sim, N);
    a_debasement_and_a_year_of_hoarding(&mut sim);
    a_rival_coin_becomes_the_standard(&mut sim);
    the_recoinage_starts(&mut sim);
    the_recoinage_ends(&mut sim);
    assert_saved_and_loaded(&sim);
}

/// The base falls at once, then the new pieces are in the wallet.
fn a_debasement_and_a_year_of_hoarding(sim: &mut Simulation) {
    let c = continent(sim);
    let base = cred(sim).base[N];
    assert_eq!(cred(sim).fineness[N], 1000);
    sim.step().expect("the new year");
    assert_eq!(events_of::<Debased>(sim).len(), 1);
    assert_eq!(events_of::<StandardCoinChanged>(sim), []);
    assert_eq!(
        (cred(sim).fineness[N], cred(sim).base[N]),
        (900, base - 200)
    );
    assert!(cred(sim).remint_gain[N] > 0);
    assert!(cred(sim).quality[c as usize] < 1000);
    let mut hoarded = 0;
    while sim.turn() % YEAR != 0 {
        sim.step().expect("step");
        check(sim, "the bad year");
        hoarded = hoarded.max(cash_hoarded(sim));
    }
    assert!(hoarded > 0, "households hoard in a bad year");
}

/// A rival's good coin holds the share and the margin a new standard needs.
fn a_rival_coin_becomes_the_standard(sim: &mut Simulation) {
    let c = continent(sim);
    sound_year(sim);
    let coinage = sim.context_mut().world.get_mut::<Coinage>();
    let free: Vec<_> = coinage.circulating(c).collect();
    for (issuer, fineness, coins) in free {
        coinage.book(c, issuer, fineness, -coins / 2);
        coinage.book(c, OTHER as i32, 1000, coins / 2);
    }
    cred_mut(sim).bonus[OTHER] = 100;
    assert_ne!(cred(sim).standard_issuer[c as usize], OTHER as i32);
    sim.step().expect("the new year");
    let changes = events_of::<StandardCoinChanged>(sim);
    assert_eq!((changes.len(), changes[0].issuer), (1, OTHER as i32));
    assert!(events_of::<RecoinageStarted>(sim).is_empty());
    assert_eq!(cred(sim).sound_years[N], 1);
}

/// Two sound years, and metal for a part of the coins.
fn the_recoinage_starts(sim: &mut Simulation) {
    sound_year(sim);
    assert!(coins_at(sim, 900) > 0);
    let needed = metal_needed(coins_at(sim, 900), 900, 1000);
    give_metal(sim, needed / PAR / 2);
    sim.step().expect("the new year");
    assert_eq!(events_of::<RecoinageStarted>(sim).len(), 1);
    assert_eq!(events_of::<RecoinageCompleted>(sim), []);
    assert_eq!((cred(sim).fineness[N], cred(sim).recoining[N]), (1000, 1));
    check(sim, "the start");
}

fn the_recoinage_ends(sim: &mut Simulation) {
    sound_year(sim);
    let needed = metal_needed(coins_at(sim, 900), 900, 1000);
    assert!(needed > 0);
    give_metal(sim, needed / PAR + 1);
    sim.step().expect("the new year");
    assert_eq!(events_of::<RecoinageStarted>(sim), []);
    assert_eq!(events_of::<RecoinageCompleted>(sim).len(), 1);
    assert_eq!(coins_at(sim, 900), 0);
    assert!(cred(sim).base[N] >= 700);
    check(sim, "the end");
}

fn cash_hoarded(sim: &Simulation) -> i64 {
    let hoards = &sim.world().get::<HouseholdHoards>().hoards;
    hoards.balance.iter().sum()
}

/// Leaves the nation with exactly these units of solith, from outside the world.
fn give_metal(sim: &mut Simulation, units: i64) {
    sell_all_metal(sim.context_mut(), N);
    let world = &mut sim.context_mut().world;
    let coinage = world.get_mut::<Coinage>();
    coinage.add_fine(N, SOLITH, units * 1000, 0, MetalSource::Bought);
    world.get_mut::<MetalFlows>().made[SOLITH] += units * 1000;
}
