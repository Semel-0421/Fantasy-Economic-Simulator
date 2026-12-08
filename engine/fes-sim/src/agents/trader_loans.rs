//! `agents.trader_loans` (C# `TraderLoanSystem`, DEC-092, DEC-098): each week a nation's traders'
//! float pays the interest and a part of each loan, as far as a share of it allows; while it keeps
//! up, households lend part of their spare cash and the bank part of its excess. A float beyond
//! the weeks of trade it needs pays out to the nation's households.
use super::loans::TraderLoans;
use super::money_ledger::{state_excess, transfer_to_nation_households};
use super::purses::PurseState;
use crate::context::SimContext;
use crate::economy::HouseholdCash;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_data::SimulationConfig;

/// C# `FinanceOrder.TraderLoans`.
pub const ORDER: i32 = sim_order::LATE + 29;
const WEEKS_PER_YEAR: i64 = 52;

/// `agents.trader_loans`.
pub struct TraderLoanSystem;

impl System for TraderLoanSystem {
    fn id(&self) -> &'static str {
        "agents.trader_loans"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let config = &ctx.services.database.config;
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        for nation in 0..banks.nation_count(nodes) {
            if repay(&mut ctx.world, config, nation as usize) {
                lend(&mut ctx.world, config, nodes, banks, nation);
            }
            pay_out_excess(&mut ctx.world, config, nation);
        }
        Ok(())
    }
}

/// C# `PayOutExcess`: what traders hold beyond the weeks of trade they need is their income.
fn pay_out_excess(world: &mut WorldState, config: &SimulationConfig, nation: i32) {
    if config.trader_float_keep_weeks <= 0 {
        return;
    }
    let n = nation as usize;
    let purses = world.get::<PurseState>();
    let cash = world.get::<HouseholdCash>();
    let wishes: i64 = purses.nation_nodes[n]
        .iter()
        .map(|&node| cash.desired[node as usize])
        .sum();
    let excess = purses.float[n] - i64::from(config.trader_float_keep_weeks) * wishes;
    if excess <= 0 {
        return;
    }
    let paid = config.trader_float_payout.mul_int(excess);
    transfer_to_nation_households(
        world,
        nation,
        Account::Float(nation),
        paid,
        TransferKind::Dividend,
    );
}

fn due(config: &SimulationConfig, owed: i64, interest: i64) -> i64 {
    interest
        + if owed <= 0 {
            0
        } else {
            (owed / i64::from(config.trader_loan_weeks)).max(1)
        }
}

fn accrue(config: &SimulationConfig, owed: i64, interest: &mut i64) -> i64 {
    *interest += config.trader_loan_interest.mul_int(owed) / WEEKS_PER_YEAR;
    due(config, owed, *interest)
}

/// C# `Pay`: its share of what the float can pay, interest first.
fn pay(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    paid: i64,
    interest: i64,
) -> (i64, i64) {
    let interest = transfer(
        world,
        payer,
        payee,
        paid.min(interest),
        TransferKind::Interest,
    );
    let principal = transfer(world, payer, payee, paid - interest, TransferKind::Repay);
    (principal, interest)
}

/// C# `Repay`: whether the float paid all that fell due.
fn repay(world: &mut WorldState, config: &SimulationConfig, nation: usize) -> bool {
    let nodes = world.get::<PurseState>().nation_nodes[nation].clone();
    let float = world.get::<PurseState>().float[nation];
    let loans = world.get_mut::<TraderLoans>();
    let mut total = 0i64;
    for &node in &nodes {
        let n = node as usize;
        total += accrue(
            config,
            loans.owed_households[n],
            &mut loans.interest_households[n],
        );
    }
    total += accrue(
        config,
        loans.owed_bank[nation],
        &mut loans.interest_bank[nation],
    );
    if total <= 0 {
        return true;
    }
    let free = total
        .min(config.trader_loan_repay_share.mul_int(float.max(0)))
        .min(float.max(0));
    let payer = Account::Float(nation as i32);
    for &node in &nodes {
        let n = node as usize;
        let loans = world.get::<TraderLoans>();
        let interest = loans.interest_households[n];
        let want = due(config, loans.owed_households[n], interest).wrapping_mul(free) / total;
        let (principal, interest) = pay(world, payer, Account::Households(node), want, interest);
        let loans = world.get_mut::<TraderLoans>();
        loans.owed_households[n] -= principal;
        loans.interest_households[n] -= interest;
        world.get_mut::<HouseholdCash>().saved_year[n] -= principal;
    }
    let loans = world.get::<TraderLoans>();
    let interest = loans.interest_bank[nation];
    let want = due(config, loans.owed_bank[nation], interest).wrapping_mul(free) / total;
    let (principal, interest) = pay(
        world,
        payer,
        Account::BankReserve(nation as i32),
        want,
        interest,
    );
    let loans = world.get_mut::<TraderLoans>();
    loans.owed_bank[nation] -= principal;
    loans.interest_bank[nation] -= interest;
    free >= total
}

/// C# `Lend`.
fn lend(
    world: &mut WorldState,
    config: &SimulationConfig,
    nodes: &NodeTable,
    banks: &NodeBanks,
    nation: i32,
) {
    let n = nation as usize;
    if config.trader_loan_share.raw() > 0 {
        let members = world.get::<PurseState>().nation_nodes[n].clone();
        for node in members {
            let i = node as usize;
            let cash = world.get::<HouseholdCash>();
            let spare = cash.cash[i] - i64::from(config.trader_loan_keep_weeks) * cash.desired[i];
            let lent = transfer(
                world,
                Account::Households(node),
                Account::Float(nation),
                config.trader_loan_share.mul_int(spare.max(0)),
                TransferKind::Loan,
            );
            world.get_mut::<HouseholdCash>().saved_year[i] += lent;
            world.get_mut::<TraderLoans>().owed_households[i] += lent;
        }
    }
    if config.trader_bank_loan_share.raw() > 0 {
        let excess = state_excess(world, nodes, banks, config, nation).max(0);
        let lent = transfer(
            world,
            Account::BankReserve(nation),
            Account::Float(nation),
            config.trader_bank_loan_share.mul_int(excess),
            TransferKind::Loan,
        );
        world.get_mut::<TraderLoans>().owed_bank[n] += lent;
    }
}
