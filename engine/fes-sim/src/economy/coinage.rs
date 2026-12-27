//! Metal by nation, the k% path and the coin ledger (Plan 4b; section `economy.coinage`,
//! version 3). Bullion enters a nation only through `add_fine` after world start (M2) and
//! leaves only by striking (M4) or by a sale of what the nation put on offer (Plan 4m Y4). The world-free rules of the year are `plan_mint` and `strike`;
//! `coinage_system::mint` applies a strike to the world.
use super::coinage_split::{bullion_target, metal_for, split_room, start_bullion};
use super::credibility::Credibility;
use super::credibility_math::{coins_for_metal, metal_budget};
use super::{read_i64s, write_i64s, CurrencyState};
use crate::agents::PurseState;
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

pub const NO_ISSUER: i32 = -1;
pub const SOLITH: usize = 0;
pub const ARGEN: usize = 1;
/// Most fine units of one metal a nation's figure may hold in a save: bullion × par stays inside
/// i64 for any par below `fes_data::config::PAR_LIMIT`.
pub const METAL_LIMIT: i64 = 1 << 40;

pub use fes_data::config::COIN_LIMIT;

/// The data values of the coinage rules (spec M1, M2, K1, L4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoinageRules {
    pub k_permille: i64,
    /// Coins per fine unit, by metal.
    pub par: [i64; 2],
    pub bullion_years_permille: i64,
    /// The standard fineness, permille.
    pub fineness: i32,
}

impl CoinageRules {
    pub fn of(config: &SimulationConfig) -> Self {
        Self {
            k_permille: config.currency_k_permille,
            par: [config.coins_per_solith, config.coins_per_argen],
            bullion_years_permille: config.mint_bullion_years_permille,
            fineness: config.currency_standard_fineness_permille,
        }
    }
}

/// How metal entered a nation's bullion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetalSource {
    Bought,
    Melted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coinage {
    // per nation index; metal 0 = solith, 1 = argen
    /// Bullion at world start (M2).
    pub start: [Vec<i64>; 2],
    /// Whole fine units.
    pub bullion: [Vec<i64>; 2],
    /// Thousandths of a fine unit that do not yet make one, 0..=999: no coin value, never struck.
    pub carry: [Vec<i64>; 2],
    /// Fine thousandths that entered through `add_fine`, by source, since world start.
    pub bought: [Vec<i64>; 2],
    pub melted: [Vec<i64>; 2],
    /// Metal struck into coins.
    pub struck: [Vec<i64>; 2],
    pub struck_last_year: [Vec<i64>; 2],
    /// Whole fine units sold out of what was on offer, since world start.
    pub sold: [Vec<i64>; 2],
    /// Whole fine units on offer, apart from `bullion`: the nation's own raw-metal lots, with the
    /// units of them sold and not yet settled.
    pub offered: [Vec<i64>; 2],
    /// Coins the bullion held and offered cost, carry included, at its average.
    pub cost: [Vec<i64>; 2],
    pub minted_last_year: Vec<i64>,
    /// Coins, this year.
    pub spent_on_metal: Vec<i64>,
    pub mint_gain: Vec<i64>,
    /// Coins paid to the nation for lots it sold, since world start; no rule reads it.
    pub sale_proceeds: Vec<i64>,
    // per continent
    pub path_target: Vec<i64>,
    // coin ledger rows, sorted by (continent, issuer, fineness)
    pub ledger_continent: Vec<i32>,
    pub ledger_issuer: Vec<i32>,
    pub ledger_fineness: Vec<i32>,
    pub ledger_coins: Vec<i64>,
    /// Per row: the coins held in hoards (Plan 4c S3, H1a). The row's circulating coins are its
    /// coins less these.
    pub ledger_hoarded: Vec<i64>,
}

/// L5 as amended by 4c V5 (4m C2): a coin's value in permille, its fineness over the standard
/// times 1 + its issuer's clean-record bonus; the issuer −1 has no bonus. The base is not in it.
pub fn coin_value(credibility: &Credibility, issuer: i32, fineness: i32, standard: i32) -> i64 {
    let bonus = if issuer == NO_ISSUER {
        0
    } else {
        credibility.bonus[issuer as usize]
    };
    let value = i128::from(fineness) * (1000 + i128::from(bonus)) / i128::from(standard.max(1));
    value as i64
}

