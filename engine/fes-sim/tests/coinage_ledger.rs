//! Plan 4b Task 2: the coin ledger by issuer and fineness and the value function (spec L1–L5).
use crate::common;

use common::build_sample;
use common::coinage::{assert_ledger_matches_supply, nations_of};
use fes_sim::economy::coinage::{coin_value, Coinage, CoinageRules, NO_ISSUER};
use fes_sim::economy::coinage_system::NationMinted;
use fes_sim::economy::credibility::Credibility;
use fes_sim::Simulation;

const FIRST_MINT: i32 = 52;

fn rules() -> CoinageRules {
    CoinageRules {
        k_permille: 30,
        par: [100, 80],
        bullion_years_permille: 1500,
        fineness: 1000,
    }
}

#[test]
fn start_supply_is_booked_evenly_to_the_nations() {
    let mut c = Coinage::new(3, 1);
    c.set_up(&[1_000_001], &[0, 0, 0], &rules());
    let rows: Vec<_> = c.rows(0).collect();
    assert_eq!(
        rows,
        vec![(0, 1000, 333_335), (1, 1000, 333_333), (2, 1000, 333_333)]
    );
    assert_eq!(c.issued(0), 1_000_001);

    let sim = build_sample(&[]);
    assert_ledger_matches_supply(&sim, "turn 0");
    let coinage = sim.world().get::<Coinage>();
    for c in 0..coinage.path_target.len() {
        let issuers: Vec<i32> = coinage.rows(c as i32).map(|(i, _, _)| i).collect();
        let nations: Vec<i32> = nations_of(&sim, c).iter().map(|&n| n as i32).collect();
        assert_eq!(issuers, nations);
    }
}

#[test]
fn nationless_continent_is_booked_to_issuer_minus_one() {
    let mut c = Coinage::new(1, 2);
    c.set_up(&[400, 900], &[0], &rules());
    assert_eq!(c.rows(1).collect::<Vec<_>>(), vec![(NO_ISSUER, 1000, 900)]);
    assert_eq!(c.rows(0).collect::<Vec<_>>(), vec![(0, 1000, 400)]);
    assert_eq!(c.path_target, vec![400, 900]);
}

/// The ledger right after the first mint (turn 52). The checks run inside
/// `coinage_mint::coins_are_conserved_and_saved`, which steps the same world, so the year is
/// stepped once for both files. `before` is the ledger at turn 0, `mints` the events of turn 52.
pub(crate) fn check_first_mint(sim: &Simulation, mints: &[NationMinted], before: &Coinage) {
    minted_coins_are_booked_to_their_issuer(sim, mints, before);
    every_row_has_the_standard_fineness(sim);
    every_coin_is_worth_one_unit(sim);
    ledger_is_saved_and_loaded(sim);
}

fn minted_coins_are_booked_to_their_issuer(
    sim: &Simulation,
    mints: &[NationMinted],
    before: &Coinage,
) {
    assert!(
        !mints.is_empty(),
        "minted_coins_are_booked_to_their_issuer: no mint at turn {FIRST_MINT}"
    );
    let after = sim.world().get::<Coinage>();
    let row = |c: &Coinage, continent: i32, issuer: i32| {
        c.rows(continent)
            .filter(|&(i, _, _)| i == issuer)
            .map(|(_, _, coins)| coins)
            .sum::<i64>()
    };
    for m in mints {
        assert_eq!(
            row(after, m.continent, m.nation),
            row(before, m.continent, m.nation) + m.coins,
            "minted_coins_are_booked_to_their_issuer: {m:?}"
        );
    }
    assert_ledger_matches_supply(
        sim,
        "minted_coins_are_booked_to_their_issuer: after the first mint",
    );
}

fn every_row_has_the_standard_fineness(sim: &Simulation) {
    let standard = sim
        .context()
        .services
        .database
        .config
        .currency_standard_fineness_permille;
    let c = sim.world().get::<Coinage>();
    for continent in 0..c.path_target.len() as i32 {
        assert!(
            c.rows(continent).all(|(_, f, _)| f == standard),
            "every_row_has_the_standard_fineness: continent {continent}"
        );
    }
}

/// Rewritten by Plan 4c Task 1: a coin is worth its metal times 1 + its issuer's bonus, so a row
/// at the standard fineness whose issuer has no bonus is worth exactly one unit (1000 permille).
fn every_coin_is_worth_one_unit(sim: &Simulation) {
    let c = sim.world().get::<Coinage>();
    let cred = sim.world().get::<Credibility>();
    for continent in 0..c.path_target.len() as i32 {
        for (issuer, fineness, _) in c.rows(continent) {
            let bonus = if issuer == NO_ISSUER {
                0
            } else {
                cred.bonus[issuer as usize]
            };
            assert_eq!(
                coin_value(cred, issuer, fineness, 1000),
                i64::from(fineness) * (1000 + bonus) / 1000,
                "every_coin_is_worth_one_unit: continent {continent}, issuer {issuer}"
            );
        }
    }
}

fn ledger_is_saved_and_loaded(sim: &Simulation) {
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("ledger_is_saved_and_loaded: load");
    assert_eq!(
        loaded.world().get::<Coinage>(),
        sim.world().get::<Coinage>(),
        "ledger_is_saved_and_loaded"
    );
    common::assert_saved_and_loaded(sim);
}

#[test]
fn spoiled_amounts_are_refused_at_load() {
    use fes_core::io::{DotNetReader, DotNetWriter};
    use fes_sim::economy::coinage::{METAL_LIMIT, SOLITH};
    use fes_sim::world::Component;

    let mut good = Coinage::new(2, 1);
    good.set_up(&[4_000_000], &[0, 0], &rules());
    let read = |c: &Coinage, version: i32| {
        let mut w = DotNetWriter::new(Vec::new());
        c.write(&mut w);
        let mut back = Coinage::new(2, 1);
        back.read(&mut DotNetReader::new(&w.into_inner()), version)
            .map(|()| back)
    };
    let load = |c: &Coinage| read(c, c.version());
    assert_eq!(load(&good).unwrap(), good);
    assert_eq!(good.version(), 3);
    assert!(read(&good, 2).is_err(), "a save from before the offers");
    let mut offered = good.clone();
    assert_eq!(offered.offer_bullion(0, SOLITH, 5), 5);
    offered.settle_offer(0, SOLITH, 2);
    offered.sale_proceeds[0] = 50;
    assert_eq!(load(&offered).unwrap(), offered);

    let negative_coins = Coinage {
        ledger_coins: vec![-1; good.ledger_coins.len()],
        ..good.clone()
    };
    let mut negative_metal = good.clone();
    negative_metal.bought[SOLITH][1] = -5_000;
    negative_metal.bullion[SOLITH][1] -= 5;
    let mut huge = good.clone();
    huge.start[SOLITH][0] = i64::MAX;
    huge.bullion[SOLITH][0] = i64::MAX;
    let mut over = good.clone();
    over.start[SOLITH][0] = METAL_LIMIT + 1;
    over.bullion[SOLITH][0] = METAL_LIMIT + 1;
    let mut broken_identity = good.clone();
    broken_identity.bullion[SOLITH][0] += 1;
    let mut oversold = good.clone();
    oversold.settle_offer(0, SOLITH, 1);
    for (what, spoiled) in [
        ("negative ledger coins", negative_coins),
        ("negative metal", negative_metal),
        ("i64::MAX bullion", huge),
        ("bullion over the limit", over),
        ("metal identity", broken_identity),
        ("more sold than was offered", oversold),
    ] {
        assert!(load(&spoiled).is_err(), "{what} loaded");
    }
}
