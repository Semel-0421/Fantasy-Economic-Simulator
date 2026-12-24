//! Coins kept out of circulation (Plan 4c, spec H1 to H6; sections `economy.household_hoards` and
//! `economy.player_hoards`, version 1). A hoard is an account of its own: its coins are conserved
//! and are no money. The coin ledger counts the hoarded coins of every row (H1a), and the
//! holdings here say whose they are.
use super::coinage::{coin_value, Coinage};
use super::credibility::Credibility;
use super::credibility_math::premium;
use super::{read_i32s, read_i64s, write_i32s, write_i64s, HouseholdCash};
use crate::agents::columns::read_list;
use crate::agents::PurseState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::error::SimError;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// The ledger row of a coin on its continent: `(issuer, fineness)`.
pub type Row = (i32, i32);

/// Who keeps how many coins of which ledger row, sorted by (holder, issuer, fineness).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holdings {
    pub holder: Vec<i32>,
    pub issuer: Vec<i32>,
    pub fineness: Vec<i32>,
    pub pieces: Vec<i64>,
    /// Per holder: the balance of its hoard account, moved by the journal alone.
    pub balance: Vec<i64>,
}

impl Holdings {
    fn new(holders: usize) -> Self {
        Self {
            balance: vec![0; holders],
            ..Self::default()
        }
    }

    fn key(&self, i: usize) -> (i32, i32, i32) {
        (self.holder[i], self.issuer[i], self.fineness[i])
    }

    /// The row of `key`, or where it would stand.
    fn find(&self, key: (i32, i32, i32)) -> Result<usize, usize> {
        let start = self.holder.partition_point(|&h| h < key.0);
        let rows = start..self.holder.partition_point(|&h| h <= key.0);
        let at = rows.clone().find(|&i| self.key(i) >= key);
        let at = at.unwrap_or(rows.end);
        if at < rows.end && self.key(at) == key {
            Ok(at)
        } else {
            Err(at)
        }
    }

    /// The coins of `row` that `holder` keeps.
    pub fn held(&self, holder: i32, (issuer, fineness): Row) -> i64 {
        self.find((holder, issuer, fineness))
            .map_or(0, |i| self.pieces[i])
    }

    /// (row, coins) of `holder`.
    pub fn rows_of(&self, holder: i32) -> impl Iterator<Item = (Row, i64)> + '_ {
        let start = self.holder.partition_point(|&h| h < holder);
        let end = self.holder.partition_point(|&h| h <= holder);
        (start..end).map(|i| ((self.issuer[i], self.fineness[i]), self.pieces[i]))
    }

    /// Adds to the holder's row or takes from it; a row without coins leaves.
    fn book(&mut self, holder: i32, (issuer, fineness): Row, coins: i64) {
        let at = match self.find((holder, issuer, fineness)) {
            Ok(at) => at,
            Err(_) if coins == 0 => return,
            Err(at) => {
                self.holder.insert(at, holder);
                self.issuer.insert(at, issuer);
                self.fineness.insert(at, fineness);
                self.pieces.insert(at, 0);
                at
            }
        };
        self.pieces[at] += coins;
        assert!(self.pieces[at] >= 0, "a hoard gives no more than it holds");
        if self.pieces[at] == 0 {
            self.holder.remove(at);
            self.issuer.remove(at);
            self.fineness.remove(at);
            self.pieces.remove(at);
        }
    }

    /// Up to `coins` of the row become coins of fineness `to`, for the holders `of` names in their
    /// order; returns the coins left over.
    fn recoin(&mut self, row: Row, to: i32, coins: i64, of: impl Fn(i32) -> bool) -> i64 {
        let holders: Vec<(i32, i64)> = (0..self.pieces.len())
            .filter(|&i| (self.issuer[i], self.fineness[i]) == row && of(self.holder[i]))
            .map(|i| (self.holder[i], self.pieces[i]))
            .collect();
        let mut left = coins;
        for (holder, held) in holders {
            let part = held.min(left);
            self.book(holder, row, -part);
            self.book(holder, (row.0, to), part);
            left -= part;
        }
        left
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_i32s(w, &self.holder);
        write_i32s(w, &self.issuer);
        write_i32s(w, &self.fineness);
        write_i64s(w, &self.pieces);
        write_i64s(w, &self.balance);
    }

    fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        read_list(r, &mut self.holder)?;
        read_list(r, &mut self.issuer)?;
        read_list(r, &mut self.fineness)?;
        read_list(r, &mut self.pieces)?;
        read_i64s(r, &mut self.balance)?;
        if self.valid() {
            Ok(())
        } else {
            Err(IoError::InvalidLength)
        }
    }

    /// Whole, sorted rows of coins, that sum to the balance of each holder's account.
    fn valid(&self) -> bool {
        let n = self.pieces.len();
        if [self.holder.len(), self.issuer.len(), self.fineness.len()] != [n; 3] {
            return false;
        }
        let mut left: Vec<i128> = self.balance.iter().map(|&b| i128::from(b)).collect();
        for i in 0..n {
            let Some(left) = usize::try_from(self.holder[i])
                .ok()
                .and_then(|h| left.get_mut(h))
            else {
                return false;
            };
            if self.pieces[i] <= 0 || (i > 0 && self.key(i - 1) >= self.key(i)) {
                return false;
            }
            *left -= i128::from(self.pieces[i]);
        }
        left.iter().all(|&coins| coins == 0)
    }
}

