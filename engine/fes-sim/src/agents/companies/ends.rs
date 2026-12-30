//! Asset sales at the weekly close of a founded company (NC11, NC31).
use super::{bonds, entry, liability, money, Companies, CompanyBankrupt, CompanyState};
use crate::agents::bank_npc::pay_npc_loan;
use crate::agents::bond_desk::group_holder;
use crate::agents::facilities::closing::has_open_contract;
use crate::agents::facilities::{OWNER_BANK, OWNER_NPC};
use crate::agents::groups::KIND_CLOSED_COMPANY;
use crate::agents::intermediation::hiring::{lifecycle, Conversion};
use crate::agents::intermediation::partnership::{assets::AssetReader, split::split};
use crate::agents::intermediation::{custody, tax};
use crate::agents::loans::find_npc_loan;
use crate::agents::merchants::exits::own_debts::{capital_payment, pay_capital_debts};
use crate::agents::private_banks::invest::{sell_bonds, Seller};
use crate::agents::private_banks::term::TermDeposits;
use crate::agents::production::bankruptcy::{has_open_commitments, seize_facility_in};
use crate::agents::production::upkeep::{pay_facility_holders, pay_owner};
use crate::agents::requests::settle::leave_board;
use crate::agents::share_capital::{with_desk, Desk};
use crate::agents::{research, BankState, BondTable, CargoTable, GroupTable};
use crate::agents::{ContractTable, FacilityTable, NpcLoanTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::MarketStore;
use crate::stats::bond_evidence::NpcRepaid;
use crate::stats::Account;
use crate::stats::{transfer, TransferKind};
use crate::{SimContext, WorldState};

pub(super) fn step(ctx: &mut SimContext, group: i32, workshops: &[usize]) {
    let state = entry(&ctx.world, group)
        .expect("an entry of the book")
        .state;
    if state == CompanyState::Open {
        return;
    }
    with_desk(ctx, |desk| {
        if state == CompanyState::Bankrupt {
            for &f in workshops {
                seize(desk, group, f);
            }
        }
        // Goods stay on the shelf. Only the bonds need a sale here.
        let terms = (&desk.r.db.config, desk.turn);
        sell_bonds(
            desk.world,
            desk.offers,
            terms,
            Seller::group(group),
            i64::MAX,
        );
    });
    if state == CompanyState::Bankrupt && ready(ctx, group) {
        finish(ctx, group);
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
    }) || world
        .get::<BondTable>()
        .holder
        .contains(&group_holder(group))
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
        && !table
            .partnership
            .capital_debts
            .iter()
            .any(|debt| debt.creditor == row && debt.outstanding > 0)
        && !lifecycle::operating_commitments(ctx, group)
        && !lifecycle::holds_receivables(ctx, group)
}

fn coins(ctx: &SimContext, group: i32) -> i64 {
    ctx.world.get::<GroupTable>().cash[group as usize]
}

fn owed(ctx: &SimContext, group: i32) -> i64 {
    let bonds = bonds::owed(&ctx.world, group);
    if ctx.world.try_get::<ContractTable>().is_none() {
        return bonds;
    }
    let assets = AssetReader::without_goods(&ctx.world, ctx.services.get());
    assets.senior(group).debts + bonds + assets.capital_owed(group)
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
    let bonds = bonds::pay(ctx, group);
    if contracts {
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let conversion = &mut Conversion {
            budget: &mut budget,
            fee_rate: ctx.services.database.config.exchange_fee,
        };
        pay_capital_debts(
            &mut ctx.world,
            ctx.services.get(),
            conversion,
            (Account::Group(group), |_| true),
        );
        budget.put_back(&mut ctx.world);
    }
    Paid {
        ranks: before - coins(ctx, group) - bonds,
        bonds,
        open: owed(ctx, group),
    }
}

fn write_off(ctx: &mut SimContext, group: i32) {
    bonds::write_off(ctx, group);
    let row = Account::Group(group);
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

fn divide(ctx: &mut SimContext, group: i32) {
    let left = coins(ctx, group);
    if left == 0 {
        return;
    }
    let members = &entry(&ctx.world, group)
        .expect("a company at its end")
        .members;
    let (holders, weights): (Vec<_>, Vec<_>) = members.iter().map(|m| (m.holder, m.stake)).unzip();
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
    for (holder, share) in holders.into_iter().zip(split(left, &weights)) {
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

fn finish(ctx: &mut SimContext, group: i32) {
    if ctx.world.try_get::<ContractTable>().is_some() {
        tax::assess_final_company_tax(ctx, group);
        // A refund too large for the treasury is still the company's property.
        if lifecycle::holds_receivables(ctx, group) {
            return;
        }
        money::assess_rights(&mut ctx.world, &ctx.services, group);
    }
    let proceeds = coins(ctx, group);
    let first = pay_all(ctx, group);
    let mut paid = first.ranks + first.bonds;
    let mut lost = first.open;
    let by_members = liability::collect(ctx, group, lost);
    if by_members > 0 {
        let second = pay_all(ctx, group);
        paid += second.ranks + second.bonds;
        lost = second.open;
    }
    write_off(ctx, group);
    if ctx.world.try_get::<ContractTable>().is_some() {
        lifecycle::service_spin_off(ctx, group, &[], true);
    }
    divide(ctx, group);
    research::group_ended(&mut ctx.world, group);
    if let Some(table) = ctx.world.try_get_mut::<ContractTable>() {
        table.intermediation.groups.remove(&group);
        table.intermediation.company_estates.remove(&group);
    }
    ctx.world.get_mut::<Companies>().remove(group);
    ctx.world.get_mut::<GroupTable>().kind[group as usize] = KIND_CLOSED_COMPANY;
    ctx.events.publish(CompanyBankrupt {
        company: group,
        proceeds,
        paid,
        lost,
        by_members,
    });
}
