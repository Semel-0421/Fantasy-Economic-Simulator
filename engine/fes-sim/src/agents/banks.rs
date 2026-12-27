//! State banks and the player's loans and auctions (C# `BankTables.cs`; sections `agents.banks`,
//! `agents.margin`, `agents.loans`, `agents.auctions`). Turn-0 state; `BankSystem` comes later.
use super::columns::{native_table, read_col, read_list, write_col};
use super::private_banks::lender::LenderId;
use crate::economy::CurrencyState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::SimulationConfig;

/// Money held by the state banks (C# `BankState`, section `agents.banks`): versions 4, 5 and 6
/// are the old 1 (columns), 2 (seized ships) and 3 (coins in custody) without the distributed
/// supply (Plan 4b); version 7 adds the groups' custody claims (Plan 4c, spec 5.1b E2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankState {
    pub seized_ships: Vec<SeizedShip>,
    /// Per nation index: the state's own coins, which alone it may spend and lend.
    pub reserve: Vec<i64>,
    /// Per nation index: the player's deposit.
    pub player_deposit: Vec<i64>,
    /// Per nation index: the coins the bank keeps for its depositors; always what they may claim.
    pub national_custody: Vec<i64>,
    /// Per continent: coins the international bank holds.
    pub international_reserve: Vec<i64>,
    /// Per group index: the group's custody claim (5.1b E2) and the nation it is held at, −1 with
    /// none. They follow the group table's length (`sync_claims`); a save with no claim leaves them
    /// out and the load fills them at the group table's length (`WorldState::read_sections`).
    pub group_custody: Vec<i64>,
    pub group_custody_nation: Vec<i32>,
    /// Per nation index, not saved: the state is behind on its bonds and spends nothing
    /// (package C1b, A6). Written by the debt service step, and by its hooks at build and load.
    pub debt_hold: Vec<bool>,
}

/// Bank custody of a ship, with its original title and any live debt kept separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeizedShip {
    /// The `LenderId` of the bank that holds it.
    pub lender: i32,
    pub dock: i32,
    pub bought_continent: i32,
    pub attached: bool,
}

pub(crate) fn retire_player_loan(world: &mut WorldState, row: usize) {
    let loans = world.get_mut::<LoanTable>();
    let lender = loans.lender[row];
    loans.remove_row_swap_back(row);
    for ship in &mut world.get_mut::<BankState>().seized_ships {
        if ship.lender == lender {
            ship.attached = false;
        }
    }
    let auctions = world.get_mut::<AuctionTable>();
    for a in 0..auctions.count() {
        if auctions.lender[a] == lender && auctions.for_player_loan[a] == 1 {
            auctions.for_player_loan[a] = 2;
        }
    }
}

impl LoanTable {
    /// A new loan of the lender's own money, no instalment due yet.
    pub fn add(&mut self, lender: i32, balance: i64, weekly: i64) {
        self.lender.push(lender);
        self.balance.push(balance);
        self.capital_part.push(balance);
        self.interest.push(0);
        self.weekly_payment.push(weekly);
        self.due.push(0);
        self.overdue_weeks.push(0);
        self.rate.push(Fx::ZERO);
    }
}

/// Changes the player's claim alone; the caller moves the same coins in or out of custody.
pub(crate) fn change_deposit(world: &mut WorldState, nation: i32, delta: i64) {
    world.get_mut::<BankState>().player_deposit[nation as usize] += delta;
    crate::stats::bond_evidence::record_deposit(world, nation, delta);
}

/// The one invariant of the claim columns (Plan 4c 5.1b): both have exactly the group table's
/// length, so every state the game can save loads. Kept here after the opening assignment, at each
/// turn's opening and end, after each system and event dispatch, and after a section is restored,
/// whatever the order of the sections. Writes nothing while the columns already fit.
pub(crate) fn sync_group_claims(world: &mut WorldState) {
    if claims_fit(world) {
        return;
    }
    let Some(groups) = world.try_get::<super::GroupTable>().map(|g| g.count()) else {
        return;
    };
    if let Some(bank) = world.try_get_mut::<BankState>() {
        bank.fit_claims(groups);
    }
}

