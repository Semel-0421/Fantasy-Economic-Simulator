//! Public funds: each private bank runs one, through which households buy shares and bonds
//! (Plan 4a Task 9, rules P1 to P6, P3a, P3b).
use super::invest::{sell_holdings, Seller};
use super::PrivateBanks;
use crate::agents::asset_prices::{share_price, venture_price, Refs};
use crate::agents::columns::{read_list, write_col};
use crate::agents::companies::shares as stock;
use crate::agents::credit::{BondOffers, BondTable};
use crate::agents::investing;
use crate::agents::{ShareTable, ShortTable};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::fiscal::Fiscal;
use crate::economy::HouseholdCash;
use crate::stats::{read_account_code, transfer, write_account_code, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::money::FIRST_FUND_UNIT_PRICE;
use fes_data::SimulationConfig;
use std::collections::BTreeMap;
use std::sync::Arc;

/// One row per bank, and the coins of every fund (`agents.funds`, version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FundTable {
    /// Per group there was at the start: the `BankFund` balance.
    pub coins: Vec<i64>,
    pub bank: Vec<i32>,
    pub units: Vec<i64>,
    /// The value of a unit a year ago, raw `Fx`.
    pub value_last_year: Vec<i64>,
    /// This week's value of a unit, raw `Fx`.
    pub price: Vec<i64>,
}

/// Units held, households per node (`agents.fund_units`, version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FundUnits {
    pub fund: Vec<i32>,
    pub holder: Vec<Account>,
    pub units: Vec<i64>,
    /// The row of each holding; not saved, built again on a load.
    rows: BTreeMap<(i32, Account), usize>,
}

/// Venture shares the funds hold (`agents.fund_venture_shares`, version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FundVentureShares {
    pub fund: Vec<i32>,
    pub venture: Vec<i32>,
    pub shares: Vec<i32>,
}

impl FundTable {
    pub(super) fn new(groups: usize, banks: &[i32]) -> Self {
        let n = banks.len();
        Self {
            coins: vec![0; groups],
            bank: banks.to_vec(),
            units: vec![0; n],
            value_last_year: vec![FIRST_FUND_UNIT_PRICE.raw(); n],
            price: vec![FIRST_FUND_UNIT_PRICE.raw(); n],
        }
    }

    pub fn count(&self) -> usize {
        self.bank.len()
    }

    /// The fund of `bank`.
    pub fn of_bank(&self, bank: i32) -> Option<usize> {
        self.bank.iter().position(|&b| b == bank)
    }
}

impl FundUnits {
    /// The row of `holder`'s units in row `fund` of the funds.
    pub fn row(&self, fund: usize, holder: Account) -> Option<usize> {
        self.rows.get(&(fund as i32, holder)).copied()
    }

    fn held(&self, fund: usize, holder: Account) -> i64 {
        self.row(fund, holder).map_or(0, |row| self.units[row])
    }

    /// The units `holder` has in each of `funds` funds.
    pub(crate) fn held_by(&self, holder: Account, funds: usize) -> Vec<i64> {
        (0..funds).map(|fund| self.held(fund, holder)).collect()
    }

    fn units_mut(&mut self, fund: usize, holder: Account) -> &mut i64 {
        let key = (fund as i32, holder);
        let row = *self.rows.entry(key).or_insert(self.fund.len());
        if row == self.fund.len() {
            self.fund.push(key.0);
            self.holder.push(holder);
            self.units.push(0);
        }
        &mut self.units[row]
    }

    /// Move a whole holding without issuing or retiring units. Keep both row keys valid.
    pub(crate) fn pass_units(&mut self, fund: usize, from: Account, to: Account) {
        let held = std::mem::take(self.units_mut(fund, from));
        *self.units_mut(fund, to) += held;
    }

    fn index(&mut self) {
        let keys = self.fund.iter().copied().zip(self.holder.iter().copied());
        self.rows = keys.enumerate().map(|(row, key)| (key, row)).collect();
    }

    /// Whether every row is the only one of its fund and holder, and found by them.
    fn is_indexed(&self) -> bool {
        let mut keys = self.fund.iter().zip(&self.holder).enumerate();
        self.rows.len() == self.fund.len()
            && keys.all(|(row, (&fund, &holder))| self.rows.get(&(fund, holder)) == Some(&row))
    }
}

