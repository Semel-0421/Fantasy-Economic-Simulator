//! Plan 4b Task 1: metal by nation, the k% path and the yearly mint (spec M1–M5, K1–K4, C1–C7,
//! R3). The shipped map has one nation per continent; the cases it cannot show (several nations,
//! a continent without one, odd rooms) run on the `Coinage` component alone.
use crate::coinage_ledger;
use crate::common;

use common::build_sample;
use common::coinage::{assert_metal_identity, assert_on_or_under_path, nations_of};
use fes_sim::agents::bank_system::refill_shares;
use fes_sim::agents::BankState;
use fes_sim::economy::coinage::{Coinage, CoinageRules, MetalSource, ARGEN, SOLITH};
use fes_sim::economy::coinage_split::{bullion_target, start_bullion};
use fes_sim::economy::coinage_system::NationMinted;
use fes_sim::economy::CurrencyState;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{SimEventRecord, Simulation};

const FIRST_MINT: i32 = 52;

fn world() -> Simulation {
    build_sample(&[])
}

/// A world whose wallets never reach the floor of the mint's purchases, so no nation buys metal.
fn world_without_purchases() -> Simulation {
    build_sample(&["mint.wallet_floor_permille,1000000000"])
}

fn rules(sim: &Simulation) -> CoinageRules {
    CoinageRules::of(&sim.context().services.database.config)
}

/// Steps through `turn` and returns the events of that turn.
fn run_through(sim: &mut Simulation, turn: i32) -> Vec<SimEventRecord> {
    let mut events = Vec::new();
    while sim.turn() <= turn {
        events = sim.step().expect("step").events;
    }
    events
}

fn minted(events: &[SimEventRecord]) -> Vec<NationMinted> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::NationMinted(m) => Some(*m),
            _ => None,
        })
        .collect()
}

fn coinage(sim: &mut Simulation) -> &mut Coinage {
    sim.context_mut().world.get_mut::<Coinage>()
}

fn set_bullion(sim: &mut Simulation, solith: i64, argen: i64) {
    let c = coinage(sim);
    c.bullion[SOLITH].fill(solith);
    c.bullion[ARGEN].fill(argen);
    c.start[SOLITH].fill(solith);
    c.start[ARGEN].fill(argen);
}

fn stepped(target: i64, k: i64) -> i64 {
    target + (target as i128 * k as i128 / 1000) as i64
}

#[test]
fn every_nation_starts_with_its_bullion_target() {
    let sim = world();
    let r = rules(&sim);
    let c = sim.world().get::<Coinage>();
    let supply = &sim.world().get::<CurrencyState>().coin_supply;
    for (continent, &s) in supply.iter().enumerate() {
        let nations = nations_of(&sim, continent);
        let target = bullion_target(
            s,
            r.k_permille,
            nations.len() as i64,
            r.bullion_years_permille,
        );
        let (solith, argen) = start_bullion(target, r.par[SOLITH], r.par[ARGEN]);
        assert!(solith > 0 && argen > 0);
        for n in nations {
            assert_eq!((c.bullion[SOLITH][n], c.bullion[ARGEN][n]), (solith, argen));
            assert_eq!((c.start[SOLITH][n], c.start[ARGEN][n]), (solith, argen));
            for metal in [SOLITH, ARGEN] {
                assert_eq!((c.bought[metal][n], c.melted[metal][n]), (0, 0));
                assert_eq!(c.struck[metal][n], 0);
            }
        }
    }
}

#[test]
fn path_starts_at_the_seeded_supply_not_the_config_value() {
    let sim = world();
    let currency = sim.world().get::<CurrencyState>();
    let path = &sim.world().get::<Coinage>().path_target;
    assert_eq!(path, &currency.coin_supply);
    let configured = sim.context().services.database.config.initial_coin_supply;
    assert!(path.iter().any(|&t| t != configured));
}

#[test]
fn new_coins_land_in_the_minting_nations_wallet() {
    let mut sim = world();
    let events = run_through(&mut sim, FIRST_MINT);
    let mints = minted(&events);
    assert!(!mints.is_empty());
    let records = sim.world().journal.records();
    let from_genesis: Vec<_> = records
        .iter()
        .filter(|r| r.turn == FIRST_MINT && r.payer == Account::Genesis)
        .collect();
    for m in &mints {
        assert!(m.coins > 0);
        let to = |payee: Account| -> i64 {
            from_genesis
                .iter()
                .filter(|r| r.payee == payee && r.kind == TransferKind::Mint)
                .map(|r| r.amount)
                .sum()
        };
        let state = to(Account::BankReserve(m.nation));
        let crown = to(Account::CrownPurse(m.nation));
        assert_eq!(state + crown, m.coins, "nation {}", m.nation);
        let gain = sim.world().get::<Coinage>().mint_gain[m.nation as usize];
        assert_eq!(crown, gain.max(0), "nation {}", m.nation);
    }
    assert!(from_genesis
        .iter()
        .all(|r| matches!(r.payee, Account::BankReserve(_) | Account::CrownPurse(_))));
}

