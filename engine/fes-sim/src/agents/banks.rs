//! State banks and the player's loans and auctions (C# `BankTables.cs`; sections `agents.banks`,
//! `agents.margin`, `agents.loans`, `agents.auctions`). Turn-0 state; `BankSystem` comes later.
use super::columns::{native_table, read_col, write_col};
use super::private_banks::lender::LenderId;
use crate::economy::CurrencyState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;

/// Money held by the state banks (C# `BankState`, section `agents.banks`): version 2 adds
/// seized ships, version 3 the coins in custody.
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
    /// Per continent: coin supply already handed to the banks.
    pub distributed_supply: Vec<i64>,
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
    }
}

/// Changes the player's claim alone; the caller moves the same coins in or out of custody.
pub(crate) fn change_deposit(world: &mut WorldState, nation: i32, delta: i64) {
    world.get_mut::<BankState>().player_deposit[nation as usize] += delta;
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
            distributed_supply: vec![0; continent_count],
        }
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
            self.distributed_supply[c] = currency.coin_supply[c];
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
        let negative = self.national_custody.iter().any(|&coins| coins < 0);
        if negative || self.national_custody != self.player_deposit {
            return Err(crate::SimError::Invalid(
                "The coins in national custody are not the deposits.".into(),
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

    /// What the state may spend or lend: its own coins.
    pub fn spendable(&self, nation: usize) -> i64 {
        self.reserve[nation].max(0)
    }
}

impl Component for BankState {
    fn key(&self) -> &'static str {
        "agents.banks"
    }

    fn version(&self) -> i32 {
        if self.national_custody.iter().any(|&coins| coins != 0) {
            3
        } else if self.seized_ships.is_empty() {
            1
        } else {
            2
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.reserve);
        write_col(w, &self.player_deposit);
        write_col(w, &self.international_reserve);
        write_col(w, &self.distributed_supply);
        let version = self.version();
        if version == 3 {
            write_col(w, &self.national_custody);
        }
        if version > 1 {
            let _ = w.write_i32(self.seized_ships.len() as i32);
            for ship in &self.seized_ships {
                let _ = w.write_i32(ship.lender);
                let _ = w.write_i32(ship.dock);
                let _ = w.write_i32(ship.bought_continent);
                let _ = w.write_bool(ship.attached);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.reserve)?;
        read_col(r, &mut self.player_deposit)?;
        read_col(r, &mut self.international_reserve)?;
        read_col(r, &mut self.distributed_supply)?;
        self.seized_ships.clear();
        self.national_custody.fill(0);
        match version {
            1 => return Ok(()),
            2 => (),
            3 => read_col(r, &mut self.national_custody)?,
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
    /// The player's loans, at most one per lender (C# `LoanTable`, `agents.loans`, version 2).
    LoanTable, "agents.loans", 2,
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
        reserve_price: i64,
        /// The player's bid, or 0.
        player_bid: i64,
        /// 1 when the sale repays the player's loan.
        for_player_loan: u8,
    }
}