fn per_metal(nations: usize) -> [Vec<i64>; 2] {
    [vec![0; nations], vec![0; nations]]
}

impl Coinage {
    pub fn new(nation_count: usize, continent_count: usize) -> Self {
        Self {
            start: per_metal(nation_count),
            bullion: per_metal(nation_count),
            carry: per_metal(nation_count),
            bought: per_metal(nation_count),
            melted: per_metal(nation_count),
            struck: per_metal(nation_count),
            struck_last_year: per_metal(nation_count),
            sold: per_metal(nation_count),
            offered: per_metal(nation_count),
            cost: per_metal(nation_count),
            minted_last_year: vec![0; nation_count],
            spent_on_metal: vec![0; nation_count],
            mint_gain: vec![0; nation_count],
            sale_proceeds: vec![0; nation_count],
            path_target: vec![0; continent_count],
            ledger_continent: Vec::new(),
            ledger_issuer: Vec::new(),
            ledger_fineness: Vec::new(),
            ledger_coins: Vec::new(),
            ledger_hoarded: Vec::new(),
        }
    }

    pub fn nation_count(&self) -> usize {
        self.minted_last_year.len()
    }

    /// M2: the one place a nation gets metal after world start: `mils` fine thousandths for
    /// `coins`.
    pub fn add_fine(
        &mut self,
        nation: usize,
        metal: usize,
        mils: i64,
        coins: i64,
        source: MetalSource,
    ) {
        let fine = self.carry[metal][nation] + mils;
        self.bullion[metal][nation] += fine / 1000;
        self.carry[metal][nation] = fine % 1000;
        let counter = match source {
            MetalSource::Bought => &mut self.bought,
            MetalSource::Melted => &mut self.melted,
        };
        counter[metal][nation] += mils;
        self.cost[metal][nation] += coins;
    }

    /// Sets up to `units` of bullion apart as metal on offer; returns the units.
    pub fn offer_bullion(&mut self, nation: usize, metal: usize, units: i64) -> i64 {
        let units = units.clamp(0, self.bullion[metal][nation]);
        self.bullion[metal][nation] -= units;
        self.offered[metal][nation] += units;
        units
    }

    /// Metal on offer that found no buyer goes back into bullion.
    pub fn withdraw_offer(&mut self, nation: usize, metal: usize, units: i64) {
        self.offered[metal][nation] -= units;
        self.bullion[metal][nation] += units;
    }

    /// Metal on offer was sold: its title and its cost leave. The coins are counted where the
    /// wallet is paid.
    pub fn settle_offer(&mut self, nation: usize, metal: usize, units: i64) {
        self.take_cost(nation, metal, units);
        self.offered[metal][nation] -= units;
        self.sold[metal][nation] += units;
    }

    /// Y2: the cost that leaves with `units` of the metal, at the average of what is held and on
    /// offer and rounded down; all of it when no metal is left, carry included. Call it before the
    /// units leave.
    pub fn take_cost(&mut self, nation: usize, metal: usize, units: i64) -> i64 {
        let whole =
            i128::from(self.bullion[metal][nation]) + i128::from(self.offered[metal][nation]);
        let held = whole * 1000 + i128::from(self.carry[metal][nation]);
        let leaving = i128::from(units) * 1000;
        let cost = &mut self.cost[metal][nation];
        let part = if leaving >= held {
            *cost
        } else {
            (i128::from(*cost) * leaving / held) as i64
        };
        *cost -= part;
        part
    }

    /// The worth at par of the nation's whole units, those on offer included.
    pub fn metal_value(&self, nation: usize, par: [i64; 2]) -> i64 {
        [SOLITH, ARGEN].iter().fold(0i64, |sum, &m| {
            let units = self.bullion[m][nation].saturating_add(self.offered[m][nation]);
            sum.saturating_add(units.saturating_mul(par[m]))
        })
    }

