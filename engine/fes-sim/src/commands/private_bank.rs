//! The player at the private banks (Plan 4a).
use super::securities::trade_started;
use super::support::{
    fail, fail_code, local_coins, nodes, player, player_has_company, short_margin,
};
use crate::agents::asset_prices::Refs;
use crate::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use crate::agents::banks::BankState;
use crate::agents::companies::shares::{self, trade};
use crate::agents::credit::BondOffers;
use crate::agents::private_banks::deposits::{
    deposit, free_in, route_player_payment, withdraw, MAIN_NATIONAL,
};
use crate::agents::private_banks::fund::{
    fund_holder, raise_coins, redeem_counted, subscribe, units_for, units_held, worth_of, FundTable,
};
use crate::agents::private_banks::postal::{check_order, send_order, OrderError};
use crate::agents::private_banks::shares::{
    buy_from_households, controller_is_player, cost_of, households_offer, proceeds_of, share_price,
    BankShareTable,
};
use crate::agents::private_banks::term::open_deposit;
use crate::agents::private_banks::{BankPolicy, PrivateBanks};
use crate::agents::securities::AssetMarkets;
use crate::agents::share_capital::{with_desk, ShareIssuer};
use crate::agents::share_income::{with_income, Holding};
use crate::agents::trade_place::{bring_across, far_purchase_check, trade_place, TradePlace};
use crate::commands::{Command, CommandResult, RejectCode as Code};
use crate::context::SimContext;
use crate::stats::Account;
use crate::stats::TransferKind;
use crate::world::{NodeBanks, NodeTable};
use std::sync::Arc;

