//! `agents.shorts` (C# `ShortSystem`, `ShortRules`, `ShortBuyBack`, `Agents/Shorts.cs`, DEC-133
//! as amended by DEC-152): each week the player pays the lenders a fee on their short sales from
//! the demand deposit at the private bank that holds the short; under the call share that bank
//! calls for margin, and after the call's weeks it buys them all back, from the deposit, then the
//! coins of its continent, and lends the rest from its own capital (Change B).
use super::asset_prices::{households_holder, share_price, venture_price, Refs, PLAYER_HOLDER};
use super::groups::GroupTable;
use super::money_ledger::transfer_to_nation_households;
use super::private_banks::deposits::{free_in, pay_from, take_claim};
use super::private_banks::invest::liquidity_floor;
use super::private_banks::lender::LenderId;
use super::private_banks::resolution::{resting, under_floor};
use super::private_banks::PrivateBanks;
use super::purses::PurseState;
use super::securities::{AssetMarkets, ShareTable, ShortLicences, ShortTable, VentureTable};
use super::{FacilityTable, LoanTable, PlayerState};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::HouseholdState;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::SimulationConfig;
use std::sync::Arc;

/// C# `FinanceOrder.Shorts`.
pub const ORDER: i32 = sim_order::LATE + 11;

/// The bank called for margin on the player's short sales (C# `ShortCalled`); `nation` is its node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShortCalled {
    pub nation: i32,
    /// What the deposit lacks to the call line, in the bank's coin.
    pub shortfall: i64,
    pub cover_turn: i32,
}

/// The bank bought back the player's short sales after a call (C# `ShortsCovered`); `lent` of the
/// cost became a loan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShortsCovered {
    pub nation: i32,
    pub cost: i64,
    pub lent: i64,
    pub turn: i32,
}

impl ShortTable {
    /// C# `Find`: `seller`'s row of the asset.
    pub fn find(&self, seller: i32, venture: bool, asset: i32) -> Option<usize> {
        self.rows_of(venture, asset)
            .into_iter()
            .find(|&r| self.seller[r] == seller)
    }

    /// C# `Held`: the shares `seller` sold short of the asset.
    pub fn held(&self, seller: i32, venture: bool, asset: i32) -> i32 {
        self.find(seller, venture, asset)
            .map_or(0, |r| self.shares[r])
    }

    /// Every seller's row of the asset.
    pub fn rows_of(&self, venture: bool, asset: i32) -> Vec<usize> {
        (0..self.count())
            .filter(|&r| self.asset[r] == asset && (self.venture[r] != 0) == venture)
            .collect()
    }

    /// The shares sold short of the asset by all sellers.
    pub fn total_held(&self, venture: bool, asset: i32) -> i64 {
        self.rows_of(venture, asset)
            .into_iter()
            .map(|r| i64::from(self.shares[r]))
            .sum()
    }

    /// C# `Add`: a row reaching zero or less is removed by swap-back; shares bought back take
    /// their part of the proceeds with them.
    pub fn add(&mut self, seller: i32, venture: bool, asset: i32, bank: i32, count: i32) {
        if let Some(r) = self.find(seller, venture, asset) {
            if count < 0 {
                let before = i64::from(self.shares[r]).max(1);
                let part = i128::from(-count).min(i128::from(before));
                self.proceeds[r] -=
                    (i128::from(self.proceeds[r]) * part / i128::from(before)) as i64;
            }
            self.shares[r] += count;
            if self.shares[r] <= 0 {
                self.remove_row_swap_back(r);
            }
            return;
        }
        if count <= 0 {
            return;
        }
        self.asset.push(asset);
        self.venture.push(u8::from(venture));
        self.shares.push(count);
        self.bank.push(bank);
        self.proceeds.push(0);
        self.seller.push(seller);
    }

    /// Adds what a short sale brought to its row.
    pub fn add_proceeds(&mut self, seller: i32, venture: bool, asset: i32, amount: i64) {
        if let Some(r) = self.find(seller, venture, asset) {
            self.proceeds[r] += amount;
        }
    }
}

