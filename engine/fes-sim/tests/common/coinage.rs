//! Coinage invariants (Plan 4b): the metal identity (M4), the path bound (K4) and the coin ledger
//! (L2), plus the small readers the coinage tests share.
use fes_sim::agents::PurseState;
use fes_sim::economy::coinage::{Coinage, ARGEN, SOLITH};
use fes_sim::economy::CurrencyState;
use fes_sim::Simulation;

/// Per nation index: its continent.
pub fn nation_continents(sim: &Simulation) -> Vec<i32> {
    let purses = sim.world().get::<PurseState>();
    (0..purses.nation_count)
        .map(|n| purses.continent_of(n))
        .collect()
}

/// The nations of a continent, in index order.
pub fn nations_of(sim: &Simulation, continent: usize) -> Vec<usize> {
    let continents = nation_continents(sim);
    (0..continents.len())
        .filter(|&n| continents[n] == continent as i32)
        .collect()
}

/// Y4: start + bought + melted − sold − struck == bullion + offered + carry, in fine thousandths,
/// for every nation and metal.
pub fn assert_metal_identity(sim: &Simulation, what: &str) {
    let c = sim.world().get::<Coinage>();
    for metal in [SOLITH, ARGEN] {
        for n in 0..c.nation_count() {
            assert_eq!(
                (c.start[metal][n] - c.sold[metal][n] - c.struck[metal][n]) * 1000
                    + c.bought[metal][n]
                    + c.melted[metal][n],
                (c.bullion[metal][n] + c.offered[metal][n]) * 1000 + c.carry[metal][n],
                "{what}: metal {metal} of nation {n}"
            );
        }
    }
}

/// Rows that keep the coin sound: no emergency, and more deficit years needed for a debasement than the run has.
pub const SOUND: [&str; 2] = [
    "emergency.chance_permille,0",
    "coinage.debase_deficit_years,1000",
];

/// K4: every continent's coin supply is on or under its path target.
pub fn assert_on_or_under_path(sim: &Simulation, what: &str) {
    let supply = &sim.world().get::<CurrencyState>().coin_supply;
    let path = &sim.world().get::<Coinage>().path_target;
    for (c, (&s, &t)) in supply.iter().zip(path).enumerate() {
        assert!(s <= t, "{what}: continent {c} supply {s} over path {t}");
    }
}

/// L2: the ledger rows of every continent sum to its coin supply.
pub fn assert_ledger_matches_supply(sim: &Simulation, what: &str) {
    let supply = &sim.world().get::<CurrencyState>().coin_supply;
    let coinage = sim.world().get::<Coinage>();
    for (c, &s) in supply.iter().enumerate() {
        assert_eq!(
            coinage.issued(c as i32),
            s,
            "{what}: ledger of continent {c}"
        );
    }
}
