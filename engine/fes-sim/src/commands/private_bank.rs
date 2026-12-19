//! The player at the private banks (Plan 4a).
use super::support::{fail, fail_code, local_coins, nodes, player};
use crate::agents::asset_prices::Refs;
use crate::agents::banks::BankState;
use crate::agents::credit::BondOffers;
use crate::agents::private_banks::deposits::{deposit, free_in, withdraw};
use crate::agents::private_banks::fund::{raise_coins, redeem, subscribe, units_held, FundTable};
use crate::agents::private_banks::postal::{check_order, send_order, OrderError};
use crate::agents::private_banks::term::open_deposit;
use crate::agents::private_banks::{BankPolicy, PrivateBanks};
use crate::commands::{Command, CommandResult, RejectCode as Code};
use crate::context::SimContext;
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable};
use fes_core::Fx;
use std::sync::Arc;

/// The player's purse in the coin of a bank's nation, if the player stands at a branch of it.
fn purse_at_branch(ctx: &SimContext, bank: i32) -> Result<Account, CommandResult> {
    let p = player(ctx);
    let banks = ctx.world.get::<PrivateBanks>();
    if banks.nation_of(bank) < 0 {
        return Err(fail("Unknown bank."));
    }
    let seats = ctx.services.get::<NodeBanks>();
    if p.is_travelling() || !banks.has_branch(nodes(ctx), seats, bank, p.node) {
        return Err(fail("There is no branch of that bank here."));
    }
    Ok(Account::Player(super::support::local_continent(ctx) as i32))
}

/// Pays local coins into (positive) or takes them out of (negative) the player's account at a
/// private bank with a branch here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateBankTransfer {
    pub bank: i32,
    pub amount: i64,
}

impl Command for PrivateBankTransfer {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.amount == 0 || self.amount == i64::MIN {
            return fail("Amount must not be zero.");
        }
        if let Err(refusal) = purse_at_branch(ctx, self.bank) {
            return refusal;
        }
        if self.amount > local_coins(ctx).max(0) {
            return fail_code(Code::NoFunds, &[], "Not enough cash.");
        }
        if -self.amount > free_in(&ctx.world, Account::BankVault(self.bank)) {
            return fail_code(Code::NoFunds, &[], "The account does not hold that much.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(purse) = purse_at_branch(ctx, self.bank) else {
            return;
        };
        if self.amount > 0 {
            deposit(&mut ctx.world, purse, self.bank, self.amount);
        } else {
            withdraw(&mut ctx.world, purse, self.bank, -self.amount);
        }
    }
}

/// Picks the private bank that takes the player's income in a nation while they have no company.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetMainBank {
    pub nation: i32,
    pub bank: i32,
}

impl Command for SetMainBank {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let nations = ctx.world.get::<BankState>().reserve.len();
        if !usize::try_from(self.nation).is_ok_and(|n| n < nations) {
            return fail("Unknown nation.");
        }
        let banks = ctx.world.get::<PrivateBanks>();
        if banks.of_nation(self.nation).contains(&self.bank) {
            CommandResult::Ok
        } else {
            fail("That bank is not one of the nation's private banks.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world.get_mut::<PrivateBanks>().player_main_bank[self.nation as usize] = self.bank;
    }
}

/// Sends local coins from the post office here, to be collected at another one of the nation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendMoneyOrder {
    pub to_node: i32,
    pub amount: i64,
}

impl SendMoneyOrder {
    /// The player's purse here and the two ends of the order.
    fn route(&self, ctx: &SimContext) -> (Account, (i32, i32)) {
        let purse = Account::Player(super::support::local_continent(ctx) as i32);
        (purse, (player(ctx).node, self.to_node))
    }
}

impl Command for SendMoneyOrder {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if player(ctx).is_travelling() {
            return fail("There is no post office here.");
        }
        let (purse, ends) = self.route(ctx);
        match check_order(ctx, purse, ends, self.amount) {
            Ok(_) => CommandResult::Ok,
            Err(OrderError::NoAmount) => fail("Amount must be above zero."),
            Err(OrderError::NoPostOffice) => {
                fail("A money order goes from a post office to another one.")
            }
            Err(OrderError::OtherNation) => fail("That post office belongs to another nation."),
            Err(OrderError::NoFunds) => fail_code(Code::NoFunds, &[], "Not enough cash."),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let (purse, (from, to)) = self.route(ctx);
        let sent = send_order(ctx, purse, from, to, self.amount);
        debug_assert_eq!(sent, Ok(()), "validated before");
    }
}