    pub fn bullion_value(&self, nation: usize, par: [i64; 2]) -> i64 {
        let value = |metal: usize| self.bullion[metal][nation].saturating_mul(par[metal]);
        value(SOLITH).saturating_add(value(ARGEN))
    }

    /// Adds to the row, creating it; rows stay sorted by (continent, issuer, fineness).
    pub fn book(&mut self, continent: i32, issuer: i32, fineness: i32, coins: i64) {
        if coins == 0 {
            return;
        }
        let key = (continent, issuer, fineness);
        let row = |i: usize| {
            (
                self.ledger_continent[i],
                self.ledger_issuer[i],
                self.ledger_fineness[i],
            )
        };
        let n = self.ledger_coins.len();
        let i = (0..n).find(|&i| row(i) >= key).unwrap_or(n);
        if i < n && row(i) == key {
            let held = self.ledger_coins[i].checked_add(coins);
            self.ledger_coins[i] = held.expect("a row fits i64 (COIN_LIMIT)");
            return;
        }
        self.ledger_continent.insert(i, continent);
        self.ledger_issuer.insert(i, issuer);
        self.ledger_fineness.insert(i, fineness);
        self.ledger_coins.insert(i, coins);
        self.ledger_hoarded.insert(i, 0);
    }

    /// Moves `coins` of the row into the hoards, or out of them when negative (H1a).
    pub fn hoard(&mut self, continent: i32, (issuer, fineness): (i32, i32), coins: i64) {
        if coins == 0 {
            return;
        }
        let key = (continent, issuer, fineness);
        let row = (0..self.ledger_coins.len()).find(|&i| {
            let (c, n) = (self.ledger_continent[i], self.ledger_issuer[i]);
            (c, n, self.ledger_fineness[i]) == key
        });
        let row = row.expect("hoarded coins have a ledger row");
        let hoarded = self.ledger_hoarded[row] + coins;
        assert!((0..=self.ledger_coins[row]).contains(&hoarded));
        self.ledger_hoarded[row] = hoarded;
    }