/// The hoards of each node's households.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HouseholdHoards {
    /// By node.
    pub hoards: Holdings,
    /// Per continent: the weeks in which its households still empty their hoards (H4), 0 when they
    /// have done so.
    pub release_weeks: Vec<i32>,
}

impl HouseholdHoards {
    pub fn new(nodes: usize, continents: usize) -> Self {
        Self {
            hoards: Holdings::new(nodes),
            release_weeks: vec![0; continents],
        }
    }
}

impl Component for HouseholdHoards {
    fn key(&self) -> &'static str {
        "economy.household_hoards"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.hoards.write(w);
        write_i32s(w, &self.release_weeks);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 1 {
            return Err(IoError::InvalidLength);
        }
        self.hoards.read(r)?;
        read_i32s(r, &mut self.release_weeks)?;
        if self.release_weeks.iter().any(|&weeks| weeks < 0) {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

/// The player's hoards, and what each trade bank sold out of its capital this week (H5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerHoards {
    /// By continent.
    pub hoards: Holdings,
    /// The turn `sold` belongs to.
    pub sold_turn: i32,
    /// Per nation: the hoard coins its trade bank sold in that turn.
    pub sold: Vec<i64>,
}

impl PlayerHoards {
    pub fn new(continents: usize, nations: usize) -> Self {
        Self {
            hoards: Holdings::new(continents),
            sold_turn: 0,
            sold: vec![0; nations],
        }
    }

    pub fn sold_in(&self, turn: i32, nation: i32) -> i64 {
        if self.sold_turn == turn {
            self.sold[nation as usize]
        } else {
            0
        }
    }

