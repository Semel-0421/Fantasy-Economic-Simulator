//! Recoinage (Plan 4c, spec R1 to R7): a state that has been sound for some years restores its coin
//! by buying in the debased pieces at its own cost.
use super::coinage::{Coinage, CoinageRules, ARGEN, SOLITH};
use super::coinage_split::metal_for;
use super::credibility::{Credibility, RECOINING, RECOIN_PAUSED};
use super::credibility_math::{coins_covered, metal_needed};
use super::hoards::recoin_hoards;
use crate::agents::PurseState;
use crate::world::WorldState;
use fes_data::SimulationConfig;

/// R7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RecoinageStarted {
    pub nation: i32,
    pub year: i32,
}

/// R7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RecoinageCompleted {
    pub nation: i32,
    pub year: i32,
}

/// What a new year's recoinages began and ended, for the caller to publish.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recoinages {
    pub started: Vec<RecoinageStarted>,
    pub completed: Vec<RecoinageCompleted>,
}

/// R1 to R6, the third yearly step (D0): after the debasements, before the mint.
pub fn recoin(world: &mut WorldState, config: &SimulationConfig, year: i32) -> Recoinages {
    let rules = CoinageRules::of(config);
    let mut out = Recoinages::default();
    for n in 0..world.get::<Credibility>().nation_count() {
        let mint = Mint {
            nation: n,
            continent: world.get::<PurseState>().continent_of(n),
            rules: &rules,
        };
        let nation = n as i32;
        let cred = world.get::<Credibility>();
        let starts = cred.recoining[n] == 0 && mint.may_start(world, config);
        if cred.recoining[n] == 0 && !starts {
            continue;
        }
        let cred = world.get_mut::<Credibility>();
        if starts {
            cred.fineness[n] = rules.fineness;
            out.started.push(RecoinageStarted { nation, year });
        } else if cred.deficit_years[n] > 0 {
            cred.recoining[n] = RECOIN_PAUSED;
            continue;
        }
        cred.recoining[n] = RECOINING;
        for (fineness, coins) in mint.debased(world) {
            mint.buy_in(world, fineness, coins);
        }
        if mint.debased(world).is_empty() {
            let cred = world.get_mut::<Credibility>();
            cred.recoining[n] = 0;
            cred.base[n] = cred.base[n].max(config.recoin.restored_permille);
            cred.clean_years[n] = 0;
            out.completed.push(RecoinageCompleted { nation, year });
        }
    }
    out
}

/// A nation's mint as it restores the nation's coin.
struct Mint<'a> {
    nation: usize,
    continent: i32,
    rules: &'a CoinageRules,
}

impl Mint<'_> {
    /// The nation's rows under the standard that have coins, hoarded ones included, lowest
    /// fineness first.
    fn debased(&self, world: &WorldState) -> Vec<(i32, i64)> {
        let rows = world.get::<Coinage>().rows(self.continent);
        rows.filter(|&(issuer, fineness, coins)| {
            issuer == self.nation as i32 && fineness < self.rules.fineness && coins > 0
        })
        .map(|(_, fineness, coins)| (fineness, coins))
        .collect()
    }

    /// R1.
    fn may_start(&self, world: &WorldState, config: &SimulationConfig) -> bool {
        let k = &config.recoin;
        let cred = world.get::<Credibility>();
        let standard = self.rules.fineness;
        if cred.fineness[self.nation] >= standard || cred.sound_years[self.nation] < k.sound_years {
            return false;
        }
        let needed: i128 = (self.debased(world).into_iter())
            .map(|(fineness, coins)| i128::from(metal_needed(coins, fineness, standard)))
            .sum();
        let bullion = world.get::<Coinage>();
        let bullion = i128::from(bullion.bullion_value(self.nation, self.rules.par));
        bullion * 1000 >= needed * i128::from(k.min_cover_permille)
    }

    /// R3: as many coins of the row as the bullion covers become standard coins, those in
    /// circulation first.
    fn buy_in(&self, world: &mut WorldState, fineness: i32, coins: i64) {
        let standard = self.rules.fineness;
        let metal = self.metal(world, metal_needed(coins, fineness, standard));
        let worth = self.worth(metal);
        let moved = coins.min(coins_covered(worth, fineness, standard));
        let row = (self.nation as i32, fineness);
        let circulating = world.get::<Coinage>().circulating_of(self.continent, row);
        let hoarded = (moved - circulating).max(0);
        if hoarded > 0 {
            recoin_hoards(world, self.continent, row, standard, hoarded);
        }
        world.get_mut::<Coinage>().restrike(
            (self.nation, self.continent),
            (fineness, standard),
            (moved, hoarded),
            metal,
        );
        world.get_mut::<Credibility>().recoin_metal[self.nation] += worth;
    }

    /// C3's choice for metal worth `needed`, and one unit more, argen before solith, when that is
    /// worth less and the nation has another.
    fn metal(&self, world: &WorldState, needed: i64) -> (i64, i64) {
        let bullion = &world.get::<Coinage>().bullion;
        let held = (bullion[SOLITH][self.nation], bullion[ARGEN][self.nation]);
        let par = self.rules.par;
        let (solith, argen) = metal_for(needed, held.0, held.1, par[SOLITH], par[ARGEN]);
        if self.worth((solith, argen)) >= needed {
            (solith, argen)
        } else if argen < held.1 {
            (solith, argen + 1)
        } else {
            (held.0.min(solith + 1), argen)
        }
    }

    fn worth(&self, (solith, argen): (i64, i64)) -> i64 {
        solith * self.rules.par[SOLITH] + argen * self.rules.par[ARGEN]
    }
}
