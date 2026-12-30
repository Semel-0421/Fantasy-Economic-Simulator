//! The income tax on the player's share income (DEC-152, DEC-107): the year's gains on shares
//! closed and the dividends received, per nation, taxed at `tax.household_permille` at the
//! year's income tax. Nothing reaches the state at a trade itself.
use super::columns::{read_list, write_col};
use super::private_banks::deposits::{free_in, player_account_in, take_claim};
use super::purses::PurseState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

/// A holding of the player's that has a cost: shares held, or shares sold short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holding {
    Facility(i32),
    Venture(i32),
    Bank(i32),
    Company(i32),
    ShortFacility(i32),
    ShortVenture(i32),
}

impl Holding {
    fn code(self) -> (u8, i32) {
        match self {
            Self::Facility(a) => (0, a),
            Self::Venture(a) => (1, a),
            Self::Bank(a) => (2, a),
            Self::ShortFacility(a) => (3, a),
            Self::ShortVenture(a) => (4, a),
            Self::Company(a) => (5, a),
        }
    }

    fn is_short(self) -> bool {
        matches!(self, Self::ShortFacility(_) | Self::ShortVenture(_))
    }
}

/// The cost of each of the player's holdings and the year's share income per nation
/// (`agents.share_income`, version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareIncome {
    pub kind: Vec<u8>,
    pub asset: Vec<i32>,
    /// What the holding cost (for a short: what its sales brought), in the share's own coin.
    pub cost: Vec<i64>,
    /// Per nation: the gains and dividends of the year so far.
    pub year_income: Vec<i64>,
}

impl ShareIncome {
    pub fn new(nations: usize) -> Self {
        Self {
            year_income: vec![0; nations],
            ..Self::default()
        }
    }

    fn find(&self, held: Holding) -> Option<usize> {
        let (kind, asset) = held.code();
        (0..self.kind.len()).find(|&r| self.kind[r] == kind && self.asset[r] == asset)
    }

    fn row(&mut self, held: Holding) -> usize {
        if let Some(r) = self.find(held) {
            return r;
        }
        let (kind, asset) = held.code();
        self.kind.push(kind);
        self.asset.push(asset);
        self.cost.push(0);
        self.kind.len() - 1
    }

    /// Adds `coins` to the cost of a holding (for a short: to the proceeds of its sale).
    pub fn opened(&mut self, held: Holding, coins: i64) {
        let r = self.row(held);
        self.cost[r] += coins;
    }

    /// Closes `part` of `whole` of a holding for `coins` and adds the gain to
    /// `year_income[nation]`: coins less the cost of that part (for a short: the proceeds of that
    /// part less coins). Returns the gain.
    pub fn closed(&mut self, held: Holding, part: i64, whole: i64, coins: i64, nation: i32) -> i64 {
        if part <= 0 || whole <= 0 {
            return 0;
        }
        let row = self.find(held);
        let share = row.map_or(0, |r| {
            (i128::from(self.cost[r]) * i128::from(part.min(whole)) / i128::from(whole)) as i64
        });
        if let Some(r) = row {
            self.cost[r] -= share;
            if part >= whole {
                self.kind.swap_remove(r);
                self.asset.swap_remove(r);
                self.cost.swap_remove(r);
            }
        }
        let gain = if held.is_short() {
            share - coins
        } else {
            coins - share
        };
        self.add_income(nation, gain);
        gain
    }

    /// Adds a dividend received (or, negative, one paid on a short) to the year's income.
    pub fn add_income(&mut self, nation: i32, coins: i64) {
        if let Some(income) = self.year_income.get_mut(nation as usize) {
            *income += coins;
        }
    }
}

/// Runs `f` on the world's share income, if it has one.
pub(crate) fn with_income(world: &mut WorldState, f: impl FnOnce(&mut ShareIncome)) {
    if let Some(income) = world.try_get_mut::<ShareIncome>() {
        f(income);
    }
}

/// `ShareIncome::closed` on the world's share income: (part, whole) of `held` for `coins`.
pub(crate) fn close(
    world: &mut WorldState,
    held: Holding,
    (part, whole): (i64, i64),
    coins: i64,
    nation: i32,
) {
    with_income(world, |s| {
        s.closed(held, part, whole, coins, nation);
    });
}

/// What `collect_share_income` would take now from `nation`.
pub fn share_income_tax(world: &WorldState, config: &SimulationConfig, nation: i32) -> i64 {
    let income = world
        .try_get::<ShareIncome>()
        .and_then(|s| s.year_income.get(nation as usize).copied())
        .unwrap_or(0);
    if income > 0 {
        config.tax_household.mul_int(income)
    } else {
        0
    }
}