/// Whether the invariant of `sync_group_claims` holds; true in a world without banks or groups.
pub(crate) fn claims_fit(world: &WorldState) -> bool {
    match (
        world.try_get::<super::GroupTable>(),
        world.try_get::<BankState>(),
    ) {
        (Some(groups), Some(bank)) => {
            bank.group_custody.len() == groups.count()
                && bank.group_custody_nation.len() == groups.count()
        }
        _ => true,
    }
}

/// Changes group `group`'s custody claim at `nation` alone, posted to the deposit evidence like the
/// player's deposit (5.1b); the caller moves the same coins in or out of custody.
pub(crate) fn change_group_claim(world: &mut WorldState, group: usize, nation: i32, delta: i64) {
    world
        .get_mut::<BankState>()
        .change_claim(group, nation, delta);
    crate::stats::bond_evidence::record_deposit(world, nation, delta);
}

/// Pays `payer`'s coins into the player's deposit at `nation`; returns what was paid.
pub(crate) fn pay_into_deposit(
    world: &mut WorldState,
    nation: i32,
    payer: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let paid = transfer(world, payer, Account::NationalCustody(nation), amount, kind);
    change_deposit(world, nation, paid);
    paid
}

/// Pays `payee` out of the player's deposit at `nation`; returns what was paid.
pub(crate) fn pay_from_deposit(
    world: &mut WorldState,
    nation: i32,
    payee: Account,
    amount: i64,
    kind: TransferKind,
) -> i64 {
    let amount = amount.min(world.get::<BankState>().player_deposit[nation as usize]);
    let paid = transfer(world, Account::NationalCustody(nation), payee, amount, kind);
    change_deposit(world, nation, -paid);
    paid
}

impl BankState {
    pub fn new(nation_count: usize, continent_count: usize) -> Self {
        Self {
            seized_ships: Vec::new(),
            reserve: vec![0; nation_count],
            player_deposit: vec![0; nation_count],
            national_custody: vec![0; nation_count],
            international_reserve: vec![0; continent_count],
            group_custody: Vec::new(),
            group_custody_nation: Vec::new(),
            debt_hold: vec![false; nation_count],
        }
    }

    /// Whether the nation's spending is held while it is behind on its bonds.
    pub fn held(&self, nation: usize) -> bool {
        self.debt_hold.get(nation).copied().unwrap_or(false)
    }

    /// Grows the claim columns to the group table's length; a new group holds no claim.
    pub fn sync_claims(&mut self, groups: usize) {
        if self.group_custody.len() < groups {
            self.group_custody.resize(groups, 0);
            self.group_custody_nation.resize(groups, -1);
        }
    }

    /// Brings the claim columns to exactly the group table's length: a new group holds no claim,
    /// and a row past the table goes only while it holds none (a claim is never dropped; the
    /// custody check refuses such a state instead).
    pub fn fit_claims(&mut self, groups: usize) {
        self.sync_claims(groups);
        while self.group_custody.len() > groups
            && self.group_custody.last() == Some(&0)
            && self.group_custody_nation.last() == Some(&-1)
        {
            self.group_custody.pop();
            self.group_custody_nation.pop();
        }
    }

    /// The group claims held at `nation`; `None` when their sum does not fit (a corrupt save).
    pub fn claims_at(&self, nation: usize) -> Option<i64> {
        self.group_custody
            .iter()
            .zip(&self.group_custody_nation)
            .filter(|&(_, &at)| at == nation as i32)
            .try_fold(0i64, |sum, (&coins, _)| sum.checked_add(coins))
    }

    /// Changes a group's claim alone; `change_group_claim` is the way in from the world.
    fn change_claim(&mut self, group: usize, nation: i32, delta: i64) {
        self.sync_claims(group + 1);
        self.group_custody[group] += delta;
        self.group_custody_nation[group] = if self.group_custody[group] > 0 {
            nation
        } else {
            -1
        };
    }