/// C# `ShortRules.Price`.
pub fn short_price(world: &WorldState, r: Refs, venture: bool, asset: i32) -> i64 {
    if venture {
        venture_price(world, &r.db.config, asset as usize)
    } else {
        share_price(world, r, asset as usize)
    }
}

/// P1, S4: books the coins of a short trade on the share's continent for the week's repricing;
/// a sale is negative, a buy-back positive.
pub(crate) fn record_short(world: &mut WorldState, continent: i32, coins: i64) {
    let markets = world.get_mut::<AssetMarkets>();
    if continent >= 0 && (continent as usize) < markets.short_flow.len() {
        markets.short_flow[continent as usize] += coins;
    }
}

/// The continent whose stock market a short's asset trades on.
pub fn short_continent(world: &WorldState, r: Refs, venture: bool, asset: i32) -> i32 {
    if venture {
        world.get::<VentureTable>().continent[asset as usize]
    } else {
        r.nodes.continent[world.get::<FacilityTable>().node[asset as usize] as usize]
    }
}

/// What the bank that holds a short seller's margin can lend them from its capital: nothing while
/// it is under its capital floor or resting, else its coins above its liquidity floor (Change B).
pub(crate) fn short_loan_room(world: &WorldState, r: Refs, bank: i32) -> i64 {
    if bank < 0 || under_floor(world, r, bank) || resting(world, bank) {
        return 0;
    }
    let cash = world.get::<GroupTable>().cash[bank as usize];
    (cash - liquidity_floor(world, &r.db.config, bank)).max(0)
}

/// Whether `nation` has households to buy shares back from.
pub(crate) fn has_households(world: &WorldState, nation: i32) -> bool {
    nation >= 0
        && world.get::<PurseState>().nation_nodes[nation as usize]
            .iter()
            .any(|&n| world.get::<HouseholdState>().population[n as usize] > 0)
}

/// The player's purse in the coin of a private bank's nation.
pub(crate) fn purse_of_bank(world: &WorldState, bank: i32) -> Account {
    let nation = world.get::<PrivateBanks>().nation_of(bank);
    Account::Player(world.get::<PurseState>().continent_of(nation as usize))
}

/// C# `ShortRules.Households`: the nation whose households buy and lend the asset.
pub fn short_households(world: &WorldState, r: Refs, venture: bool, asset: i32) -> i32 {
    let node = if venture {
        world.get::<VentureTable>().port[asset as usize]
    } else {
        world.get::<FacilityTable>().node[asset as usize]
    };
    r.banks.nation_of(r.nodes, node)
}

/// C# `ShortRules.Value`: what buying back all the short sales held at a bank would cost now.
pub fn short_value(world: &WorldState, r: Refs, bank: i32) -> i64 {
    let shorts = world.get::<ShortTable>();
    (0..shorts.count())
        .filter(|&s| shorts.bank[s] == bank && shorts.seller[s] == PLAYER_HOLDER)
        .map(|s| {
            let price = short_price(world, r, shorts.venture[s] != 0, shorts.asset[s]);
            i64::from(shorts.shares[s]) * price
        })
        .sum()
}

/// The deposit under which `bank` calls for margin on the player's short sales there.
pub(crate) fn call_line(world: &WorldState, r: Refs, bank: i32) -> i64 {
    let value = short_value(world, r, bank);
    r.db.config.short_call_share.mul_int(value)
}

/// The turn in which `bank` buys the player's short sales back, while its margin call stands.
pub(crate) fn cover_turn(world: &WorldState, config: &SimulationConfig, bank: i32) -> Option<i32> {
    let banks = world.get::<PrivateBanks>();
    let called = &world.get::<ShortLicences>().called_turn;
    let slot = (0..called.len()).find(|&slot| bank_of_slot(banks, slot) == bank)?;
    (called[slot] >= 0).then(|| called[slot] + config.margin_call_weeks)
}

/// Slot `2 * nation + i` of the margin calls is the nation's `i`-th bank in the order of
/// `PrivateBanks`.
fn bank_of_slot(banks: &PrivateBanks, slot: usize) -> i32 {
    banks.of_nation((slot / 2) as i32)[slot % 2]
}