#[test]
fn metal_without_room_stays_as_bullion() {
    let mut sim = world();
    run_through(&mut sim, FIRST_MINT);
    let c = sim.world().get::<Coinage>();
    for n in 0..c.nation_count() {
        assert!(c.bullion_value(n, rules(&sim).par) > 0, "nation {n}");
        assert!(c.struck[SOLITH][n] + c.struck[ARGEN][n] > 0, "nation {n}");
    }
}

#[test]
fn supply_reaches_the_target_while_bullion_lasts() {
    let mut sim = world();
    let r = rules(&sim);
    let room: i64 = sim
        .world()
        .get::<Coinage>()
        .path_target
        .iter()
        .map(|&t| stepped(t, r.k_permille))
        .max()
        .unwrap();
    set_bullion(&mut sim, room * 2 / r.par[SOLITH], room * 2 / r.par[ARGEN]);
    run_through(&mut sim, FIRST_MINT);
    let target = sim.world().get::<Coinage>().path_target.clone();
    let supply = sim.world().get::<CurrencyState>().coin_supply.clone();
    for c in 0..target.len() {
        let nations = nations_of(&sim, c).len() as i64;
        assert!(
            target[c] - supply[c] < nations * r.par[SOLITH],
            "continent {c}"
        );
        assert!(target[c] >= supply[c]);
    }
    assert_metal_identity(&sim, "after the mint");
}

#[test]
fn added_bullion_is_minted_at_the_next_mint() {
    let mut sim = world_without_purchases();
    let par = rules(&sim).par[SOLITH];
    set_bullion(&mut sim, 0, 0);
    coinage(&mut sim).add_fine(0, SOLITH, 10_000, 0, MetalSource::Bought);
    let events = run_through(&mut sim, FIRST_MINT);
    let mints = minted(&events);
    assert_eq!(mints.len(), 1);
    assert_eq!((mints[0].nation, mints[0].coins), (0, 10 * par));
    assert_eq!((mints[0].solith, mints[0].argen), (10, 0));
    let c = sim.world().get::<Coinage>();
    assert_eq!(c.bought[SOLITH][0], 10_000);
    assert_eq!(c.bullion[SOLITH][0], 0);
    assert_metal_identity(&sim, "after the mint");
}

#[test]
fn exhausted_metal_mints_nothing_and_does_not_panic() {
    let mut sim = world_without_purchases();
    let k = rules(&sim).k_permille;
    set_bullion(&mut sim, 0, 0);
    let start = sim.world().get::<Coinage>().path_target.clone();
    let supply = sim.world().get::<CurrencyState>().coin_supply.clone();
    let events = run_through(&mut sim, FIRST_MINT);
    assert!(minted(&events).is_empty());
    assert_eq!(sim.world().get::<CurrencyState>().coin_supply, supply);
    let year1: Vec<i64> = start.iter().map(|&t| stepped(t, k)).collect();
    assert_eq!(sim.world().get::<Coinage>().path_target, year1);
    let totals: Vec<i64> = events
        .iter()
        .filter_map(|e| match e {
            SimEventRecord::CurrencyMinted(m) => Some(m.coins),
            _ => None,
        })
        .collect();
    assert_eq!(totals, vec![0; start.len()]);
}

/// One continent with the given nations; the target steps from 1,000 to 1,030.
fn one_continent(nations: usize, supply: i64) -> (Coinage, i64) {
    let mut c = Coinage::new(nations, 1);
    c.path_target[0] = 1000;
    (c, supply)
}

fn test_rules() -> CoinageRules {
    CoinageRules {
        k_permille: 30,
        par: [100, 80],
        bullion_years_permille: 1500,
        fineness: 1000,
    }
}

#[test]
fn solith_only_nation_leaves_the_odd_coins_unminted() {
    let (mut c, supply) = one_continent(1, 960);
    c.add_fine(0, SOLITH, 5_000, 0, MetalSource::Bought);
    let plan = c.plan_mint(0, supply, &[(0, 1000)], &test_rules());
    assert_eq!(c.path_target[0], 1030);
    assert!(plan.iter().all(|&(_, s, a)| s == 0 && a == 0));
    assert_eq!(c.bullion[SOLITH][0], 5);
}