    /// Whether the claim columns are whole: not negative, a claim above 0 held at a nation and a
    /// claim of 0 at −1, and the length of the group table (the load fills columns not saved).
    fn claims_are_sound(&self, groups: usize) -> bool {
        let nations = self.reserve.len() as i32;
        self.group_custody.len() == groups
            && self.group_custody_nation.len() == groups
            && self
                .group_custody
                .iter()
                .zip(&self.group_custody_nation)
                .all(|(&coins, &at)| {
                    (coins > 0 && (0..nations).contains(&at)) || (coins == 0 && at == -1)
                })
    }

    /// C# `BankSystem.SetUpReserves`: each continent's initial share of the coin supply goes to its
    /// nations' banks, the remainder to the international bank.
    pub fn set_up_reserves(
        &mut self,
        banks: &NodeBanks,
        nodes: &NodeTable,
        currency: &CurrencyState,
        initial_share: Fx,
    ) {
        for c in 0..currency.continent_count() {
            let amount = initial_share.mul_int(currency.coin_supply[c]);
            self.distribute(banks, nodes, c as i32, amount);
        }
    }

    pub(crate) fn distribute(
        &mut self,
        banks: &NodeBanks,
        nodes: &NodeTable,
        continent: i32,
        amount: i64,
    ) {
        let members: Vec<usize> = (0..banks.nation_count(nodes))
            .filter(|&n| nodes.continent[banks.nation_node(nodes, n) as usize] == continent)
            .map(|n| n as usize)
            .collect();
        let c = continent as usize;
        if members.is_empty() {
            self.international_reserve[c] += amount;
            return;
        }
        let share = amount / members.len() as i64;
        for n in &members {
            self.reserve[*n] += share;
        }
        self.international_reserve[c] += amount - share * members.len() as i64;
    }

    pub(crate) fn validate_custody(&self, ctx: &crate::SimContext) -> Result<(), crate::SimError> {
        let ports = ctx.services.get::<crate::world::NodePorts>();
        if self.reserve.iter().any(|&coins| coins < 0) {
            return Err(crate::SimError::Invalid(
                "A national wallet holds less than nothing.".into(),
            ));
        }
        let negative = self.national_custody.iter().any(|&coins| coins < 0)
            || self.player_deposit.iter().any(|&coins| coins < 0);
        let groups = ctx.world.get::<super::GroupTable>().count();
        let held = (0..self.national_custody.len()).all(|n| {
            let owed = self
                .claims_at(n)
                .and_then(|c| c.checked_add(self.player_deposit[n]));
            owed == Some(self.national_custody[n])
        });
        if negative || !held || !self.claims_are_sound(groups) {
            return Err(crate::SimError::Invalid(
                "The coins in national custody are not the deposits and the group claims.".into(),
            ));
        }
        let loans = ctx.world.get::<LoanTable>();
        for ship in &self.seized_ships {
            if (ship.dock >= 0 && ports.is_port.get(ship.dock as usize) != Some(&true))
                || LenderId(ship.lender).nation(&ctx.world) < 0
                || (ship.attached && !loans.lender.contains(&ship.lender))
            {
                return Err(crate::SimError::Invalid(
                    "Invalid dock or loan for a ship in bank custody.".into(),
                ));
            }
        }
        Ok(())
    }

    /// What the state may spend or lend: its own coins, and nothing while it is held.
    pub fn spendable(&self, nation: usize) -> i64 {
        if self.held(nation) {
            0
        } else {
            self.reserve[nation].max(0)
        }
    }
}