/// Returns the cost of the shares covered and the amount borrowed for the purchase.
pub(crate) fn buy_back(
    world: &mut WorldState,
    r: Refs,
    venture: bool,
    asset: i32,
    count: i32,
    allow_financing: bool,
) -> (i64, i64) {
    let shorts = world.get::<ShortTable>();
    let bank = shorts
        .find(PLAYER_HOLDER, venture, asset)
        .map_or(-1, |row| shorts.bank[row]);
    let households = short_households(world, r, venture, asset);
    if bank < 0 || !has_households(world, households) {
        return (0, 0);
    }
    let player = purse_of_bank(world, bank);
    let Account::Player(continent) = player else {
        return (0, 0);
    };
    let vault = Account::BankVault(bank);
    // A preview in the input window comes before open purchases draw their part.
    let deposit = free_in(world, vault);
    let coins = world.get::<PlayerState>().coins[continent as usize].max(0);
    let available = if allow_financing {
        let room = short_loan_room(world, r, bank);
        deposit.saturating_add(room).saturating_add(coins)
    } else {
        deposit
    };
    let price = short_price(world, r, venture, asset);
    let count = i64::from(count).min(available / price) as i32;
    if count <= 0 {
        return (0, 0);
    }
    let cost = i64::from(count) * price;
    let drawn = cost.min(deposit);
    let withdrawn = pay_from(world, vault, player, drawn, TransferKind::Withdraw);
    let borrowed = (cost - withdrawn - coins).max(0);
    let lent = transfer(
        world,
        Account::Group(bank),
        player,
        borrowed,
        TransferKind::Loan,
    );
    let paid =
        transfer_to_nation_households(world, households, player, cost, TransferKind::Transfer);
    debug_assert_eq!(paid, cost);
    if !venture {
        let shares = world.get_mut::<ShareTable>();
        let holder = households_holder(households);
        let back = count.min(shares.held(asset, holder));
        shares.add(asset, holder, -back); // returned to the group
    }
    let whole = i64::from(
        world
            .get::<ShortTable>()
            .held(PLAYER_HOLDER, venture, asset),
    );
    world
        .get_mut::<ShortTable>()
        .add(PLAYER_HOLDER, venture, asset, bank, -count);
    let held = if venture {
        crate::agents::share_income::Holding::ShortVenture(asset)
    } else {
        crate::agents::share_income::Holding::ShortFacility(asset)
    };
    crate::agents::share_income::with_income(world, |s| {
        s.closed(held, i64::from(count), whole, paid, households);
    });
    record_short(world, short_continent(world, r, venture, asset), paid);
    (paid, lent)
}

/// `agents.shorts`.
pub struct ShortSystem;

impl System for ShortSystem {
    fn id(&self) -> &'static str {
        "agents.shorts"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.world.get::<ShortTable>().count() == 0 {
            ctx.world.get_mut::<ShortLicences>().called_turn.fill(-1);
            return Ok(());
        }
        let db = Arc::clone(&ctx.services.database);
        let turn = ctx.turn();
        let mut desk = Desk {
            world: &mut ctx.world,
            events: &mut ctx.events,
            r: Refs {
                db: &db,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            },
            turn,
        };
        for row in 0..desk.world.get::<ShortTable>().count() {
            desk.pay_fee(row);
        }
        for slot in 0..desk.world.get::<ShortLicences>().called_turn.len() {
            desk.margin(slot);
        }
        Ok(())
    }
}

struct Desk<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    r: Refs<'a>,
    turn: i32,
}