impl Component for FundTable {
    fn key(&self) -> &'static str {
        "agents.funds"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.coins);
        write_col(w, &self.bank);
        write_col(w, &self.units);
        write_col(w, &self.value_last_year);
        write_col(w, &self.price);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.coins)?;
        read_list(r, &mut self.bank)?;
        read_list(r, &mut self.units)?;
        read_list(r, &mut self.value_last_year)?;
        read_list(r, &mut self.price)?;
        let n = self.bank.len();
        let lengths = [
            self.units.len(),
            self.value_last_year.len(),
            self.price.len(),
        ];
        if lengths.iter().any(|&l| l != n) {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

impl Component for FundUnits {
    fn key(&self) -> &'static str {
        "agents.fund_units"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.fund);
        write_col(w, &self.units);
        for &holder in &self.holder {
            write_account_code(holder, w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.fund)?;
        read_list(r, &mut self.units)?;
        if self.fund.len() != self.units.len() {
            return Err(IoError::InvalidLength);
        }
        self.holder = (0..self.fund.len())
            .map(|_| read_account_code(r))
            .collect::<Result<_, _>>()?;
        self.index();
        Ok(())
    }
}

impl Component for FundVentureShares {
    fn key(&self) -> &'static str {
        "agents.fund_venture_shares"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.fund);
        write_col(w, &self.venture);
        write_col(w, &self.shares);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.fund)?;
        read_list(r, &mut self.venture)?;
        read_list(r, &mut self.shares)?;
        if self.fund.len() != self.venture.len() || self.fund.len() != self.shares.len() {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

/// The first fund holder id; a fund's id as a holder of bonds and shares is this plus its bank.
const FUND_HOLDER_BASE: i32 = i32::MIN + 1;

/// The fund of `bank` as a holder in `BondTable` and `ShareTable`.
pub fn fund_holder(bank: i32) -> i32 {
    FUND_HOLDER_BASE + bank
}

/// The bank whose fund `holder` is, if it is a fund.
pub fn fund_bank(holder: i32) -> Option<i32> {
    let bank = holder.wrapping_sub(FUND_HOLDER_BASE);
    (0..1 << 24).contains(&bank).then_some(bank)
}

/// What fund row `fund` holds: coins, bonds at remaining face, shares at their price (with the
/// exchange premium) and venture shares at the venture price, less what buying back its open
/// shorts costs (DEC-152 S3); never below 0.
pub fn fund_value(world: &WorldState, r: Refs, fund: usize) -> i64 {
    let funds = world.get::<FundTable>();
    let bank = funds.bank[fund];
    let holder = fund_holder(bank);
    let bonds = world.get::<BondTable>();
    let bond_value: i64 = (0..bonds.count())
        .filter(|&b| bonds.holder[b] == holder)
        .map(|b| bonds.face[b])
        .sum();
    let shares = world.get::<ShareTable>();
    let share_value: i64 = (0..shares.count())
        .filter(|&s| shares.holder[s] == holder)
        .map(|s| i64::from(shares.count[s]) * share_price(world, r, shares.facility[s] as usize))
        .sum();
    let ventures = world.get::<FundVentureShares>();
    let venture_value: i64 = (0..ventures.fund.len())
        .filter(|&v| ventures.fund[v] == fund as i32)
        .map(|v| {
            let price = venture_price(world, &r.db.config, ventures.venture[v] as usize);
            i64::from(ventures.shares[v]) * price
        })
        .sum();
    let company_value: i64 = stock::holdings(world, holder)
        .map(|(g, n)| stock::book_price(world, r, g) * n)
        .sum();
    let shorts = super::fund_shorts::open_short_cost(world, r, fund);
    (funds.coins[bank as usize] + bond_value + share_value + company_value + venture_value - shorts)
        .max(0)
}

/// `fund_value` of every fund row in one pass over the tables, each share priced once.
pub(crate) fn fund_values(world: &WorldState, r: Refs) -> Vec<i64> {
    let funds = world.get::<FundTable>();
    let rows = funds.bank.iter().enumerate();
    let row_of: BTreeMap<i32, usize> = rows.map(|(row, &bank)| (fund_holder(bank), row)).collect();
    let coins = funds.bank.iter().map(|&bank| funds.coins[bank as usize]);
    let mut values: Vec<i64> = coins.collect();
    let mut prices = BTreeMap::new();
    let mut worth = |facility: i32, count: i32| {
        let price = prices.entry(facility);
        i64::from(count) * *price.or_insert_with(|| share_price(world, r, facility as usize))
    };
    let bonds = world.get::<BondTable>();
    for (holder, face) in bonds.holder.iter().zip(&bonds.face) {
        if let Some(&row) = row_of.get(holder) {
            values[row] += face;
        }
    }
    if let Some(stock) = world.try_get::<stock::CompanyShareTable>() {
        let mut quotes = BTreeMap::new();
        for (i, holder) in stock.holder.iter().enumerate() {
            if let Some(&row) = row_of.get(holder) {
                let group = stock.company[i];
                let price = quotes
                    .entry(group)
                    .or_insert_with(|| stock::book_price(world, r, group));
                values[row] += stock.count[i] * *price;
            }
        }
    }
    let shares = world.get::<ShareTable>();
    for (s, holder) in shares.holder.iter().enumerate() {
        if let Some(&row) = row_of.get(holder) {
            values[row] += worth(shares.facility[s], shares.count[s]);
        }
    }
    let shorts = world.get::<ShortTable>();
    for (s, seller) in shorts.seller.iter().enumerate() {
        if let Some(&row) = row_of.get(seller).filter(|_| shorts.venture[s] == 0) {
            values[row] -= worth(shorts.asset[s], shorts.shares[s]);
        }
    }
    let ventures = world.get::<FundVentureShares>();
    for (v, &fund) in ventures.fund.iter().enumerate() {
        let price = venture_price(world, &r.db.config, ventures.venture[v] as usize);
        values[fund as usize] += i64::from(ventures.shares[v]) * price;
    }
    values.into_iter().map(|value| value.max(0)).collect()
}

/// A unit's worth: the fund's value over its units, the first price with none out.
pub fn unit_value(world: &WorldState, r: Refs, fund: usize) -> Fx {
    price_at(world.get::<FundTable>().units[fund], || {
        fund_value(world, r, fund)
    })
}

fn price_at(units: i64, value: impl FnOnce() -> i64) -> Fx {
    if units <= 0 {
        FIRST_FUND_UNIT_PRICE
    } else {
        Fx::from_ratio(value(), units)
    }
}

/// The units `holder` has in fund row `fund`.
pub fn units_held(world: &WorldState, fund: usize, holder: Account) -> i64 {
    world.get::<FundUnits>().held(fund, holder)
}

/// What `purse` can pay with, at least 0. The crown's opens only to rules that name it, so
/// `Account::spendable` does not show it.
pub(crate) fn coins_of(world: &WorldState, purse: Account) -> i64 {
    let coins = match purse {
        Account::CrownPurse(nation) => world.get::<Fiscal>().crown[nation as usize],
        _ => purse.spendable(world).unwrap_or(0),
    };
    coins.max(0)
}

/// The whole units `coins` buy at a unit price of `price` (raw `Fx`).
pub fn units_for(coins: i64, price: i64) -> i64 {
    if price <= 0 {
        return 0;
    }
    let units = i128::from(coins.max(0)) * i128::from(Fx::ONE_RAW) / i128::from(price);
    units.min(i128::from(i64::MAX)) as i64
}

/// The most units whose worth at a unit price of `price` (raw `Fx`), rounded down, is no more
/// than `coins`.
pub fn units_payable(coins: i64, price: i64) -> i64 {
    if price <= 0 {
        return 0;
    }
    let room = (i128::from(coins.max(0)) + 1) * i128::from(Fx::ONE_RAW) - 1;
    (room / i128::from(price)).min(i128::from(i64::MAX)) as i64
}

/// The coins `units` are worth at a unit price of `price` (raw `Fx`), rounded down.
pub fn worth_of(units: i64, price: i64) -> i64 {
    (i128::from(units.max(0)) * i128::from(price.max(0)) / i128::from(Fx::ONE_RAW)) as i64
}

/// Buys units for up to `coins` of `holder`'s, at this week's unit price; returns the units. The
/// units are sized first: coins that buy no whole unit are not taken, and what is left over a
/// whole unit stays in the fund. A fund worth nothing with units out sells none.
pub fn subscribe(world: &mut WorldState, fund: usize, holder: Account, coins: i64) -> i64 {
    subscribe_counted(world, fund, holder, coins).0
}

/// `subscribe`, with the units bought and the coins paid.
pub(crate) fn subscribe_counted(
    world: &mut WorldState,
    fund: usize,
    holder: Account,
    coins: i64,
) -> (i64, i64) {
    let (bank, price) = {
        let funds = world.get::<FundTable>();
        (funds.bank[fund], funds.price[fund])
    };
    let coins = coins.clamp(0, coins_of(world, holder));
    let units = units_for(coins, price);
    if units <= 0 {
        return (0, 0);
    }
    let paid = transfer(
        world,
        holder,
        Account::BankFund(bank),
        coins,
        TransferKind::Deposit,
    );
    assert_eq!(paid, coins, "the buyer has the coins");
    if let Account::Households(node) = holder {
        world.get_mut::<HouseholdCash>().saved_year[node as usize] += paid;
    }
    *world.get_mut::<FundUnits>().units_mut(fund, holder) += units;
    world.get_mut::<FundTable>().units[fund] += units;
    (units, paid)
}

/// A fund could not pay a redemption in full this week: the units asked and those it paid. One
/// event for a redemption of the player's, one a fund and week for the households'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FundRedemptionShort {
    /// The bank that runs the fund.
    pub bank: i32,
    pub households: bool,
    pub units_asked: i64,
    pub units_paid: i64,
    pub turn: i32,
}