    pub fn count_sale(&mut self, turn: i32, nation: i32, coins: i64) {
        if self.sold_turn != turn {
            self.sold.fill(0);
            self.sold_turn = turn;
        }
        self.sold[nation as usize] += coins;
    }
}

impl Component for PlayerHoards {
    fn key(&self) -> &'static str {
        "economy.player_hoards"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        self.hoards.write(w);
        let _ = w.write_i32(self.sold_turn);
        write_i64s(w, &self.sold);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 1 {
            return Err(IoError::InvalidLength);
        }
        self.hoards.read(r)?;
        self.sold_turn = r.read_i32()?;
        read_i64s(r, &mut self.sold)?;
        if self.sold_turn < 0 || self.sold.iter().any(|&coins| coins < 0) {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

/// The coins the households of `node` keep before they save or buy securities.
fn keep_level(world: &WorldState, config: &SimulationConfig, node: i32) -> i64 {
    let desired = world.get::<HouseholdCash>().desired[node as usize];
    i64::from(config.bond_keep_weeks) * desired
}

/// H2: what the households of `node` hold over their keep level; nothing at a node whose households
/// keep their money at another one.
pub fn idle_money(world: &WorldState, config: &SimulationConfig, node: i32) -> i64 {
    let cash = world.get::<HouseholdCash>().cash[node as usize];
    (cash - keep_level(world, config, node)).max(0)
}

/// The holdings behind a hoard account, and the holder's index in them.
fn holdings_mut(world: &mut WorldState, hoard: Account) -> (&mut Holdings, i32) {
    match hoard {
        Account::HouseholdHoard(node) => (&mut world.get_mut::<HouseholdHoards>().hoards, node),
        Account::PlayerHoard(c) => (&mut world.get_mut::<PlayerHoards>().hoards, c),
        _ => unreachable!("only a hoard account keeps coins by row"),
    }
}

/// Moves coins of the row from an account into the hoard account `to`, as far as the payer and the
/// row's circulating coins go; returns what moved.
pub fn hoard_in(
    world: &mut WorldState,
    from: Account,
    to: Account,
    continent: i32,
    row: Row,
    coins: i64,
) -> i64 {
    let to = to.canonical(world);
    let free = world.get::<Coinage>().circulating_of(continent, row);
    let moved = transfer(world, from, to, coins.min(free), TransferKind::Transfer);
    world.get_mut::<Coinage>().hoard(continent, row, moved);
    let (holdings, holder) = holdings_mut(world, to);
    holdings.book(holder, row, moved);
    moved
}

/// Moves coins of the row out of the hoard account `from`, as far as it holds them.
pub fn hoard_out(
    world: &mut WorldState,
    from: Account,
    to: Account,
    continent: i32,
    row: Row,
    coins: i64,
) -> i64 {
    let from = from.canonical(world);
    let (holdings, holder) = holdings_mut(world, from);
    let held = holdings.held(holder, row);
    let moved = transfer(world, from, to, coins.min(held), TransferKind::Transfer);
    let (holdings, holder) = holdings_mut(world, from);
    holdings.book(holder, row, -moved);
    world.get_mut::<Coinage>().hoard(continent, row, -moved);
    moved
}

/// The households of one node and the ledger rows of their continent, highest value first.
struct Home<'a> {
    node: i32,
    continent: i32,
    rows: &'a [Row],
}

impl Home<'_> {
    /// H3: the best rows go into the hoard first.
    fn put_by(&self, world: &mut WorldState, coins: i64) {
        let (purse, hoard) = self.accounts();
        let mut left = coins;
        for &row in self.rows {
            left -= hoard_in(world, purse, hoard, self.continent, row, left);
        }
        self.count_saved(world, coins - left);
    }

    /// H4: the worst rows leave the hoard first.
    fn take_back(&self, world: &mut WorldState, coins: i64) {
        let (purse, hoard) = self.accounts();
        let mut left = coins.min(hoard.spendable(world).unwrap_or(0));
        let wanted = left;
        for &row in self.rows.iter().rev() {
            left -= hoard_out(world, hoard, purse, self.continent, row, left);
        }
        self.count_saved(world, left - wanted);
    }

    fn accounts(&self) -> (Account, Account) {
        (
            Account::Households(self.node),
            Account::HouseholdHoard(self.node),
        )
    }