/// Opens a time deposit of local coins at a bank with a branch here, for one of the terms the
/// banks offer; it is paid back only at maturity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenTermDeposit {
    pub bank: i32,
    pub term_weeks: i32,
    pub amount: i64,
}

impl Command for OpenTermDeposit {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.amount <= 0 {
            return fail("Amount must be positive.");
        }
        if let Err(refusal) = purse_at_branch(ctx, self.bank) {
            return refusal;
        }
        if !ctx
            .services
            .database
            .config
            .bank_term_weeks
            .contains(&self.term_weeks)
        {
            return fail("The banks do not offer that term.");
        }
        if self.amount > local_coins(ctx).max(0) {
            return fail_code(Code::NoFunds, &[], "Not enough cash.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(purse) = purse_at_branch(ctx, self.bank) else {
            return;
        };
        let db = Arc::clone(&ctx.services.database);
        open_deposit(
            &mut ctx.world,
            &db.config,
            purse,
            self.bank,
            self.term_weeks,
            self.amount,
        );
    }
}

fn fund_of(ctx: &SimContext, bank: i32) -> Result<usize, CommandResult> {
    ctx.world
        .get::<FundTable>()
        .of_bank(bank)
        .ok_or_else(|| fail("That bank has no fund."))
}

/// Buys units of a bank's fund for up to `coins` local coins, at this week's unit price.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyFundUnits {
    pub bank: i32,
    pub coins: i64,
}

impl Command for BuyFundUnits {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.coins <= 0 {
            return fail("Amount must be positive.");
        }
        if let Err(refusal) = purse_at_branch(ctx, self.bank).and_then(|_| fund_of(ctx, self.bank))
        {
            return refusal;
        }
        if self.coins > local_coins(ctx).max(0) {
            return fail_code(Code::NoFunds, &[], "Not enough cash.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        if let (Ok(purse), Ok(fund)) = (purse_at_branch(ctx, self.bank), fund_of(ctx, self.bank)) {
            subscribe(&mut ctx.world, fund, purse, self.coins);
        }
    }
}

/// Gives units of a bank's fund back; the fund pays what its coins allow this week, after
/// selling holdings, and the rest of the units stay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedeemFundUnits {
    pub bank: i32,
    pub units: i64,
}

impl Command for RedeemFundUnits {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.units <= 0 {
            return fail("Units must be positive.");
        }
        let (purse, fund) =
            match purse_at_branch(ctx, self.bank).and_then(|p| Ok((p, fund_of(ctx, self.bank)?))) {
                Ok(found) => found,
                Err(refusal) => return refusal,
            };
        if self.units > units_held(&ctx.world, fund, purse) {
            return fail_code(Code::NoFunds, &[], "You do not hold that many units.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let (Ok(purse), Ok(fund)) = (purse_at_branch(ctx, self.bank), fund_of(ctx, self.bank))
        else {
            return;
        };
        let units = self.units.min(units_held(&ctx.world, fund, purse));
        let price = ctx.world.get::<FundTable>().price[fund];
        let worth = (i128::from(units) * i128::from(price) / i128::from(Fx::ONE_RAW)) as i64;
        let turn = ctx.turn();
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let db = Arc::clone(&ctx.services.database);
        let r = Refs {
            db: &db,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        raise_coins(&mut ctx.world, &mut offers, (r, turn), fund, worth);
        *ctx.services.get_mut::<BondOffers>() = offers;
        redeem(&mut ctx.world, fund, purse, units);
    }
}

/// Commands the private banks take from a later package of Plan 4a: refused, and nothing changes.
macro_rules! not_offered_yet {
    ($($(#[$doc:meta])* $name:ident { $($field:ident: $ty:ty),* })*) => {
        $($(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: $ty,)*
        }

        impl Command for $name {
            fn validate(&self, _ctx: &SimContext) -> CommandResult {
                fail_code(Code::NotOffered, &[], "The banks do not offer this yet.")
            }

            fn apply(&self, _ctx: &mut SimContext) {}
        })*
    };
}

not_offered_yet! {
    /// Buys a bank's shares from the households.
    BuyBankShare { bank: i32, count: i64 }
    /// Sells a bank's shares to the households.
    SellBankShare { bank: i32, count: i64 }
    /// Sets the policy of a bank the player controls.
    SetBankPolicy { bank: i32, policy: BankPolicy }
}