/// What a redemption came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Redeemed {
    /// Units asked, no more than the holder had.
    pub asked: i64,
    pub units: i64,
    pub paid: i64,
}

impl Redeemed {
    /// The event of a redemption not paid in full, none when it was.
    pub fn short(self, bank: i32, households: bool, turn: i32) -> Option<FundRedemptionShort> {
        (self.units < self.asked).then_some(FundRedemptionShort {
            bank,
            households,
            units_asked: self.asked,
            units_paid: self.units,
            turn,
        })
    }

    pub(crate) fn add(&mut self, other: Self) {
        self.asked += other.asked;
        self.units += other.units;
        self.paid += other.paid;
    }
}

/// Gives back up to `units` of `holder`'s at this week's unit price, paying no more than the
/// fund's coins; returns the coins paid. Units not paid for stay, as do all of a fund worth nothing.
pub fn redeem(world: &mut WorldState, fund: usize, holder: Account, units: i64) -> i64 {
    redeem_counted(world, fund, holder, units).paid
}

/// `redeem`, with the units asked and paid.
pub fn redeem_counted(
    world: &mut WorldState,
    fund: usize,
    holder: Account,
    units: i64,
) -> Redeemed {
    let (bank, price) = {
        let funds = world.get::<FundTable>();
        (funds.bank[fund], funds.price[fund])
    };
    let units = units.min(units_held(world, fund, holder)).max(0);
    let asked = units;
    let coins = world.get::<FundTable>().coins[bank as usize];
    let units = units.min(units_payable(coins, price));
    let worth = worth_of(units, price);
    // Units worth no coin are not retired.
    if units <= 0 || worth <= 0 {
        return Redeemed {
            asked,
            ..Redeemed::default()
        };
    }
    let paid = transfer(
        world,
        Account::BankFund(bank),
        holder,
        worth,
        TransferKind::Withdraw,
    );
    if let Account::Households(node) = holder {
        world.get_mut::<HouseholdCash>().saved_year[node as usize] -= paid;
    }
    *world.get_mut::<FundUnits>().units_mut(fund, holder) -= units;
    world.get_mut::<FundTable>().units[fund] -= units;
    Redeemed { asked, units, paid }
}