    /// (issuer, fineness, circulating coins) of the continent's rows (S1, S3).
    pub fn circulating(&self, continent: i32) -> impl Iterator<Item = (i32, i32, i64)> + '_ {
        (0..self.ledger_coins.len())
            .filter(move |&i| self.ledger_continent[i] == continent)
            .map(|i| {
                (
                    self.ledger_issuer[i],
                    self.ledger_fineness[i],
                    self.ledger_coins[i] - self.ledger_hoarded[i],
                )
            })
    }

    /// The circulating coins of one row, 0 without the row.
    pub fn circulating_of(&self, continent: i32, row: (i32, i32)) -> i64 {
        self.circulating(continent)
            .find(|&(issuer, fineness, _)| (issuer, fineness) == row)
            .map_or(0, |(_, _, coins)| coins)
    }

    /// ((issuer, fineness), hoarded coins) of the continent's rows that have some.
    pub(crate) fn hoarded(&self, continent: i32) -> impl Iterator<Item = ((i32, i32), i128)> + '_ {
        (0..self.ledger_coins.len())
            .filter(move |&i| self.ledger_continent[i] == continent && self.ledger_hoarded[i] != 0)
            .map(|i| {
                let row = (self.ledger_issuer[i], self.ledger_fineness[i]);
                (row, i128::from(self.ledger_hoarded[i]))
            })
    }

    /// Σ coins of the continent's rows.
    pub fn issued(&self, continent: i32) -> i64 {
        self.rows(continent).map(|(_, _, coins)| coins).sum()
    }

    /// (issuer, fineness, coins) of the continent's rows.
    pub fn rows(&self, continent: i32) -> impl Iterator<Item = (i32, i32, i64)> + '_ {
        (0..self.ledger_coins.len())
            .filter(move |&i| self.ledger_continent[i] == continent)
            .map(|i| {
                (
                    self.ledger_issuer[i],
                    self.ledger_fineness[i],
                    self.ledger_coins[i],
                )
            })
    }

    /// World start: the path at the start supply (K2), each nation's start bullion (M2), the start
    /// supply booked evenly to the continent's nations, remainder to the lowest-numbered (L3).
    pub fn set_up(&mut self, supply: &[i64], nation_continent: &[i32], rules: &CoinageRules) {
        for (c, &coins) in supply.iter().enumerate() {
            self.path_target[c] = coins;
            let nations = nations_of(nation_continent, c);
            if nations.is_empty() {
                self.book(c as i32, NO_ISSUER, rules.fineness, coins);
            } else {
                self.set_up_nations(c, coins, &nations, rules);
            }
        }
    }

    fn set_up_nations(&mut self, c: usize, coins: i64, nations: &[usize], rules: &CoinageRules) {
        let count = nations.len() as i64;
        let target = bullion_target(coins, rules.k_permille, count, rules.bullion_years_permille);
        let (solith, argen) = start_bullion(target, rules.par[SOLITH], rules.par[ARGEN]);
        for &n in nations {
            self.start[SOLITH][n] = solith;
            self.start[ARGEN][n] = argen;
            self.bullion[SOLITH][n] = solith;
            self.bullion[ARGEN][n] = argen;
            self.cost[SOLITH][n] = solith * rules.par[SOLITH];
            self.cost[ARGEN][n] = argen * rules.par[ARGEN];
            self.book(c as i32, n as i32, rules.fineness, coins / count);
        }
        self.book(c as i32, nations[0] as i32, rules.fineness, coins % count);
    }

    /// K2, K3, C1–C4 for one continent: steps its target and returns (nation, solith, argen) for
    /// each of `nations`, given with the fineness it strikes at, that strikes metal: no more than
    /// its share's coins hold (D2). A continent with no nation does not step (M5).
    pub fn plan_mint(
        &mut self,
        continent: usize,
        supply: i64,
        nations: &[(usize, i32)],
        rules: &CoinageRules,
    ) -> Vec<(usize, i64, i64)> {
        if nations.is_empty() {
            return Vec::new();
        }
        let target = self.path_target[continent];
        let stepped = i128::from(target) * (1000 + i128::from(rules.k_permille)) / 1000;
        self.path_target[continent] = stepped.clamp(0, i128::from(COIN_LIMIT)) as i64;
        let room = (self.path_target[continent] - supply).max(0);
        let values: Vec<i64> = nations
            .iter()
            .map(|&(n, _)| self.bullion_value(n, rules.par))
            .collect();
        let shares = split_room(room, &values, &values);
        nations
            .iter()
            .zip(shares)
            .map(|(&(n, fineness), share)| {
                let (solith, argen) = (self.bullion[SOLITH][n], self.bullion[ARGEN][n]);
                let worth = metal_budget(share, fineness, rules.fineness);
                let (s, a) = metal_for(worth, solith, argen, rules.par[SOLITH], rules.par[ARGEN]);
                (n, s, a)
            })
            .filter(|&(_, s, a)| s + a > 0)
            .collect()
    }

    /// Takes metal from bullion into coins; returns its cost.
    fn spend(&mut self, nation: usize, (solith, argen): (i64, i64)) -> i64 {
        let mut cost = 0;
        for (metal, units) in [(SOLITH, solith), (ARGEN, argen)] {
            cost += self.take_cost(nation, metal, units);
            self.bullion[metal][nation] -= units;
            self.struck[metal][nation] += units;
        }
        cost
    }

    /// R3: `coins` of the nation's row, `hoarded` of them from hoards, become coins of fineness
    /// `to` with the metal of its bullion. No gain is booked.
    pub(crate) fn restrike(
        &mut self,
        (nation, continent): (usize, i32),
        (from, to): (i32, i32),
        (coins, hoarded): (i64, i64),
        metal: (i64, i64),
    ) {
        let issuer = nation as i32;
        self.spend(nation, metal);
        self.hoard(continent, (issuer, from), -hoarded);
        self.book(continent, issuer, from, -coins);
        self.book(continent, issuer, to, coins);
        self.hoard(continent, (issuer, to), hoarded);
    }

    /// Takes the metal and its cost from bullion, counts it struck and books the coins it backs at
    /// `fineness` (D2) and the gain (Y2); returns the coins.
    pub fn strike(
        &mut self,
        (nation, fineness): (usize, i32),
        continent: usize,
        (solith, argen): (i64, i64),
        rules: &CoinageRules,
    ) -> i64 {
        let cost = self.spend(nation, (solith, argen));
        self.struck_last_year[SOLITH][nation] += solith;
        self.struck_last_year[ARGEN][nation] += argen;
        let worth = solith * rules.par[SOLITH] + argen * rules.par[ARGEN];
        let coins = coins_for_metal(worth, fineness, rules.fineness);
        self.minted_last_year[nation] += coins;
        self.mint_gain[nation] += coins - cost;
        self.book(continent as i32, nation as i32, fineness, coins);
        coins
    }

    /// Clears the figures of the year before.
    pub fn start_year(&mut self) {
        for metal in [SOLITH, ARGEN] {
            self.struck_last_year[metal].fill(0);
        }
        self.minted_last_year.fill(0);
    }

    /// No negative figure but the gain, no metal figure above `METAL_LIMIT` fine units, no path
    /// above `COIN_LIMIT`, and
    /// start + bought + melted − sold − struck == bullion + offered + carry (Y4).
    fn valid_amounts(&self) -> bool {
        let metal_ok = [SOLITH, ARGEN].iter().all(|&m| {
            let within = |columns: &[&Vec<i64>], limit: i64| {
                let mut values = columns.iter().flat_map(|col| col.iter());
                values.all(|v| (0..=limit).contains(v))
            };
            let units = [
                &self.start[m],
                &self.bullion[m],
                &self.struck[m],
                &self.struck_last_year[m],
                &self.sold[m],
                &self.offered[m],
            ];
            within(&units, METAL_LIMIT)
                && within(&[&self.bought[m], &self.melted[m]], METAL_LIMIT * 1000)
                && within(&[&self.carry[m]], 999)
                && within(&[&self.cost[m]], i64::MAX)
                && (0..self.nation_count()).all(|n| {
                    let left = self.start[m][n] - self.sold[m][n] - self.struck[m][n];
                    let entered = self.bought[m][n] + self.melted[m][n];
                    let whole = self.bullion[m][n] + self.offered[m][n];
                    left * 1000 + entered == whole * 1000 + self.carry[m][n]
                })
        });
        let coins = [
            &self.minted_last_year,
            &self.spent_on_metal,
            &self.sale_proceeds,
            &self.path_target,
            &self.ledger_coins,
        ];
        metal_ok
            && coins.iter().all(|col| col.iter().all(|&v| v >= 0))
            && self.path_target.iter().all(|&v| v <= COIN_LIMIT)
    }

    fn valid_ledger(&self) -> bool {
        let continents = self.path_target.len() as i32;
        let nations = self.nation_count() as i32;
        let keys: Vec<_> = (0..self.ledger_coins.len())
            .map(|i| {
                (
                    self.ledger_continent[i],
                    self.ledger_issuer[i],
                    self.ledger_fineness[i],
                )
            })
            .collect();
        keys.windows(2).all(|w| w[0] < w[1])
            && keys.iter().all(|&(c, i, fineness)| {
                (0..continents).contains(&c) && (NO_ISSUER..nations).contains(&i) && fineness > 0
            })
    }
}