    /// A hoard is a saving: it changes nobody's income of the year.
    fn count_saved(&self, world: &mut WorldState, coins: i64) {
        world.get_mut::<HouseholdCash>().saved_year[self.node as usize] += coins;
    }
}

/// The rows of a continent's ledger, highest value first and in the ledger's order on a tie.
fn rows_by_value(world: &WorldState, standard: i32, continent: i32) -> Vec<Row> {
    let cred = world.get::<Credibility>();
    let mut rows: Vec<Row> = world
        .get::<Coinage>()
        .rows(continent)
        .map(|(issuer, fineness, _)| (issuer, fineness))
        .collect();
    rows.sort_by_key(|&(issuer, fineness)| {
        std::cmp::Reverse(coin_value(cred, issuer, fineness, standard))
    });
    rows
}

/// H2 to H4, once a week before the households place their idle money: where quality is under 1.0
/// they put a part of it by, short households take coins back, and where quality is 1.0 again the
/// hoards empty in equal weekly parts.
pub fn household_hoarding(world: &mut WorldState, config: &SimulationConfig) {
    if world.try_get::<HouseholdHoards>().is_none() || world.try_get::<Credibility>().is_none() {
        return;
    }
    let quality = world.get::<Credibility>().quality.clone();
    let standard = config.currency_standard_fineness_permille;
    let rows: Vec<Vec<Row>> = (0..quality.len())
        .map(|c| rows_by_value(world, standard, c as i32))
        .collect();
    for node in 0..world.get::<HouseholdCash>().cash.len() as i32 {
        if world.household_account_node(node) != node {
            continue;
        }
        let purses = world.get::<PurseState>();
        let continent = purses.continent_of(purses.node_float[node as usize] as usize);
        let home = Home {
            node,
            continent,
            rows: &rows[continent as usize],
        };
        let short =
            keep_level(world, config, node) - world.get::<HouseholdCash>().cash[node as usize];
        if short > 0 {
            home.take_back(world, short);
        }
        let quality = quality[continent as usize];
        if quality < 1000 {
            let part = i128::from(idle_money(world, config, node))
                * i128::from(1000 - quality)
                * i128::from(config.hoard.household_permille)
                / 1_000_000;
            home.put_by(world, part as i64);
            continue;
        }
        let hoards = world.get::<HouseholdHoards>();
        let weeks = hoards.release_weeks[continent as usize];
        if weeks > 0 {
            let part = hoards.hoards.balance[node as usize] / i64::from(weeks);
            home.take_back(world, part);
        }
    }
    let hoards = world.get_mut::<HouseholdHoards>();
    for (weeks, quality) in hoards.release_weeks.iter_mut().zip(quality) {
        *weeks = if quality < 1000 {
            config.hoard.release_years * WEEKS_PER_YEAR
        } else {
            (*weeks - 1).max(0)
        };
    }
}

/// H7: `coins` of the hoarded coins of a row become coins of fineness `to`, the households' first.
pub(crate) fn recoin_hoards(world: &mut WorldState, continent: i32, row: Row, to: i32, coins: i64) {
    let purses = world.get::<PurseState>();
    let of: Vec<bool> = (purses.node_float.iter())
        .map(|&float| purses.continent_of(float as usize) == continent)
        .collect();
    let homes = &mut world.get_mut::<HouseholdHoards>().hoards;
    let left = homes.recoin(row, to, coins, |node| of[node as usize]);
    let player = &mut world.get_mut::<PlayerHoards>().hoards;
    let left = player.recoin(row, to, left, |c| c == continent);
    assert_eq!(left, 0, "the ledger's hoarded coins have holders");
}

/// H5: the part of a coin's face the money changer asks for its metal this year, permille.
pub fn row_premium(world: &WorldState, config: &SimulationConfig, continent: i32, row: Row) -> i64 {
    let cred = world.get::<Credibility>();
    let standard = config.currency_standard_fineness_permille;
    let value = coin_value(cred, row.0, row.1, standard);
    premium(value, cred.quality[continent as usize])
}

/// On load, H1a: every ledger row's hoarded coins are the ones the holders keep of it.
pub(crate) fn validate(ctx: &SimContext) -> Result<(), SimError> {
    let world = &ctx.world;
    let (Some(homes), Some(player)) = (
        world.try_get::<HouseholdHoards>(),
        world.try_get::<PlayerHoards>(),
    ) else {
        return Ok(());
    };
    let account = |&node: &i32| world.household_account_node(node) == node;
    if !homes.hoards.holder.iter().all(account) {
        return Err(SimError::Invalid(
            "A household hoard is not at a household account.".into(),
        ));
    }
    let nodes = ctx.services.get::<NodeTable>();
    let mut kept: BTreeMap<(i32, Row), i128> = BTreeMap::new();
    let mut count = |holdings: &Holdings, continent_of: &dyn Fn(i32) -> i32| {
        for i in 0..holdings.pieces.len() {
            let (holder, issuer, fineness) = holdings.key(i);
            let row = kept.entry((continent_of(holder), (issuer, fineness)));
            *row.or_default() += i128::from(holdings.pieces[i]);
        }
    };
    count(&homes.hoards, &|node| nodes.continent[node as usize]);
    count(&player.hoards, &|continent| continent);
    let coinage = world.get::<Coinage>();
    let continents = coinage.path_target.len() as i32;
    let ledger: BTreeMap<_, _> = (0..continents)
        .flat_map(|c| {
            coinage
                .hoarded(c)
                .map(move |(row, coins)| ((c, row), coins))
        })
        .collect();
    if kept != ledger {
        return Err(SimError::Invalid(
            "The hoards do not hold the coins the ledger counts as hoarded.".into(),
        ));
    }
    Ok(())
}