/// The fund a node's households pick in `nation`: the lower fee, then the faster unit growth
/// over the year, then the lower row.
pub fn chosen_fund(world: &WorldState, config: &SimulationConfig, nation: i32) -> Option<usize> {
    let funds = world.get::<FundTable>();
    let banks = world.get::<PrivateBanks>();
    let fee = |_fund: usize| config.bank_fund_fee_permille;
    let growth =
        |f: usize| Fx::from_raw(funds.price[f]) / Fx::from_raw(funds.value_last_year[f].max(1));
    (0..funds.count())
        .filter(|&f| banks.nation_of(funds.bank[f]) == nation)
        .min_by(|&a, &b| {
            fee(a)
                .cmp(&fee(b))
                .then(growth(b).cmp(&growth(a)))
                .then(a.cmp(&b))
        })
}

/// The bank's fee for a week: the fund's `value` × `fund_fee_permille` / (1000 × 52), as far as
/// the fund's coins go.
fn take_fee(world: &mut WorldState, config: &SimulationConfig, fund: usize, value: i64) -> i64 {
    let bank = world.get::<FundTable>().bank[fund];
    let permille = i64::from(config.bank_fund_fee_permille);
    let fee =
        (i128::from(value) * i128::from(permille) / (1000 * i128::from(WEEKS_PER_YEAR))) as i64;
    transfer(
        world,
        Account::BankFund(bank),
        Account::Group(bank),
        fee,
        TransferKind::Fee,
    )
}