/// The nations of a continent, in index order.
pub(crate) fn nations_of(nation_continent: &[i32], continent: usize) -> Vec<usize> {
    (0..nation_continent.len())
        .filter(|&n| nation_continent[n] == continent as i32)
        .collect()
}

/// Called from agent setup right after `seed_money`: sets path_target[c] = coin_supply[c] and gives
/// every nation its start bullion (M2). No random stream is used.
pub fn set_up_coinage(world: &mut WorldState, config: &SimulationConfig, _seed: u64) {
    let purses = world.get::<PurseState>();
    let nation_continent: Vec<i32> = (0..purses.nation_count)
        .map(|n| purses.continent_of(n))
        .collect();
    let supply = world.get::<CurrencyState>().coin_supply.clone();
    assert!(
        supply.iter().all(|&coins| coins <= COIN_LIMIT),
        "a start supply over COIN_LIMIT"
    );
    let rules = CoinageRules::of(config);
    world
        .get_mut::<Coinage>()
        .set_up(&supply, &nation_continent, &rules);
}

impl Component for Coinage {
    fn key(&self) -> &'static str {
        "economy.coinage"
    }

    /// 3, or 4 (Plan 4c) when a row holds hoarded coins: only then is the column written.
    fn version(&self) -> i32 {
        if self.ledger_hoarded.iter().any(|&coins| coins != 0) {
            4
        } else {
            3
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for metal in [SOLITH, ARGEN] {
            write_i64s(w, &self.start[metal]);
            write_i64s(w, &self.bullion[metal]);
            write_i64s(w, &self.carry[metal]);
            write_i64s(w, &self.bought[metal]);
            write_i64s(w, &self.melted[metal]);
            write_i64s(w, &self.struck[metal]);
            write_i64s(w, &self.struck_last_year[metal]);
            write_i64s(w, &self.sold[metal]);
            write_i64s(w, &self.offered[metal]);
            write_i64s(w, &self.cost[metal]);
        }
        write_i64s(w, &self.minted_last_year);
        write_i64s(w, &self.spent_on_metal);
        write_i64s(w, &self.mint_gain);
        write_i64s(w, &self.sale_proceeds);
        write_i64s(w, &self.path_target);
        let _ = w.write_i32(self.ledger_coins.len() as i32);
        for i in 0..self.ledger_coins.len() {
            let _ = w.write_i32(self.ledger_continent[i]);
            let _ = w.write_i32(self.ledger_issuer[i]);
            let _ = w.write_i32(self.ledger_fineness[i]);
            let _ = w.write_i64(self.ledger_coins[i]);
        }
        if self.version() == 4 {
            write_i64s(w, &self.ledger_hoarded);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !(3..=4).contains(&version) {
            return Err(IoError::InvalidLength);
        }
        for metal in [SOLITH, ARGEN] {
            read_i64s(r, &mut self.start[metal])?;
            read_i64s(r, &mut self.bullion[metal])?;
            read_i64s(r, &mut self.carry[metal])?;
            read_i64s(r, &mut self.bought[metal])?;
            read_i64s(r, &mut self.melted[metal])?;
            read_i64s(r, &mut self.struck[metal])?;
            read_i64s(r, &mut self.struck_last_year[metal])?;
            read_i64s(r, &mut self.sold[metal])?;
            read_i64s(r, &mut self.offered[metal])?;
            read_i64s(r, &mut self.cost[metal])?;
        }
        read_i64s(r, &mut self.minted_last_year)?;
        read_i64s(r, &mut self.spent_on_metal)?;
        read_i64s(r, &mut self.mint_gain)?;
        read_i64s(r, &mut self.sale_proceeds)?;
        read_i64s(r, &mut self.path_target)?;
        let count = r.read_i32()?;
        if count < 0 || count as usize > r.remaining() / 20 {
            return Err(IoError::InvalidLength);
        }
        self.ledger_continent.clear();
        self.ledger_issuer.clear();
        self.ledger_fineness.clear();
        self.ledger_coins.clear();
        for _ in 0..count {
            self.ledger_continent.push(r.read_i32()?);
            self.ledger_issuer.push(r.read_i32()?);
            self.ledger_fineness.push(r.read_i32()?);
            self.ledger_coins.push(r.read_i64()?);
        }
        self.ledger_hoarded = vec![0; self.ledger_coins.len()];
        if version == 4 {
            read_i64s(r, &mut self.ledger_hoarded)?;
            // Version 4 is written only while a hoarded coin exists.
            if self.ledger_hoarded.iter().all(|&coins| coins == 0) {
                return Err(IoError::InvalidLength);
            }
        }
        let hoards_fit = (0..self.ledger_coins.len())
            .all(|i| (0..=self.ledger_coins[i]).contains(&self.ledger_hoarded[i]));
        if !hoards_fit || !self.valid_ledger() || !self.valid_amounts() {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}
