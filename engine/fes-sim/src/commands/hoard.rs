//! The player's coin hoard at the money changer, a trade bank's branch (Plan 4c H5).
use super::private_bank::purse_at_branch;
use super::support::{fail, fail_code, local_continent};
use crate::agents::private_banks::lender::{lendable_bill_coins, LenderId};
use crate::agents::private_banks::PrivateBanks;
use crate::commands::{Command, CommandResult, RejectCode as Code};
use crate::context::SimContext;
use crate::economy::coinage::Coinage;
use crate::economy::credibility::Credibility;
use crate::economy::hoards::{hoard_in, hoard_out, row_premium, PlayerHoards, Row};
use crate::stats::{transfer, Account, TransferKind};

/// One trade at the counter of a trade bank, priced and allowed.
struct Trade {
    purse: Account,
    bank: Account,
    nation: i32,
    continent: i32,
    row: Row,
    /// What the coins cost at the year's premium, and the bank's fee on it.
    price: i64,
    fee: i64,
}

impl Trade {
    /// `markup`: what the bank adds to the price, permille.
    fn quote(
        ctx: &SimContext,
        bank: i32,
        row: Row,
        coins: i64,
        markup: i64,
    ) -> Result<Self, CommandResult> {
        let purse = purse_at_branch(ctx, bank)?;
        let nation = ctx.world.get::<PrivateBanks>().nation_of(bank);
        if ctx.world.get::<PrivateBanks>().trade[nation as usize] != bank {
            return Err(fail("Only a trade bank changes money."));
        }
        let config = &ctx.services.database.config;
        let continent = local_continent(ctx) as i32;
        let premium = row_premium(&ctx.world, config, continent, row);
        let price = i128::from(coins) * i128::from(premium) * i128::from(1000 + markup) / 1_000_000;
        let fee = price * i128::from(config.hoard.fee_permille) / 1000;
        let (Ok(price), Ok(fee)) = (i64::try_from(price), i64::try_from(fee)) else {
            return Err(fail("That is more than any bank changes."));
        };
        Ok(Self {
            purse,
            bank: Account::Group(bank),
            nation,
            continent,
            row,
            price,
            fee,
        })
    }

    fn hoard(&self) -> Account {
        Account::PlayerHoard(self.continent)
    }
}

/// What a trade bank can pay out of its own money, its floor and its guarantee reserve left alone.
fn free_capital(ctx: &SimContext, bank: i32) -> i64 {
    let config = &ctx.services.database.config;
    lendable_bill_coins(&ctx.world, config, LenderId::bank(bank))
}

/// Buys `coins` of the continent's standard coin into the player's hoard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyHoard {
    pub bank: i32,
    pub coins: i64,
}

impl BuyHoard {
    fn trade(&self, ctx: &SimContext) -> Result<Trade, CommandResult> {
        if self.coins <= 0 {
            return Err(fail("The amount must be positive."));
        }
        let continent = local_continent(ctx);
        let cred = ctx.world.get::<Credibility>();
        let row = (
            cred.standard_issuer[continent],
            cred.standard_fineness[continent],
        );
        let rules = &ctx.services.database.config.hoard;
        let markup = i64::from(cred.risk_markup[continent]) * rules.risk_permille;
        let trade = Trade::quote(ctx, self.bank, row, self.coins, markup)?;
        let coinage = ctx.world.get::<Coinage>();
        if self.coins > coinage.circulating_of(trade.continent, row) {
            return Err(fail("Not that many of the coin are in circulation."));
        }
        let share =
            i128::from(free_capital(ctx, self.bank)) * i128::from(rules.bank_share_permille) / 1000;
        let sold = ctx.world.get::<PlayerHoards>();
        let sold = sold.sold_in(ctx.clock().turn, trade.nation);
        if i128::from(self.coins) + i128::from(sold) > share {
            return Err(fail("The bank sells no more of it this week."));
        }
        let cash = trade.purse.spendable(&ctx.world).unwrap_or(0);
        if i128::from(trade.price) + i128::from(trade.fee) > i128::from(cash) {
            return Err(fail_code(Code::NoFunds, &[], "Not enough cash."));
        }
        Ok(trade)
    }
}

impl Command for BuyHoard {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        self.trade(ctx).err().unwrap_or(CommandResult::Ok)
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(t) = self.trade(ctx) else {
            return;
        };
        let turn = ctx.clock().turn;
        let world = &mut ctx.world;
        transfer(world, t.purse, t.bank, t.price, TransferKind::Transfer);
        transfer(world, t.purse, t.bank, t.fee, TransferKind::Fee);
        hoard_in(world, t.bank, t.hoard(), t.continent, t.row, self.coins);
        let hoards = world.get_mut::<PlayerHoards>();
        hoards.count_sale(turn, t.nation, self.coins);
    }
}

/// Sells `coins` of a row the player keeps back to the bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellHoard {
    pub bank: i32,
    pub issuer: i32,
    pub fineness: i32,
    pub coins: i64,
}

impl SellHoard {
    fn trade(&self, ctx: &SimContext) -> Result<Trade, CommandResult> {
        if self.coins <= 0 {
            return Err(fail("The amount must be positive."));
        }
        let row = (self.issuer, self.fineness);
        let hoards = &ctx.world.get::<PlayerHoards>().hoards;
        if self.coins > hoards.held(local_continent(ctx) as i32, row) {
            return Err(fail("The hoard does not hold that many of the coin."));
        }
        let trade = Trade::quote(ctx, self.bank, row, self.coins, 0)?;
        if free_capital(ctx, self.bank) < trade.price - trade.fee {
            return Err(fail_code(Code::NoFunds, &[], "The bank cannot pay that."));
        }
        Ok(trade)
    }
}

impl Command for SellHoard {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        self.trade(ctx).err().unwrap_or(CommandResult::Ok)
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(t) = self.trade(ctx) else {
            return;
        };
        let world = &mut ctx.world;
        hoard_out(world, t.hoard(), t.bank, t.continent, t.row, self.coins);
        let payout = t.price - t.fee;
        transfer(world, t.bank, t.purse, payout, TransferKind::Transfer);
    }
}