/// Sells fund `fund`'s holdings by the paths of rule I2a until its coins reach `need`.
pub(crate) fn raise_coins(
    world: &mut WorldState,
    offers: &mut BondOffers,
    (r, turn): (Refs, i32),
    fund: usize,
    need: i64,
) {
    let bank = world.get::<FundTable>().bank[fund];
    let short = need - world.get::<FundTable>().coins[bank as usize];
    if short > 0 {
        let seller = Seller {
            account: Account::BankFund(bank),
            bond_holder: fund_holder(bank),
            share_holder: fund_holder(bank),
        };
        sell_holdings(world, offers, (r, turn), seller, short);
    }
}

/// `raise_coins` for the fund of private bank `bank`, if it has one.
pub(crate) fn raise_bank_fund_coins(
    world: &mut WorldState,
    offers: &mut BondOffers,
    r_turn: (Refs, i32),
    bank: i32,
    need: i64,
) {
    if let Some(fund) = world.get::<FundTable>().of_bank(bank) {
        raise_coins(world, offers, r_turn, fund, need);
    }
}

/// Each week: the unit prices, then the fee, then the funds' short sales, then what the households
/// buy and give back (rules P1–P6, `investing`).
pub(super) fn step(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    let db = Arc::clone(&ctx.services.database);
    let r = Refs {
        db: &db,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let world = &mut ctx.world;
    let count = world.get::<FundTable>().count();
    // A price moves no holding and a fee only the coins of its own fund, so these values serve both.
    let values = fund_values(world, r);
    for (fund, &value) in values.iter().enumerate() {
        let funds = world.get_mut::<FundTable>();
        let price = price_at(funds.units[fund], || value).raw();
        funds.price[fund] = price;
        if turn % WEEKS_PER_YEAR == 0 {
            funds.value_last_year[fund] = price;
        }
    }
    for (fund, &value) in values.iter().enumerate() {
        #[cfg(feature = "testing")]
        assert_eq!(value, fund_value(world, r, fund), "a stale value of {fund}");
        take_fee(world, &db.config, fund, value);
    }
    for fund in 0..count {
        super::fund_shorts::short_step(world, &mut offers, (r, turn), fund);
    }
    let redeemed = investing::households(world, &mut offers, (r, turn));
    let funds = world.get::<FundTable>();
    let short: Vec<_> = (0..count)
        .filter_map(|fund| redeemed[fund].short(funds.bank[fund], true, turn))
        .collect();
    *ctx.services.get_mut::<BondOffers>() = offers;
    for event in short {
        ctx.events.publish(event);
    }
}

/// Whether the loaded funds are whole: one fund per bank, every index in range, one row per fund
/// and holder, no amount negative, only funds holding coins, and the holders' units adding up to
/// each fund's.
pub(super) fn funds_are_sound(world: &WorldState, banks: &PrivateBanks) -> bool {
    let (Some(funds), Some(units), Some(ventures)) = (
        world.try_get::<FundTable>(),
        world.try_get::<FundUnits>(),
        world.try_get::<FundVentureShares>(),
    ) else {
        return false;
    };
    let venture_count = world
        .try_get::<crate::agents::VentureTable>()
        .map_or(0, |v| v.count() as i32);
    let n = funds.count();
    let fund_of = |f: i32| (0..n as i32).contains(&f).then_some(f as usize);
    let mut seen = funds.bank.clone();
    seen.sort_unstable();
    seen.dedup();
    let rows_hold = seen.len() == n
        && funds.coins.len() == banks.start_capital.len()
        && (0..n).all(|f| {
            let bank = funds.bank[f];
            (banks.postal.contains(&bank) || banks.trade.contains(&bank))
                && funds.units[f] >= 0
                && funds.price[f] >= 0
                && funds.value_last_year[f] >= 0
        })
        && funds
            .coins
            .iter()
            .enumerate()
            .all(|(g, &c)| c >= 0 && (c == 0 || funds.of_bank(g as i32).is_some()));
    if !rows_hold
        || !units.is_indexed()
        || units.fund.iter().any(|&f| fund_of(f).is_none())
        || units.units.iter().any(|&u| u < 0)
        || (0..ventures.fund.len()).any(|v| {
            fund_of(ventures.fund[v]).is_none()
                || !(0..venture_count).contains(&ventures.venture[v])
                || ventures.shares[v] < 0
        })
    {
        return false;
    }
    let mut held = vec![0i64; n];
    for (&f, &u) in units.fund.iter().zip(&units.units) {
        held[f as usize] += u;
    }
    held == funds.units
}

impl FundUnits {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self {
            fund: _,
            holder,
            units,
            rows: _,
        } = self;
        for (&holder, &units) in holder.iter().zip(units) {
            if units != 0 {
                crate::agents::facilities::rows::mark_account(used, holder);
            }
        }
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let Self {
            fund: fund_ids,
            holder,
            units,
            rows: _,
        } = self;
        let facility = Account::Facility(f as i32);
        let mut kept = 0;
        for row in 0..fund_ids.len() {
            if holder[row] == facility {
                assert_eq!(units[row], 0, "facility still holds fund units");
                continue;
            }
            if kept != row {
                fund_ids[kept] = fund_ids[row];
                holder[kept] = holder[row];
                units[kept] = units[row];
            }
            kept += 1;
        }
        if kept < fund_ids.len() {
            fund_ids.truncate(kept);
            holder.truncate(kept);
            units.truncate(kept);
            self.index();
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let Self {
            fund,
            holder,
            units,
            rows,
        } = self;
        let facility = Account::Facility(f as i32);
        let holdings: Vec<_> = holder
            .iter()
            .enumerate()
            .filter_map(|(row, &account)| {
                (account == facility).then_some((fund[row], "f", units[row]))
            })
            .collect();
        let index: Vec<_> = rows
            .iter()
            .filter_map(|(&(fund, account), &row)| {
                (account == facility).then_some((fund, "f", row))
            })
            .collect();
        format!("{holdings:?} {index:?}")
    }
}

#[cfg(test)]
mod facility_unit_reuse_tests {
    use super::{Account, FundUnits};

    #[test]
    fn a_facility_fund_holding_blocks_reuse_until_its_units_are_zero() {
        let mut table = FundUnits::default();
        let facility = Account::Facility(1);
        let household = Account::Households(1);
        *table.units_mut(0, facility) = 7;
        *table.units_mut(1, household) = 2;
        let mut used = [false; 3];
        table.referred_facilities(&mut used);
        assert_eq!(used, [false, true, false]);

        table.pass_units(0, facility, household);
        used.fill(false);
        table.referred_facilities(&mut used);
        assert_eq!(used, [false; 3]);
        table.clear_facility(1);
        assert_eq!(table.facility_dump(1), table.facility_dump(2));
        assert_eq!(table.row(0, facility), None);
        assert_eq!(table.held(0, household), 7);
        assert_eq!(table.held(1, household), 2);
        assert!(table.is_indexed());
    }
}