impl Component for BankState {
    fn key(&self) -> &'static str {
        "agents.banks"
    }

    fn version(&self) -> i32 {
        if self.group_custody.iter().any(|&coins| coins != 0) {
            7
        } else if self.national_custody.iter().any(|&coins| coins != 0) {
            6
        } else if self.seized_ships.is_empty() {
            4
        } else {
            5
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.reserve);
        write_col(w, &self.player_deposit);
        write_col(w, &self.international_reserve);
        let version = self.version();
        if version >= 6 {
            write_col(w, &self.national_custody);
        }
        if version > 4 {
            let _ = w.write_i32(self.seized_ships.len() as i32);
            for ship in &self.seized_ships {
                let _ = w.write_i32(ship.lender);
                let _ = w.write_i32(ship.dock);
                let _ = w.write_i32(ship.bought_continent);
                let _ = w.write_bool(ship.attached);
            }
        }
        if version == 7 {
            write_col(w, &self.group_custody);
            write_col(w, &self.group_custody_nation);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.reserve)?;
        read_col(r, &mut self.player_deposit)?;
        read_col(r, &mut self.international_reserve)?;
        self.seized_ships.clear();
        self.national_custody.fill(0);
        self.group_custody.clear();
        self.group_custody_nation.clear();
        match version {
            4 => return Ok(()),
            5 => (),
            6 | 7 => read_col(r, &mut self.national_custody)?,
            _ => return Err(IoError::InvalidLength),
        }
        let count = r.read_i32()?;
        if count < 0 || count as usize > r.remaining() / 13 {
            return Err(IoError::InvalidLength);
        }
        for _ in 0..count {
            let lender = r.read_i32()?;
            let dock = r.read_i32()?;
            let bought_continent = r.read_i32()?;
            let attached = match r.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(IoError::InvalidLength),
            };
            let ship = SeizedShip {
                lender,
                dock,
                bought_continent,
                attached,
            };
            if ship.lender >= self.reserve.len() as i32
                || ship.dock < -1
                || ship.bought_continent as usize >= self.international_reserve.len()
            {
                return Err(IoError::InvalidLength);
            }
            self.seized_ships.push(ship);
        }
        if version == 7 {
            read_list(r, &mut self.group_custody)?;
            read_list(r, &mut self.group_custody_nation)?;
            // Version 7 is written only while a claim exists.
            if self.group_custody.len() != self.group_custody_nation.len()
                || self.group_custody.iter().all(|&coins| coins == 0)
            {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(())
    }
}

/// DEC-130: the turn the bank called for margin on the player's loans, or -1
/// (C# `MarginState`, section `agents.margin`, version 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarginState {
    pub called_turn: i32,
}

impl Default for MarginState {
    fn default() -> Self {
        Self { called_turn: -1 }
    }
}

impl Component for MarginState {
    fn key(&self) -> &'static str {
        "agents.margin"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.called_turn);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        self.called_turn = r.read_i32()?;
        Ok(())
    }
}

native_table! {
    /// The player's loans, at most one per lender (C# `LoanTable`, `agents.loans`). Version 3:
    /// `rate`, the lender's yearly rate of the day the loan was made, 0 for one lent free.
    LoanTable, "agents.loans", 3,
    {
        /// A `LenderId`.
        lender: i32,
        /// Everything still owed, interest included.
        balance: i64,
        /// The part of the balance lent from the lender's own money.
        capital_part: i64,
        /// The interest in the balance.
        interest: i64,
        weekly_payment: i64,
        /// Owed now: this week's instalment plus arrears.
        due: i64,
        /// Consecutive weeks that ended with something still due.
        overdue_weeks: i32,
    }
    since 3 { rate: Fx = super::loans::UNKNOWN_RATE }
}

native_table! {
    /// Seized facilities up for auction (C# `AuctionTable`, `agents.auctions`, version 2).
    AuctionTable, "agents.auctions", 2,
    {
        facility: i32,
        /// The `LenderId` of the bank selling it.
        lender: i32,
        /// The auction closes at the end of this turn.
        closes_turn: i32,
        /// The first reserve; readers ask `reserve_at`.
        reserve_price: i64,
        /// The player's bid, or 0.
        player_bid: i64,
        /// 1 when the sale repays the player's loan.
        for_player_loan: u8,
    }
}

impl AuctionTable {
    /// The reserve of row `a` at `turn`: it falls every `auction_cut_weeks` past the closing turn,
    /// down to the floor.
    pub fn reserve_at(&self, a: usize, config: &SimulationConfig, turn: i32) -> i64 {
        let first = self.reserve_price[a];
        let share = |of: i64, permille: i32| (i128::from(of) * i128::from(permille) / 1000) as i64;
        let floor = share(first, config.auction_floor_permille).max(1);
        let late = turn.saturating_sub(self.closes_turn[a]).max(0);
        let mut reserve = first;
        for _ in 0..late / config.auction_cut_weeks {
            let next = share(reserve, 1000 - config.auction_cut_permille).max(floor);
            if next >= reserve {
                break;
            }
            reserve = next;
        }
        reserve
    }
}