impl Desk<'_> {
    fn pay_fee(&mut self, row: usize) {
        let shorts = self.world.get::<ShortTable>();
        if shorts.seller[row] != PLAYER_HOLDER {
            return; // a fund pays its own fee (fund::short_step)
        }
        let (venture, asset, bank) = (
            shorts.venture[row] != 0,
            shorts.asset[row],
            shorts.bank[row],
        );
        let worth = i64::from(shorts.shares[row]) * short_price(self.world, self.r, venture, asset);
        let fee = self.r.db.config.short_fee.mul_int(worth) / i64::from(WEEKS_PER_YEAR);
        let payer = Account::BankVault(bank);
        let fee = fee.min(free_in(self.world, payer));
        if fee <= 0 {
            return;
        }
        let nation = self.world.get::<PrivateBanks>().nation_of(bank);
        let paid = if venture {
            let households = short_households(self.world, self.r, true, asset);
            transfer_to_nation_households(self.world, households, payer, fee, TransferKind::Fee)
        } else {
            let group = self.world.get::<FacilityTable>().group[asset as usize];
            if group >= 0 {
                transfer(
                    self.world,
                    payer,
                    Account::Group(group),
                    fee,
                    TransferKind::Fee,
                )
            } else {
                transfer_to_nation_households(self.world, nation, payer, fee, TransferKind::Fee)
            }
        };
        take_claim(self.world, payer, paid);
    }

    /// The margin of the private bank in call slot `slot`.
    fn margin(&mut self, slot: usize) {
        let config = &self.r.db.config;
        let bank = bank_of_slot(self.world.get::<PrivateBanks>(), slot);
        let value = short_value(self.world, self.r, bank);
        let line = call_line(self.world, self.r, bank);
        let deposit = free_in(self.world, Account::BankVault(bank));
        let licences = self.world.get_mut::<ShortLicences>();
        if value <= 0 || deposit >= line {
            licences.called_turn[slot] = -1;
            return;
        }
        let nation = self.r.banks.nation_node(self.r.nodes, (slot / 2) as i32);
        if licences.called_turn[slot] < 0 {
            licences.called_turn[slot] = self.turn;
            self.events.publish(ShortCalled {
                nation,
                shortfall: line - deposit,
                cover_turn: self.turn + config.margin_call_weeks,
            });
            return;
        }
        if cover_turn(self.world, config, bank).is_some_and(|cover| self.turn < cover) {
            return;
        }
        self.world.get_mut::<ShortLicences>().called_turn[slot] = -1;
        let mut cost = 0;
        let mut lent = 0;
        for row in (0..self.world.get::<ShortTable>().count()).rev() {
            let shorts = self.world.get::<ShortTable>();
            if shorts.bank[row] != bank || shorts.seller[row] != PLAYER_HOLDER {
                continue;
            }
            let (venture, asset, shares) = (
                shorts.venture[row] != 0,
                shorts.asset[row],
                shorts.shares[row],
            );
            let (paid, borrowed) = buy_back(self.world, self.r, venture, asset, shares, true);
            cost += paid;
            lent += borrowed;
        }
        self.settle(bank, cost, lent);
    }

    fn settle(&mut self, bank: i32, cost: i64, lent: i64) {
        if cost == 0 {
            return;
        }
        let nation = self.world.get::<PrivateBanks>().nation_of(bank);
        let nation = self.r.banks.nation_node(self.r.nodes, nation);
        lend_to_player(self.world, &self.r.db.config, LenderId::bank(bank), lent);
        let turn = self.turn;
        self.events.publish(ShortsCovered {
            nation,
            cost,
            lent,
            turn,
        });
    }
}

/// Adds `lent` to the player's loan at `lender`, a new row with the loan term if there is none
/// (K9a).
pub(crate) fn lend_to_player(
    world: &mut WorldState,
    config: &SimulationConfig,
    lender: LenderId,
    lent: i64,
) {
    if lent <= 0 {
        return;
    }
    let term = i64::from(config.loan_term_weeks);
    let loans = world.get_mut::<LoanTable>();
    match (0..loans.count()).find(|&l| loans.lender[l] == lender.0) {
        Some(l) => {
            // Lent free: the loan bears as much interest as without it.
            let bearing = i128::from(loans.rate[l].raw()) * i128::from(loans.balance[l]);
            let rate = bearing / i128::from(loans.balance[l] + lent);
            loans.rate[l] = Fx::from_raw(rate as i64);
            loans.balance[l] += lent;
            loans.capital_part[l] += lent;
        }
        None => loans.add(lender.0, lent, (lent + term - 1) / term),
    }
    let nation = lender.nation(world);
    crate::stats::bond_evidence::record_player_loan(world, nation, lent, 0, 0, 0);
}
