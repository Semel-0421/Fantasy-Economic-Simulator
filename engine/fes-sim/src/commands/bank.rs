//! The player's banking (C# `BankCommands.cs`).
use super::support::{
    branch, fail, fail_code, free_deposit, is_at, local_coins, local_continent, nodes, player,
    player_has_company, refs,
};
use crate::agents::balance_sheet::credit_limit_at;
use crate::agents::bank_system::{interest, LoanRepaid};
use crate::agents::banks::{
    pay_from_deposit, pay_into_deposit, AuctionTable, BankState, LoanTable,
};
use crate::agents::facilities::FacilityTable;
use crate::agents::finance::FinanceState;
use crate::agents::private_banks::lender::{
    has_the_rest, lendable, loan_rate, pay_out_loan, reduce_loan, take_repayment, LenderId,
};
use crate::commands::{Command, CommandResult, RejectCode as Code};
use crate::context::SimContext;
use crate::economy::CurrencyState;
use crate::stats::bond_evidence::record_player_loan;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::NodeBanks;

/// The player borrowed from a bank (C# `LoanTaken`); `nation_node` is the lender's nation node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoanTaken {
    pub nation_node: i32,
    pub amount: i64,
    pub balance: i64,
    pub weekly_payment: i64,
}

/// Coins changed at an international bank (C# `CoinsExchanged`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CoinsExchanged {
    pub from_continent: i32,
    pub to_continent: i32,
    pub paid: i64,
    pub received: i64,
    pub fee: i64,
}

/// The player's loan from `lender`, if any (C# `LoanTable.Find`).
pub fn find_loan(loans: &LoanTable, lender: LenderId) -> Option<usize> {
    (0..loans.count()).find(|&r| loans.lender[r] == lender.0)
}

/// The nation of a lender with a branch where the player is. The national bank serves only a
/// company.
fn lender_branch(ctx: &SimContext, lender: LenderId) -> Result<usize, CommandResult> {
    let nation = match lender.group() {
        Some(_) => branch(ctx).map_err(fail)?,
        None => company_branch(ctx)?,
    };
    if lender.nation(&ctx.world) == nation as i32 {
        Ok(nation)
    } else {
        Err(fail("There is no branch of that bank here."))
    }
}

/// C# `AuctionTable.Find`.
pub fn find_auction(auctions: &AuctionTable, facility: i32) -> Option<usize> {
    (0..auctions.count()).find(|&r| auctions.facility[r] == facility)
}

fn nation_node(ctx: &SimContext, nation: usize) -> i32 {
    ctx.services
        .get::<NodeBanks>()
        .nation_node(nodes(ctx), nation as i32)
}

/// The nation of the national-bank branch the player is at, which serves companies alone.
fn company_branch(ctx: &SimContext) -> Result<usize, CommandResult> {
    let nation = branch(ctx).map_err(fail)?;
    if player_has_company(&ctx.world) {
        Ok(nation)
    } else {
        Err(fail_code(
            Code::NeedsCompany,
            &[],
            "The national bank serves only a company.",
        ))
    }
}

/// Pays local coins into (positive) or takes them out of (negative) the account at the branch
/// the player is at (C# `BankTransferCommand`, DEC-044).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankTransfer {
    pub amount: i64,
}

impl Command for BankTransfer {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.amount == 0 || self.amount == i64::MIN {
            return fail("Amount must not be zero.");
        }
        let nation = match company_branch(ctx) {
            Ok(n) => n,
            Err(refusal) => return refusal,
        };
        if self.amount > 0 {
            return if local_coins(ctx) >= self.amount {
                CommandResult::Ok
            } else {
                fail_code(Code::NoFunds, &[], "Not enough cash.")
            };
        }
        // Open purchases have first call on the deposit.
        let deposit = free_deposit(ctx, nation);
        if deposit < -self.amount {
            return fail_code(Code::NoFunds, &[], "The account does not hold that much.");
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(nation) = branch(ctx) else { return };
        let (nation, player) = (nation as i32, Account::Player(local_continent(ctx) as i32));
        let (world, amount) = (&mut ctx.world, self.amount);
        if amount > 0 {
            pay_into_deposit(world, nation, player, amount, TransferKind::Deposit);
        } else {
            pay_from_deposit(world, nation, player, -amount, TransferKind::Withdraw);
        }
    }
}

/// Changes coins at the international bank of the player's continent (C# `ExchangeCommand`,
/// DEC-031, DEC-036, DEC-061).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchange {
    pub from_continent: i32,
    pub to_continent: i32,
    pub amount: i64,
}