/// The year's tax on the player's share income in `nation`, paid to the national bank's reserve
/// from the player's dealing account there, then from their coins of the continent, as far as
/// they go; clears `year_income[nation]`. Returns what was paid.
pub(crate) fn collect_share_income(
    world: &mut WorldState,
    config: &SimulationConfig,
    nation: i32,
) -> i64 {
    let tax = share_income_tax(world, config, nation);
    with_income(world, |s| {
        if let Some(income) = s.year_income.get_mut(nation as usize) {
            *income = 0;
        }
    });
    if tax <= 0 {
        return 0;
    }
    let state = Account::BankReserve(nation);
    let kind = TransferKind::Tax;
    let mut paid = 0;
    match player_account_in(world, nation) {
        Account::Player(_) => {}
        Account::NationalCustody(n) => {
            let free = world.get::<super::BankState>().player_deposit[n as usize].max(0);
            paid = super::banks::pay_from_deposit(world, n, state, tax.min(free), kind);
        }
        vault => {
            let taken = transfer(world, vault, state, tax.min(free_in(world, vault)), kind);
            take_claim(world, vault, taken);
            paid = taken;
        }
    }
    let continent = world.get::<PurseState>().continent_of(nation as usize);
    paid + transfer(world, Account::Player(continent), state, tax - paid, kind)
}

impl Component for ShareIncome {
    fn key(&self) -> &'static str {
        "agents.share_income"
    }

    fn version(&self) -> i32 {
        1
    }

    fn reads_version(&self, version: i32) -> bool {
        version == 1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.kind);
        write_col(w, &self.asset);
        write_col(w, &self.cost);
        write_col(w, &self.year_income);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        let nations = self.year_income.len();
        read_list(r, &mut self.kind)?;
        read_list(r, &mut self.asset)?;
        read_list(r, &mut self.cost)?;
        read_list(r, &mut self.year_income)?;
        let rows = self.kind.len();
        if self.asset.len() != rows || self.cost.len() != rows || self.year_income.len() != nations
        {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

impl Holding {
    fn is_facility_kind(kind: u8) -> bool {
        kind == Self::Facility(0).code().0 || kind == Self::ShortFacility(0).code().0
    }
}

impl ShareIncome {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self {
            kind,
            asset,
            cost: _,
            year_income: _,
        } = self;
        for (&kind, &asset) in kind.iter().zip(asset) {
            if Holding::is_facility_kind(kind) {
                crate::agents::facilities::rows::mark(used, asset);
            }
        }
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let Self {
            kind,
            asset,
            cost: _,
            year_income: _,
        } = self;
        debug_assert!(
            !kind
                .iter()
                .zip(asset.iter())
                .any(|(&kind, &asset)| { asset == f as i32 && Holding::is_facility_kind(kind) }),
            "facility still has share income basis",
        );
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let Self {
            kind,
            asset,
            cost,
            year_income: _,
        } = self;
        let rows: Vec<_> = asset
            .iter()
            .enumerate()
            .filter_map(|(row, &id)| {
                (id == f as i32 && Holding::is_facility_kind(kind[row]))
                    .then_some(("f", kind[row], cost[row]))
            })
            .collect();
        format!("{rows:?}")
    }
}

#[cfg(test)]
mod facility_reuse_tests {
    use super::{Holding, ShareIncome};

    #[test]
    fn facility_basis_blocks_even_when_its_cost_is_zero() {
        for holding in [Holding::Facility(1), Holding::ShortFacility(1)] {
            let mut income = ShareIncome::new(1);
            income.opened(holding, 0);
            income.opened(Holding::Bank(1), 100);
            income.add_income(0, 17);
            let mut used = [false; 3];
            income.referred_facilities(&mut used);
            assert_eq!(used, [false, true, false]);

            income.closed(holding, 1, 1, 0, 0);
            used.fill(false);
            income.referred_facilities(&mut used);
            assert_eq!(used, [false; 3]);
            income.clear_facility(1);
            assert_eq!(income.facility_dump(1), income.facility_dump(2));
            assert_eq!(income.cost, [100]);
            assert_eq!(income.year_income, [17]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_holding_without_a_row_adds_none() {
        for (held, gain) in [(Holding::Facility(4), 70), (Holding::ShortFacility(4), -70)] {
            for part in [3, 10] {
                let mut books = ShareIncome::new(1);
                books.opened(Holding::Bank(4), 50);
                let before = books.clone();
                assert_eq!(books.closed(held, part, 10, 70, 0), gain);
                assert_eq!(books.year_income, [gain]);
                books.year_income = vec![0];
                assert_eq!(books, before, "{held:?}, {part} of 10");
            }
        }
    }
}
