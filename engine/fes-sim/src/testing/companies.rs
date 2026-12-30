//! Founded companies for tests.
use crate::agents::companies::founding::{self, Founder};
use crate::agents::companies::{
    freeze, week, Companies, Company, CompanyKind, CompanyState, Member,
};
use crate::agents::groups::{KIND_COMPANY, KIND_STOPPED_COMPANY};
use crate::agents::GroupTable;
use crate::stats::{record_goods, Account, GoodsRecord, Journal, Record};
use crate::world::WorldState;
use crate::SimContext;

pub use crate::agents::companies::freeze::Looked;

pub fn year_of_works(ctx: &mut SimContext) {
    crate::agents::local_rule::year_of_works(ctx);
}

pub fn kind_for(
    world: &WorldState,
    holders: &[Account],
    guild: bool,
) -> (
    CompanyKind,
    Vec<crate::agents::intermediation::partnership::Liability>,
) {
    let founders: Vec<_> = holders
        .iter()
        .map(|&purse| Founder { purse, spare: 0 })
        .collect();
    founding::kind_for(world, &founders, guild)
}

pub fn candidates(ctx: &SimContext, node: i32) -> Vec<(Account, i64)> {
    use crate::agents::companies::founding::Candidates;
    Candidates::of(&ctx.world, &ctx.services)
        .at(&ctx.world, &ctx.services, node)
        .into_iter()
        .map(|f| (f.purse, f.spare))
        .collect()
}

pub fn enter(world: &mut WorldState, group: i32, company: Company) {
    world.get_mut::<Companies>().insert(group, company);
}

/// Its entry, to be changed at will.
pub fn entry_mut(world: &mut WorldState, group: i32) -> &mut Company {
    let entry = world.get_mut::<Companies>().get_mut(group);
    entry.expect("a founded company")
}

/// How a founded company can stand: its state, and whether it owes something late.
pub type Standing = (CompanyState, bool);

/// Makes `group` a founded company, without owners if it was none, that stands so.
pub fn stand(world: &mut WorldState, group: i32, (state, behind): Standing) {
    if world.get::<Companies>().get(group).is_none() {
        enter(world, group, open(CompanyKind::General, Vec::new()));
    }
    let since = if state == CompanyState::Open { -1 } else { 0 };
    set_state(world, group, state, since);
    entry_mut(world, group).behind = behind;
}

pub fn open(kind: CompanyKind, members: Vec<Member>) -> Company {
    Company::open(kind, members)
}

/// The book and the row say the same; nothing else happens as at a true stop.
pub fn set_state(world: &mut WorldState, group: i32, state: CompanyState, since: i32) {
    let entry = entry_mut(world, group);
    (entry.state, entry.since) = (state, since);
    world.get_mut::<GroupTable>().kind[group as usize] = match state {
        CompanyState::Open => KIND_COMPANY,
        CompanyState::WindingUp | CompanyState::Bankrupt => KIND_STOPPED_COMPANY,
    };
}

/// A true stop, with all that it does at once.
pub fn stop(ctx: &mut SimContext, group: i32, state: CompanyState) {
    week::stop(ctx, group, state);
}

/// Whether the last closed quarter of bonds, deposits and loans shows what stands now and adds up.
pub fn bond_evidence_agrees(world: &WorldState) -> bool {
    crate::stats::bond_evidence::last_quarter_agrees(world)
}

/// Looks for payments of this turn that a bankrupt company may not make; panics at one.
pub fn check_freeze(world: &WorldState, from: Looked) -> Looked {
    freeze::check(world, from)
}

/// Notes a sale of this turn from which the shop withholds `tax`; no coin moves.
pub fn withhold(world: &mut WorldState, seller: Account, buyer: Account, tax: i64) {
    let sale = GoodsRecord {
        seller,
        buyer,
        good: 0,
        qty: 1,
        value: tax,
        turn: 0,
    };
    record_goods(world, sale);
    let sale = world.journal.goods().len() - 1;
    world.journal.note_withheld_tax(sale, tax);
}

/// Pays by the buffer of a job that has no world, as production and trade do.
pub fn pay_by_job(world: &mut WorldState, entry: Record) {
    let mut job = Journal::default();
    let (mut payer, mut payee) = (entry.amount, 0);
    let paid = job.transfer_buffered(entry, &mut payer, &mut payee);
    assert_eq!(paid, entry.amount);
    world.journal.append(job);
}

/// Capital debts of a founded company and its creditors.
pub fn capital_debts(
    world: &mut WorldState,
) -> &mut Vec<crate::agents::intermediation::partnership::CapitalDebt> {
    &mut world
        .get_mut::<crate::agents::ContractTable>()
        .partnership
        .capital_debts
}

pub fn share_values(ctx: &SimContext, group: i32) -> (i64, Option<i64>, i64) {
    use crate::agents::companies::shares;
    (
        shares::net_worth(&ctx.world, &ctx.services, group),
        shares::share_price(&ctx.world, &ctx.services, group),
        shares::share_value(&ctx.world, &ctx.services, group),
    )
}

pub fn fund_values(ctx: &SimContext) -> Vec<i64> {
    crate::agents::private_banks::fund::fund_values(&ctx.world, (&ctx.services).into())
}

pub fn fund_sale(ctx: &mut SimContext, bank: i32, gap: i64) -> i64 {
    use crate::agents::private_banks::fund::{raise_coins, FundTable};
    let fund = ctx.world.get::<FundTable>().of_bank(bank).unwrap();
    let cash = |world: &WorldState| world.get::<FundTable>().coins[bank as usize];
    let before = cash(&ctx.world);
    crate::agents::share_capital::with_desk(ctx, |d| {
        raise_coins(d.world, d.offers, (d.r, d.turn), fund, before + gap)
    });
    cash(&ctx.world) - before
}

pub fn quarter_shares(ctx: &mut SimContext) {
    let mut book = std::mem::take(&mut ctx.world.stats_series.shares);
    book.close_quarter(ctx);
    ctx.world.stats_series.shares = book;
}

pub fn share_offer(
    ctx: &SimContext,
    cost: i64,
    spare: &[i64],
    nation: i32,
) -> Option<founding::ShareOffer> {
    let founders: Vec<_> = spare
        .iter()
        .enumerate()
        .map(|(row, &spare)| Founder {
            purse: Account::Merchant(row as i32),
            spare,
        })
        .collect();
    founding::plan_offer(&ctx.world, &ctx.services, cost, &founders, nation)
}