impl Exchange {
    /// Coins received and the fee.
    fn quote(&self, ctx: &SimContext) -> (i64, i64) {
        let gross = ctx.world.get::<CurrencyState>().convert(
            self.amount,
            self.from_continent as usize,
            self.to_continent as usize,
        );
        let fee = ctx.services.database.config.exchange_fee.mul_int(gross);
        (gross - fee, fee)
    }
}

impl Command for Exchange {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let p = player(ctx);
        let continents = p.coins.len() as i32;
        let (from, to) = (self.from_continent, self.to_continent);
        if from < 0 || from >= continents || to < 0 || to >= continents || from == to {
            return fail("Pick two different currencies.");
        }
        if self.amount <= 0 {
            return fail("Amount must be positive.");
        }
        if p.is_travelling()
            || !ctx
                .services
                .get::<NodeBanks>()
                .is_international_bank(nodes(ctx), p.node)
        {
            return fail("Coins are exchanged only at an international bank.");
        }
        let local = local_continent(ctx) as i32;
        if from != local && to != local {
            return fail("This bank changes only its own continent's coin.");
        }
        if p.coins[from as usize] < self.amount {
            return fail("Not enough coins.");
        }
        let (received, _) = self.quote(ctx);
        if received <= 0 {
            return fail("The amount is too small to exchange.");
        }
        if ctx.world.get::<BankState>().international_reserve[to as usize] >= received {
            CommandResult::Ok
        } else {
            fail("The international banks hold too few of those coins now.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let (received, fee) = self.quote(ctx);
        let (from, to) = (self.from_continent, self.to_continent);
        let first = ctx.world.journal.records().len();
        transfer(
            &mut ctx.world,
            Account::Player(from),
            Account::InternationalReserve(from),
            self.amount,
            TransferKind::Transfer,
        );
        let received = transfer(
            &mut ctx.world,
            Account::InternationalReserve(to),
            Account::Player(to),
            received,
            TransferKind::Transfer,
        );
        ctx.world.journal.link_foreign(from, to, first);
        ctx.events.publish(CoinsExchanged {
            from_continent: self.from_continent,
            to_continent: self.to_continent,
            paid: self.amount,
            received,
            fee,
        });
    }
}

/// Why `lender` lends the player nothing now, whatever the amount: no branch of it where the
/// player stands (travelling included), its loan still open, or a credit crunch.
pub fn loan_refusal(ctx: &SimContext, lender: LenderId) -> Result<(), CommandResult> {
    let nation = lender_branch(ctx, lender)?;
    if find_loan(ctx.world.get::<LoanTable>(), lender).is_some() {
        return Err(fail("This bank's loan is not repaid yet."));
    }
    if ctx.world.get::<FinanceState>().event_of(nation)
        == crate::agents::finance::event_kind::CREDIT_CRUNCH
    {
        return Err(fail("A credit crunch: the bank makes no new loans."));
    }
    Ok(())
}

/// Borrows from a lender with a branch where the player is (C# `TakeLoanCommand`, DEC-037,
/// DEC-046).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeLoan {
    /// A `LenderId`.
    pub lender: i32,
    pub amount: i64,
}

impl TakeLoan {
    fn in_the_bank(&self, ctx: &SimContext, last_week: Option<i32>) -> bool {
        let (world, lender) = (&ctx.world, LenderId(self.lender));
        let config = &ctx.services.database.config;
        lendable(world, refs(ctx), lender, last_week) >= self.amount
            && has_the_rest(world, config, lender, last_week, self.amount)
    }
}

