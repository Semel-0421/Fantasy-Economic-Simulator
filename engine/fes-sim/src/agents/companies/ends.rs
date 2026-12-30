//! Sales and final payment at the weekly close of a founded company (NC11, NC26, NC31).
use super::{
    bonds, claims, entry, goods, holdings, liability, money, week, Companies, CompanyBankrupt,
    CompanyClosed, CompanyState, Member,
};
use crate::agents::asset_prices::Refs;
use crate::agents::bank_npc::pay_npc_loan;
use crate::agents::facilities::closing::has_open_contract;
use crate::agents::facilities::{OWNER_BANK, OWNER_NPC};
use crate::agents::groups::KIND_CLOSED_COMPANY;
use crate::agents::intermediation::creditor_payment::CreditorPayment;
use crate::agents::intermediation::hiring::{lifecycle, Conversion};
use crate::agents::intermediation::partnership::{
    assets::AssetReader, figures::share_gain, split::split,
};
use crate::agents::intermediation::{custody, tax};
use crate::agents::loans::find_npc_loan;
use crate::agents::merchants::exits::own_debts::{capital_payment, pay_capital_debts};
use crate::agents::private_banks::term::TermDeposits;
use crate::agents::production::bankruptcy::{has_open_commitments, seize_facility_in};
use crate::agents::production::upkeep::{pay_facility_holders, pay_owner};
use crate::agents::requests::settle::leave_board;
use crate::agents::share_capital::{with_desk, Desk};
use crate::agents::{research, AuctionTable, BankState, CargoTable, GroupTable};
use crate::agents::{ContractTable, FacilityTable, NpcLoanTable};
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::markets::StorageKey;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::MarketStore;
use crate::stats::bond_evidence::NpcRepaid;
use crate::stats::{set_facility_title, transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::{SimContext, WorldState};

pub(super) fn step(ctx: &mut SimContext, group: i32, workshops: &[usize]) {
    let company = entry(&ctx.world, group).expect("an entry of the book");
    let state = company.state;
    if state == CompanyState::Open {
        return;
    }
    let config = &ctx.services.database.config;
    let limit = i64::from(company.since) + config.company.sale_years * i64::from(WEEKS_PER_YEAR);
    let expired = i64::from(ctx.turn()) >= limit;
    with_desk(ctx, |desk| {
        if state == CompanyState::Bankrupt {
            for &f in workshops {
                seize(desk, group, f);
            }
        }
        holdings::step(desk, group, expired);
    });
    goods::step(ctx, group, expired);
    if expired {
        release_unsold(ctx, group, limit);
        claims::pass(ctx, group);
    }
    if ready(ctx, group) {
        finish(ctx, group, state);
    }
}

/// A workshop freed at or after the deadline still gets one complete auction.
fn release_unsold(ctx: &mut SimContext, group: i32, limit: i64) {
    let shops = ctx.world.get::<FacilityTable>();
    let auctions = ctx.world.get::<AuctionTable>();
    let term = i64::from(ctx.services.database.config.auction_weeks);
    let mut release = Vec::new();
    for (&shop, &due) in auctions.facility.iter().zip(&auctions.closes_turn) {
        let f = shop as usize;
        if shops.group[f] == group
            && shops.owner[f] == OWNER_BANK
            && (i64::from(due) - term < limit || ctx.turn() >= due)
        {
            release.push(f);
        }
    }
    release.sort_unstable();
    for f in release {
        set_facility_title(&mut ctx.world, f, OWNER_BANK, -1);
    }
}

fn seize(desk: &mut Desk<'_>, group: i32, f: usize) {
    let row = f as i32;
    let world = &mut *desk.world;
    if has_open_commitments(world, row) || has_open_contract(world, row) {
        return;
    }
    // Escrow belongs to the old workshop, so release it before counting the coins.
    leave_board(world, desk.events, desk.turn, f);
    if let Some(l) = find_npc_loan(world, row) {
        let mut repaid = NpcRepaid::default();
        let balance = world.get::<NpcLoanTable>().balance[l];
        pay_npc_loan(world, &desk.r.db.config, l, balance, &mut repaid);
        repaid.post(world);
        let loans = world.get_mut::<NpcLoanTable>();
        if loans.balance[l] == 0 {
            loans.remove_row_swap_back(l);
        }
    }
    let cash = world.get::<FacilityTable>().cash[f];
    if cash > 0 {
        let paid = pay_owner(world, f, cash);
        let tables = (desk.r.nodes, desk.r.banks, desk.r.db);
        pay_facility_holders(world, tables, (desk.offers, desk.turn), (f, paid));
    }
    pass_debts(world, row, group);
    seize_facility_in(world, desk.events, desk.r, desk.turn, f);
}

fn pass_debts(world: &mut WorldState, f: i32, group: i32) {
    let Some(table) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    let tolls = table
        .carriage_progress
        .values_mut()
        .flat_map(|progress| &mut progress.toll_arrears)
        .map(|arrear| &mut arrear.debt);
    for debt in table.intermediation.debts.iter_mut().chain(tolls) {
        if debt.debtor == Account::Facility(f) {
            debt.debtor = Account::Group(group);
        }
    }
}

fn ready(ctx: &SimContext, group: i32) -> bool {
    let world = &ctx.world;
    let row = Account::Group(group);
    let shops = world.get::<FacilityTable>();
    // The bank keeps the old group on a workshop until the auction pays it.
    if (0..shops.count()).any(|f| {
        shops.group[f] == group
            && shops.level[f] > 0
            && matches!(shops.owner[f], OWNER_NPC | OWNER_BANK)
    }) || holdings::pending(world, group)
        || crate::agents::plots::holds_plot(world, row)
        || claims::pending(ctx, group)
        || world
            .try_get::<BankState>()
            .and_then(|bank| bank.group_custody.get(group as usize))
            .is_some_and(|&claim| claim > 0)
        || world
            .try_get::<TermDeposits>()
            .is_some_and(|terms| terms.holder.contains(&row))
        || world
            .get::<MarketStore>()
            .owner_walk(row, None)
            .next()
            .is_some()
        || !world
            .get::<CargoTable>()
            .lots_where(None, |_, lot| lot.title() == Some(row))
            .is_empty()
    {
        return false;
    }
    let Some(table) = world.try_get::<ContractTable>() else {
        return true;
    };
    !table
        .intermediation
        .employment
        .values()
        .any(|work| work.employer == group)
}

fn coins(ctx: &SimContext, group: i32) -> i64 {
    ctx.world.get::<GroupTable>().cash[group as usize]
}

/// The market's fee is in the market's currency. The owner may be abroad.
fn storage(
    world: &WorldState,
    nodes: &NodeTable,
    group: i32,
) -> Vec<(StorageKey, CreditorPayment)> {
    let markets = world.get::<MarketStore>();
    markets
        .storage_dues()
        .filter(|(key, _, _)| key.payer == Account::Group(group))
        .map(|(key, operator, due)| {
            let signed = node_currency(nodes, key.market);
            (
                key,
                CreditorPayment::new(world, nodes, operator, (due, signed)),
            )
        })
        .collect()
}

pub(super) fn owed(world: &WorldState, r: Refs, group: i32) -> i64 {
    let home = world.get::<GroupTable>().node[group as usize];
    let from = node_currency(r.nodes, home);
    let fee = r.db.config.exchange_fee;
    let fees = storage(world, r.nodes, group)
        .iter()
        .map(|(_, p)| p.cost(world, fee, from))
        .sum::<i64>();
    let total = bonds::owed(world, group) + fees;
    if world.try_get::<ContractTable>().is_none() {
        return total;
    }
    let assets = AssetReader::without_goods(world, r.nodes);
    assets.senior(group).debts + total + assets.capital_owed(group)
}

struct Paid {
    ranks: i64,
    bonds: i64,
    open: i64,
}

fn pay_all(ctx: &mut SimContext, group: i32) -> Paid {
    let before = coins(ctx, group);
    let contracts = ctx.world.try_get::<ContractTable>().is_some();
    if contracts {
        custody::settle_memberless_estate(ctx, group);
    }
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let conversion = &mut Conversion {
        budget: &mut budget,
        fee_rate: ctx.services.database.config.exchange_fee,
    };
    let payer = (Account::Group(group), TransferKind::StorageFee);
    for (key, due) in storage(&ctx.world, ctx.services.get(), group) {
        let paid = due.pay(
            &mut ctx.world,
            ctx.services.get(),
            conversion,
            payer,
            i64::MAX,
        );
        if paid.discharged > 0 {
            ctx.world
                .get_mut::<MarketStore>()
                .pay_storage_balance(key, paid.discharged);
        }
    }
    // Home coins may remain even when a foreign creditor of a higher rank is still waiting.
    let senior = !storage(&ctx.world, ctx.services.get(), group).is_empty()
        || contracts
            && AssetReader::without_goods(&ctx.world, ctx.services.get()).owes_senior(group);
    let bonds = if senior { 0 } else { bonds::pay(ctx, group) };
    if contracts && !senior && bonds::owed(&ctx.world, group) == 0 {
        pay_capital_debts(
            &mut ctx.world,
            ctx.services.get(),
            conversion,
            (Account::Group(group), |_| true),
        );
    }
    budget.put_back(&mut ctx.world);
    Paid {
        ranks: before - coins(ctx, group) - bonds,
        bonds,
        open: owed(&ctx.world, (&ctx.services).into(), group),
    }
}

fn write_off(ctx: &mut SimContext, group: i32) {
    bonds::write_off(ctx, group);
    let row = Account::Group(group);
    MarketStore::close_market_fee_account(&mut ctx.world, row);
    let Some(table) = ctx.world.try_get_mut::<ContractTable>() else {
        return;
    };
    let unpaid: Vec<_> = table
        .partnership
        .capital_debts
        .extract_if(.., |debt| debt.debtor == row)
        .collect();
    for debt in unpaid {
        lifecycle::write_off(ctx, capital_payment(&ctx.world, &debt).0);
    }
    lifecycle::write_off_liquidation_debts(ctx, row);
    custody::write_off_memberless_claims(ctx, group);
}

fn shares_at_end(coins: i64, members: &[Member]) -> Vec<i64> {
    let gain = coins - members.iter().map(|m| m.stake).sum::<i64>();
    let changes = share_gain(gain, members.iter().map(|m| (m.stake, m.base)));
    let mut parts: Vec<_> = members
        .iter()
        .zip(changes)
        .map(|(m, delta)| m.stake + delta)
        .collect();
    // Each round removes at least one member from the next loss.
    while parts.iter().any(|&part| part < 0) {
        let mut gap = 0;
        let mut payers = Vec::new();
        for (at, part) in parts.iter_mut().enumerate() {
            if *part < 0 {
                gap -= *part;
                *part = 0;
            } else if *part > 0 {
                payers.push(at);
            }
        }
        let bases: Vec<_> = payers.iter().map(|&at| members[at].base).collect();
        for (at, loss) in payers.into_iter().zip(split(gap, &bases)) {
            parts[at] -= loss;
        }
    }
    parts
}

fn divide(ctx: &mut SimContext, group: i32, left: i64) {
    if super::shares::joint(&ctx.world, group) {
        return super::shares::distribute(
            &mut ctx.world,
            &ctx.services.database.config,
            group,
            left,
            TransferKind::Transfer,
        );
    }
    if left == 0 {
        return;
    }
    let members = &entry(&ctx.world, group)
        .expect("a company at its end")
        .members;
    let shares = shares_at_end(left, members);
    let holders: Vec<_> = members.iter().map(|m| m.holder).collect();
    if holders.is_empty() {
        let homes = ctx.world.get::<GroupTable>().node[group as usize];
        transfer(
            &mut ctx.world,
            Account::Group(group),
            Account::Households(homes),
            left,
            TransferKind::Transfer,
        );
    }
    for (holder, share) in holders.into_iter().zip(shares) {
        money::pay_owner(
            &mut ctx.world,
            &ctx.services.database.config,
            group,
            holder,
            share,
            TransferKind::Transfer,
        );
    }
}

fn finish(ctx: &mut SimContext, group: i32, state: CompanyState) {
    if ctx.world.try_get::<ContractTable>().is_some() {
        tax::assess_final_company_tax(ctx, group);
        // A refund too large for the treasury is still the company's property.
        if lifecycle::holds_receivables(ctx, group) {
            return;
        }
        money::assess_rights(&mut ctx.world, &ctx.services, group);
    }
    let proceeds = coins(ctx, group);
    let mut bankrupt = state == CompanyState::Bankrupt;
    if !bankrupt && proceeds < owed(&ctx.world, (&ctx.services).into(), group) {
        week::stop(ctx, group, CompanyState::Bankrupt);
        bankrupt = true;
    }
    let first = pay_all(ctx, group);
    if !bankrupt && first.open > 0 {
        // An exchange shortfall can leave a foreign creditor unpaid.
        week::stop(ctx, group, CompanyState::Bankrupt);
        bankrupt = true;
    }
    let mut paid = first.ranks + first.bonds;
    let mut lost = first.open;
    let gap = lost - coins(ctx, group).max(0);
    let calls = liability::collect(ctx, group, gap);
    let mut by_members = 0;
    if !calls.is_empty() {
        let second = pay_all(ctx, group);
        paid += second.ranks + second.bonds;
        lost = second.open;
        by_members = liability::return_unused(&mut ctx.world, group, &calls);
    }
    write_off(ctx, group);
    if ctx.world.try_get::<ContractTable>().is_some() {
        lifecycle::service_spin_off(ctx, group, &[], true);
    }
    let paid_out = coins(ctx, group);
    divide(ctx, group, paid_out);
    research::group_ended(&mut ctx.world, group);
    debug_assert!(!crate::agents::plots::holds_plot(
        &ctx.world,
        Account::Group(group)
    ));
    if let Some(table) = ctx.world.try_get_mut::<ContractTable>() {
        table.intermediation.groups.remove(&group);
        table.intermediation.company_estates.remove(&group);
    }
    ctx.world.get_mut::<Companies>().remove(group);
    ctx.world.get_mut::<GroupTable>().kind[group as usize] = KIND_CLOSED_COMPANY;
    if bankrupt {
        ctx.events.publish(CompanyBankrupt {
            company: group,
            proceeds,
            paid,
            lost,
            by_members,
        });
    } else {
        ctx.events.publish(CompanyClosed {
            company: group,
            paid_out,
        });
    }
}

#[cfg(test)]
#[test]
fn a_second_shortfall_is_shared_only_by_those_with_coins_left() {
    use crate::agents::intermediation::partnership::Liability;
    let members = [(1, 100), (20, 10), (40, 0), (40, 0)]
        .into_iter()
        .enumerate()
        .map(|(row, (stake, base))| Member {
            holder: Account::Merchant(row as i32),
            stake,
            base,
            liability: Liability::Limited,
            estate_since: -1,
        })
        .collect::<Vec<_>>();
    assert_eq!(shares_at_end(7, &members), [0, 0, 3, 4]);
    for coins in 0..=203 {
        let parts = shares_at_end(coins, &members);
        assert!(parts.iter().all(|&part| part >= 0));
        assert_eq!(parts.iter().sum::<i64>(), coins);
    }
}