/// The player's purse in the coin of a bank's nation, if the player stands at a branch of it.
pub(super) fn purse_at_branch(ctx: &SimContext, bank: i32) -> Result<Account, CommandResult> {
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

/// Where the player may trade a bank's shares (DEC-152: any branch of its continent, or a
/// unified exchange), and the purse in its coin.
fn bank_share_place(ctx: &SimContext, bank: i32) -> Result<(TradePlace, Account), CommandResult> {
    let nation = ctx.world.get::<PrivateBanks>().nation_of(bank);
    if nation < 0 {
        return Err(fail("Unknown bank."));
    }
    let continent = ctx.world.get::<AssetMarkets>().nation_continent[nation as usize];
    Ok((trade_place(ctx, continent)?, Account::Player(continent)))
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
        let free = free_in(&ctx.world, Account::BankVault(self.bank));
        if -self.amount > free {
            return fail_code(Code::NoFunds, &[], "The account does not hold that much.");
        }
        let share = ctx.services.database.config.short_open_share;
        if self.amount < 0 && free + self.amount < short_margin(ctx, self.bank as usize, share) {
            return fail("The deposit holds the margin on short sales.");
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

/// Picks the player's dealing account in a nation (Change C): a private bank's vault or fund, or
/// the national custody with a company.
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
        if self.bank == MAIN_NATIONAL {
            return if player_has_company(&ctx.world) {
                CommandResult::Ok
            } else {
                fail("The national bank serves only a company.")
            };
        }
        let [postal, trade] = ctx.world.get::<PrivateBanks>().of_nation(self.nation);
        if [postal, trade, fund_holder(postal), fund_holder(trade)].contains(&self.bank) {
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
        let fund = fund_of(ctx, self.bank).unwrap_or_default();
        if units_for(self.coins, ctx.world.get::<FundTable>().price[fund]) <= 0 {
            return fail("That does not buy a whole unit.");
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
        if worth_of(self.units, ctx.world.get::<FundTable>().price[fund]) <= 0 {
            return fail("Those units are worth no coin.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let (Ok(purse), Ok(fund)) = (purse_at_branch(ctx, self.bank), fund_of(ctx, self.bank))
        else {
            return;
        };
        let units = self.units.min(units_held(&ctx.world, fund, purse));
        let worth = worth_of(units, ctx.world.get::<FundTable>().price[fund]);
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
        let redeemed = redeem_counted(&mut ctx.world, fund, purse, units);
        if let Some(event) = redeemed.short(self.bank, false, turn) {
            ctx.events.publish(event);
        }
    }
}

/// Runs `f` with the static tables of a price rule.
fn with_refs<R>(ctx: &SimContext, f: impl FnOnce(Refs) -> R) -> R {
    f(Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    })
}

/// Buys a bank's shares from the nation's households at a branch, at the price with the premium,
/// rounded up (rules O1, N7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyBankShare {
    pub bank: i32,
    pub count: i64,
}

impl Command for BuyBankShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        let place = match bank_share_place(ctx, self.bank) {
            Ok((place, _)) => place,
            Err(refusal) => return refusal,
        };
        let banks = ctx.world.get::<PrivateBanks>();
        let table = ctx.world.get::<BankShareTable>();
        let nation = banks.nation_of(self.bank);
        if self.count > table.held(self.bank, households_holder(nation)) {
            return fail("The households do not hold that many shares.");
        }
        let held = table.held(self.bank, PLAYER_HOLDER) + self.count;
        if banks.postal.contains(&self.bank)
            && held * 2 > banks.shares_outstanding[self.bank as usize]
        {
            return fail("No one may hold more than half of the postal bank.");
        }
        let cost = with_refs(ctx, |r| {
            cost_of(share_price(&ctx.world, r, self.bank), self.count)
        });
        if let Err(refusal) = far_purchase_check(ctx, place, cost) {
            return refusal;
        }
        if place == TradePlace::Local && cost > local_coins(ctx).max(0) {
            return fail_code(Code::NoFunds, &[], "Not enough cash.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((place, purse)) = bank_share_place(ctx, self.bank) else {
            return;
        };
        let db = Arc::clone(&ctx.services.database);
        if let TradePlace::Unified { home, far } = place {
            let cost = with_refs(ctx, |r| {
                cost_of(share_price(&ctx.world, r, self.bank), self.count)
            });
            if !bring_across(&mut ctx.world, &db.config, (home, far), cost) {
                return;
            }
        }
        let r = Refs {
            db: &db,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        let cost = buy_from_households(&mut ctx.world, r, self.bank, self.count, purse);
        let bank = self.bank;
        with_income(&mut ctx.world, |s| s.opened(Holding::Bank(bank), cost));
        trade_started(ctx, purse_continent(purse));
    }
}

/// The player's purse and the quote at the branch that lists the company.
fn company_quote(
    ctx: &SimContext,
    company: i32,
    count: i64,
) -> Result<(TradePlace, Account, i64), CommandResult> {
    if count <= 0 {
        return Err(fail("Count must be positive."));
    }
    let Some(price) = shares::share_price(&ctx.world, &ctx.services, company) else {
        return Err(fail("This company is not traded."));
    };
    let country = shares::nation(&ctx.world, company);
    let continent = ctx.world.get::<AssetMarkets>().nation_continent[country as usize];
    Ok((
        trade_place(ctx, continent)?,
        Account::Player(continent),
        price,
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyCompanyShare {
    pub company: i32,
    pub count: i64,
}

impl Command for BuyCompanyShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let (place, _, price) = match company_quote(ctx, self.company, self.count) {
            Ok(q) => q,
            Err(reason) => return reason,
        };
        if trade::sellers(&ctx.world, self.company, self.count).is_none() {
            return fail("The households and funds do not hold that many shares.");
        }
        let Some(cost) = price.checked_mul(self.count) else {
            return fail("The order is too large.");
        };
        if let Err(refusal) = far_purchase_check(ctx, place, cost) {
            return refusal;
        }
        if place == TradePlace::Local && cost > local_coins(ctx).max(0) {
            return fail_code(Code::NoFunds, &[], "Not enough cash.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((place, purse, price)) = company_quote(ctx, self.company, self.count) else {
            return;
        };
        let Some(parts) = trade::sellers(&ctx.world, self.company, self.count) else {
            return;
        };
        let Some(cost) = price.checked_mul(self.count) else {
            return;
        };
        if let TradePlace::Unified { home, far } = place {
            if !bring_across(
                &mut ctx.world,
                &ctx.services.database.config,
                (home, far),
                cost,
            ) {
                return;
            }
        } else if local_coins(ctx) < cost {
            return;
        }
        trade::buy(&mut ctx.world, self.company, purse, price, parts);
        with_income(&mut ctx.world, |s| {
            s.opened(Holding::Company(self.company), cost)
        });
        trade_started(ctx, purse_continent(purse));
    }
}

/// The player's exact bank or company share fill and the destination of the proceeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerEquitySale {
    /// With `issuer`, a `ShareIssuer::code`.
    pub issuer_kind: u8,
    pub issuer: i32,
    pub requested: i64,
    pub filled: i64,
    pub continent: i32,
    pub coins: i64,
    pub account: Account,
    pub credited: i64,
    /// (Bank, units, coins) purchased by the player's automatic fund subscription.
    pub fund: Option<(i32, i64, i64)>,
}

fn settle_sale(
    ctx: &mut SimContext,
    (place, purse): (TradePlace, Account),
    issuer: ShareIssuer,
    nation: i32,
    requested: i64,
    filled: i64,
    coins: i64,
) {
    let (account, credited, fund) = if coins > 0 && matches!(place, TradePlace::Unified { .. }) {
        route_player_payment(&mut ctx.world, nation, purse, coins, TransferKind::Transfer)
    } else {
        (purse, coins, None)
    };
    let (issuer_kind, issuer) = issuer.code();
    ctx.events.publish(PlayerEquitySale {
        issuer_kind,
        issuer,
        requested,
        filled,
        continent: purse_continent(purse),
        coins,
        account,
        credited,
        fund,
    });
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellCompanyShare {
    pub company: i32,
    pub count: i64,
}

impl Command for SellCompanyShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let (_, purse, _) = match company_quote(ctx, self.company, self.count) {
            Ok(q) => q,
            Err(reason) => return reason,
        };
        if self.count
            > ctx
                .world
                .get::<shares::CompanyShareTable>()
                .held(self.company, PLAYER_HOLDER)
        {
            return fail_code(Code::NoFunds, &[], "You do not hold that many shares.");
        }
        if !trade::has_buyer(ctx, self.company, purse) {
            return fail("No one here buys the shares this week.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((place, purse, _)) = company_quote(ctx, self.company, self.count) else {
            return;
        };
        let held = |ctx: &SimContext| {
            ctx.world
                .get::<shares::CompanyShareTable>()
                .held(self.company, PLAYER_HOLDER)
        };
        let before = held(ctx);
        let coins = with_desk(ctx, |d| {
            trade::sell(
                d.world,
                d.offers,
                (d.r, d.turn),
                self.company,
                (PLAYER_HOLDER, purse),
                self.count,
                1,
            )
        });
        let filled = before - held(ctx);
        if coins > 0 {
            trade_started(ctx, purse_continent(purse));
        }
        let nation = shares::nation(&ctx.world, self.company);
        settle_sale(
            ctx,
            (place, purse),
            ShareIssuer::Company(self.company),
            nation,
            self.count,
            filled,
            coins,
        );
    }
}

fn purse_continent(purse: Account) -> i32 {
    match purse {
        Account::Player(continent) => continent,
        _ => -1,
    }
}

/// Sells a bank's shares to the nation's households at a branch, as far as their idle money goes
/// this week; the rest stays the player's (rule O1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellBankShare {
    pub bank: i32,
    pub count: i64,
}

impl Command for SellBankShare {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.count <= 0 {
            return fail("Count must be positive.");
        }
        if let Err(refusal) = bank_share_place(ctx, self.bank) {
            return refusal;
        }
        let table = ctx.world.get::<BankShareTable>();
        if self.count > table.held(self.bank, PLAYER_HOLDER) {
            return fail_code(Code::NoFunds, &[], "You do not hold that many shares.");
        }
        let nation = ctx.world.get::<PrivateBanks>().nation_of(self.bank);
        let config = &ctx.services.database.config;
        let offers = ctx.services.get::<BondOffers>();
        let offered = households_offer(&ctx.world, config, offers, ctx.turn(), nation);
        let price = with_refs(ctx, |r| share_price(&ctx.world, r, self.bank));
        if price.raw() <= 0 || proceeds_of(price, 1) > offered {
            return fail("No one here buys the shares this week.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok((place, purse)) = bank_share_place(ctx, self.bank) else {
            return;
        };
        let before = purse.spendable(&ctx.world).unwrap_or(0);
        let held = ctx
            .world
            .get::<BankShareTable>()
            .held(self.bank, PLAYER_HOLDER);
        let sold = with_desk(ctx, |desk| {
            desk.sell_to_households(self.bank, self.count, purse)
        });
        // M4: at a unified exchange the proceeds go on to the player's account in the bank's nation.
        let proceeds = purse.spendable(&ctx.world).unwrap_or(0) - before;
        let bank = self.bank;
        let nation = ctx.world.get::<PrivateBanks>().nation_of(bank);
        // A share sold below one coin is still a trade (tax basis, licence clock).
        if sold > 0 {
            trade_started(ctx, purse_continent(purse));
            with_income(&mut ctx.world, |s| {
                s.closed(Holding::Bank(bank), sold, held, proceeds, nation);
            });
        }
        settle_sale(
            ctx,
            (place, purse),
            ShareIssuer::Bank(bank),
            nation,
            self.count,
            sold,
            proceeds,
        );
    }
}

/// Sets the policy of a trade bank the player controls, within the bounds (rules O4, N7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetBankPolicy {
    pub bank: i32,
    pub policy: BankPolicy,
}

impl Command for SetBankPolicy {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let banks = ctx.world.get::<PrivateBanks>();
        if !banks.trade.contains(&self.bank) {
            return fail("Only a trade bank takes a policy from its owner.");
        }
        if !controller_is_player(&ctx.world, self.bank) {
            return fail("You do not hold more than half of the bank.");
        }
        if !self.policy.in_bounds() {
            return fail("The policy is outside the bounds.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        ctx.world.get_mut::<PrivateBanks>().policy[self.bank as usize] = self.policy;
    }
}