impl Command for TakeLoan {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.amount <= 0 {
            return fail("Amount must be positive.");
        }
        let lender = LenderId(self.lender);
        if let Err(refusal) = loan_refusal(ctx, lender) {
            return refusal;
        }
        let last_week = Some(ctx.turn() + ctx.services.database.config.loan_term_weeks);
        if !self.in_the_bank(ctx, last_week) {
            return fail("The bank has no coins left to lend.");
        }
        let continent = local_continent(ctx) as i32;
        if credit_limit_at(&ctx.world, refs(ctx), continent, lender) >= self.amount {
            CommandResult::Ok
        } else {
            fail("Not enough collateral.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let lender = LenderId(self.lender);
        let Ok(nation) = lender_branch(ctx, lender) else {
            return;
        };
        let db = std::sync::Arc::clone(&ctx.services.database);
        let term = db.config.loan_term_weeks;
        let last_week = Some(ctx.turn() + term);
        if !self.in_the_bank(ctx, last_week) {
            return;
        }
        let rate = loan_rate(&ctx.world, lender);
        let interest = interest(rate, self.amount, term);
        let player = Account::Player(local_continent(ctx) as i32);
        let money = (self.amount, interest);
        let owed = pay_out_loan(&mut ctx.world, &db.config, lender, player, money, last_week);
        let weekly = (owed.balance + i64::from(term) - 1) / i64::from(term);
        let loans = ctx.world.get_mut::<LoanTable>();
        loans.add(self.lender, owed.balance, weekly);
        *loans.interest.last_mut().expect("the new loan") = interest;
        *loans.rate.last_mut().expect("the new loan") = rate;
        *loans.capital_part.last_mut().expect("the new loan") = owed.capital_part;
        let (world, nation) = (&mut ctx.world, nation as i32);
        record_player_loan(world, nation, self.amount, interest, 0, 0);
        let nation_node = nation_node(ctx, nation as usize);
        ctx.events.publish(LoanTaken {
            nation_node,
            amount: self.amount,
            balance: owed.balance,
            weekly_payment: weekly,
        });
    }
}

/// The repayment made by the player's order, before any subsequent debt service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerLoanPayment {
    pub lender: i32,
    pub continent: i32,
    pub requested: i64,
    pub before: i64,
    pub paid: i64,
    pub after: i64,
}

/// Pays off part or all of the loan of a lender with a branch here (C# `RepayLoanCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepayLoan {
    /// A `LenderId`.
    pub lender: i32,
    pub amount: i64,
}

impl Command for RepayLoan {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.amount <= 0 {
            return fail("Amount must be positive.");
        }
        let lender = LenderId(self.lender);
        if let Err(refusal) = lender_branch(ctx, lender) {
            return refusal;
        }
        if find_loan(ctx.world.get::<LoanTable>(), lender).is_none() {
            return fail("No loan with this bank.");
        }
        if local_coins(ctx) >= self.amount {
            CommandResult::Ok
        } else {
            fail("Not enough cash.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let lender = LenderId(self.lender);
        let Ok(nation) = lender_branch(ctx, lender) else {
            return;
        };
        let loans = ctx.world.get::<LoanTable>();
        let Some(r) = find_loan(loans, lender) else {
            return;
        };
        let owed = loans.owed(r);
        let continent = local_continent(ctx) as i32;
        let player = Account::Player(continent);
        let paid = take_repayment(&mut ctx.world, owed, player, self.amount);
        let db = std::sync::Arc::clone(&ctx.services.database);
        reduce_loan::<LoanTable>(&mut ctx.world, &db.config, r, paid);
        let loans = ctx.world.get_mut::<LoanTable>();
        if loans.due[r] == 0 {
            loans.overdue_weeks[r] = 0;
        }
        let left = loans.balance[r];
        ctx.events.publish(PlayerLoanPayment {
            lender: self.lender,
            continent,
            requested: self.amount,
            before: owed.balance,
            paid: paid.balance,
            after: left,
        });
        record_player_loan(&mut ctx.world, nation as i32, 0, 0, paid.balance, 0);
        if left > 0 {
            return;
        }
        crate::agents::banks::retire_player_loan(&mut ctx.world, r);
        let nation_node = nation_node(ctx, nation);
        let turn = ctx.turn();
        ctx.events.publish(LoanRepaid { nation_node, turn });
    }
}

/// Bids for a seized facility at auction (C# `BidCommand`, DEC-039).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bid {
    pub facility: i32,
    pub amount: i64,
}

impl Command for Bid {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let auctions = ctx.world.get::<AuctionTable>();
        let Some(a) = find_auction(auctions, self.facility) else {
            return fail("That facility is not up for auction.");
        };
        if !is_at(
            ctx,
            ctx.world.get::<FacilityTable>().node[self.facility as usize],
        ) {
            return fail("The player is not at the facility.");
        }
        let config = &ctx.services.database.config;
        if self.amount < auctions.reserve_at(a, config, ctx.turn()) {
            return fail("The bid is below the reserve price.");
        }
        if self.amount > auctions.player_bid[a] {
            CommandResult::Ok
        } else {
            fail("The bid must beat the current one.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let auctions = ctx.world.get_mut::<AuctionTable>();
        if let Some(a) = find_auction(auctions, self.facility) {
            auctions.player_bid[a] = self.amount;
        }
    }
}