#[test]
fn single_nation_takes_what_its_metal_allows() {
    let r = test_rules();
    let (mut c, supply) = one_continent(1, 0);
    c.add_fine(0, SOLITH, 3_000, 0, MetalSource::Bought);
    c.add_fine(0, ARGEN, 2_000, 0, MetalSource::Bought);
    let plan = c.plan_mint(0, supply, &[(0, 1000)], &r);
    assert_eq!(plan, vec![(0, 3, 2)]);
    assert_eq!(c.strike((0, 1000), 0, (3, 2), &r), 460);
    assert_eq!(c.minted_last_year[0], 460);

    let (mut c, supply) = one_continent(1, 1000);
    c.add_fine(0, SOLITH, 3_000, 0, MetalSource::Bought);
    c.add_fine(0, ARGEN, 2_000, 0, MetalSource::Bought);
    // Room 30: one argen would be 80, so nothing fits.
    assert!(c.plan_mint(0, supply, &[(0, 1000)], &r).is_empty());

    let (mut c, supply) = one_continent(1, 800);
    c.add_fine(0, SOLITH, 3_000, 0, MetalSource::Bought);
    c.add_fine(0, ARGEN, 2_000, 0, MetalSource::Bought);
    // Room 230, worth less than the bullion's 460.
    let plan = c.plan_mint(0, supply, &[(0, 1000)], &r);
    let coins: i64 = plan.iter().map(|&(_, s, a)| s * 100 + a * 80).sum();
    assert!(coins <= 230 && coins > 230 - 100);
}

#[test]
fn continent_without_nations_mints_nothing() {
    let r = test_rules();
    let mut c = Coinage::new(1, 2);
    c.set_up(&[5_000, 7_000], &[0], &r);
    assert_eq!(c.path_target, vec![5_000, 7_000]);
    let plan = c.plan_mint(1, 7_000, &[], &r);
    assert!(plan.is_empty());
    assert_eq!(c.path_target[1], 7_000);
    let plan = c.plan_mint(0, 5_000, &[(0, 1000)], &r);
    assert_eq!(c.path_target[0], 5_150);
    assert!(!plan.is_empty());
}

#[test]
fn refill_is_pro_rata_to_what_wallets_can_spend() {
    assert_eq!(refill_shares(40, &[300, 100]), vec![30, 10]);
    assert_eq!(refill_shares(10, &[5, 5, 5]), vec![4, 3, 3]);
    assert_eq!(refill_shares(5, &[1, 3, 3]), vec![0, 3, 2]);
    assert_eq!(refill_shares(500, &[300, 100]), vec![300, 100]);
}

#[test]
fn refill_spreads_the_remainder_over_wallets_with_room() {
    assert_eq!(refill_shares(2, &[1, 1, 1]), vec![1, 1, 0]);
    assert_eq!(refill_shares(3, &[1, 1, 1]), vec![1, 1, 1]);
    assert_eq!(refill_shares(3, &[1, 2, 1]), vec![1, 2, 0]);
    for (need, spendable, expected) in [
        (7, vec![1, 1, 1, 1, 9], vec![0, 0, 0, 0, 7]),
        (4, vec![1, 1, 1, 2], vec![1, 1, 0, 2]),
    ] {
        let shares = refill_shares(need, &spendable);
        assert_eq!(shares, expected);
        for (share, wallet) in shares.into_iter().zip(spendable) {
            assert!(share <= wallet);
        }
    }
}

#[test]
fn refill_with_empty_wallets_takes_nothing() {
    assert_eq!(refill_shares(40, &[0, 0]), vec![0, 0]);
    assert_eq!(refill_shares(40, &[]), Vec::<i64>::new());
    let mut sim = world();
    let wallets: Vec<i64> = sim.world().get::<BankState>().reserve.clone();
    for (n, coins) in wallets.into_iter().enumerate() {
        fes_sim::stats::transfer(
            &mut sim.context_mut().world,
            Account::BankReserve(n as i32),
            Account::Genesis,
            coins,
            TransferKind::WriteOff,
        );
    }
    sim.step()
        .expect("a refill with nothing to spend does not fail");
}

/// Also checks the k% path steps and, at the first mint, the coin ledger of `coinage_ledger`:
/// they need the same world, so it is stepped once.
#[test]
fn coins_are_conserved_and_saved() {
    let mut sim = world();
    let k = rules(&sim).k_permille;
    let before = sim.world().get::<Coinage>().clone();
    let mut path = before.path_target.clone();
    for _ in 0..5 * 52 {
        let events = sim.step().expect("step").events;
        common::assert_conserved(&sim, "coinage");
        assert_on_or_under_path(&sim, "coinage");
        target_steps_by_k_each_year(&sim, k, &mut path);
        if sim.turn() == FIRST_MINT + 1 {
            coinage_ledger::check_first_mint(&sim, &minted(&events), &before);
        }
    }
    assert_metal_identity(&sim, "five years");
    common::assert_saved_and_loaded(&sim);
}

/// The path target holds through each year and steps by k at each new year (turns 52 and 104
/// are checked; `path` carries the expected target).
fn target_steps_by_k_each_year(sim: &Simulation, k: i64, path: &mut Vec<i64>) {
    let turn = sim.turn();
    if turn == FIRST_MINT + 1 || turn == 2 * FIRST_MINT + 1 {
        *path = path.iter().map(|&t| stepped(t, k)).collect();
    }
    if turn <= 2 * FIRST_MINT + 1 {
        assert_eq!(
            sim.world().get::<Coinage>().path_target,
            *path,
            "target_steps_by_k_each_year: after turn {}",
            turn - 1
        );
    }
}
