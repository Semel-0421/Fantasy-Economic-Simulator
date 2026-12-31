//! What a member brings to its company, and the end of its account (design 5.3, "At entry").
use super::assets::row_assets;
use super::{Liability, Stake, StakeForm, WorkingAccount};
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::hiring::valuation::{
    round_half_away, row_transfer_values, SCALE,
};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::CurrencyState;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::SimContext;

/// A trading company or a carrier; direct hires of other groups are no partnership.
pub(crate) fn is_partnership(world: &WorldState, group: i32) -> bool {
    let kinds = &world.get::<GroupTable>().kind;
    let kind = usize::try_from(group).ok().and_then(|at| kinds.get(at));
    matches!(kind, Some(&(KIND_CARRIER | KIND_TRADING_COMPANY)))
}

/// Raw book value of the row's property less its debts, in the currency of its home.
fn book_raw(ctx: &SimContext, row: i32) -> Option<i128> {
    let group = ctx.world.get::<AgentTable>().group[row as usize];
    let currency = home_currency(ctx, row);
    row_transfer_values(ctx, row, group, currency).map(|values| values.book.raw())
}

/// Whether the row brings at least what it owes. Other groups take any row.
pub(crate) fn may_enter(ctx: &SimContext, row: i32, company: i32) -> bool {
    !is_partnership(&ctx.world, company) || brings_something(ctx, row)
}

/// `may_enter` for a company that does not exist yet.
pub(crate) fn brings_something(ctx: &SimContext, row: i32) -> bool {
    book_raw(ctx, row).is_some_and(|book| book >= 0)
}

/// Read before any coin of the founding moves.
pub(crate) fn brought(ctx: &SimContext, row: i32) -> i64 {
    let book = book_raw(ctx, row).map_or(0, |raw| round_half_away(raw, SCALE));
    i64::try_from(book).expect("a book value fits coins")
}

/// The row founds the company with what it `brought`, in the currency of its home, less the claim
/// of its former owner.
pub(crate) fn found_partner(ctx: &mut SimContext, row: i32, company: i32, brought: i64) {
    let currency = company_currency(ctx, company);
    let claims = &ctx
        .world
        .get::<ContractTable>()
        .intermediation
        .spin_off_claims;
    let rates = ctx.world.get::<CurrencyState>();
    let convert = |coins, from| rates.convert(coins, from as usize, currency as usize);
    let claimed = claims.get(&company).map_or(0, |claim| {
        convert(claim.outstanding_principal, claim.currency)
    });
    let base = (convert(brought, home_currency(ctx, row)) - claimed).max(0);
    let stake = Stake {
        company,
        stake: base,
        base,
        owed: 0,
        currency,
        liability: Liability::Unlimited,
    };
    let book = &mut ctx.world.get_mut::<ContractTable>().partnership;
    book.forms.entry(company).or_insert(StakeForm::Closed);
    book.stakes.insert(row, stake);
    open_account(ctx, row, company);
}

/// A member without a stake: the price for it went to its former owner.
pub(crate) fn enter_hire(ctx: &mut SimContext, row: i32, company: i32) {
    let book = &ctx.world.get::<ContractTable>().partnership;
    if !is_partnership(&ctx.world, company)
        || payroll_employer(&ctx.world, row) != Some(company)
        || book.accounts.contains_key(&row)
    {
        return;
    }
    let book = &mut ctx.world.get_mut::<ContractTable>().partnership;
    book.forms.entry(company).or_insert(StakeForm::Closed);
    open_account(ctx, row, company);
}

/// The coins and lots the row keeps are the company's capital from now on.
fn open_account(ctx: &mut SimContext, row: i32, company: i32) {
    let assets = row_assets(&ctx.world, ctx.services.get::<NodeTable>(), &[], row);
    let carrier = ctx.world.get::<GroupTable>().kind[company as usize] == KIND_CARRIER;
    let exits = &ctx.services.database.config.merchant_exits;
    let account = WorkingAccount {
        company,
        capital: (assets.coins + assets.lots_at_cost - assets.own_debts).max(0),
        own: 0,
        held: 0,
        lost: 0,
        share: exits.profit_share(carrier),
        currency: home_currency(ctx, row),
        since: ctx.turn(),
        stalled: 0,
        idle: 0,
    };
    let book = &mut ctx.world.get_mut::<ContractTable>().partnership;
    book.accounts.insert(row, account);
}

/// The row's account and stake end.
pub(crate) fn leave_book(world: &mut WorldState, row: i32) {
    let book = &mut world.get_mut::<ContractTable>().partnership;
    book.accounts.remove(&row);
    book.stakes.remove(&row);
}

fn home_currency(ctx: &SimContext, row: i32) -> i32 {
    let home = ctx.world.get::<AgentTable>().home[row as usize];
    node_currency(ctx.services.get::<NodeTable>(), home)
}

fn company_currency(ctx: &SimContext, company: i32) -> i32 {
    let node = ctx.world.get::<GroupTable>().node[company as usize];
    node_currency(ctx.services.get::<NodeTable>(), node)
}

#[cfg(test)]
#[path = "entry_tests.rs"]
mod tests;
