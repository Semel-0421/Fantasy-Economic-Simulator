//! The money between a founded company and its owners (founding design NC9).
use super::{company_is_open, entry, is_bankrupt, is_founded, keeps_out};
use crate::agents::bank_npc::pay_npc_loan;
use crate::agents::buildings::wall::count_tax;
use crate::agents::credit_system::due_this_week;
use crate::agents::discontent::collected_at;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::intermediation::partnership::split::split;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::local_rule::relief::share_at;
use crate::agents::merchants::exits::own_debts::credit_capital;
use crate::agents::money_ledger::state_account;
use crate::agents::nobles::seat_share;
use crate::agents::share_capital::Desk;
use crate::agents::NpcLoanTable;
use crate::agents::{ContractTable, FacilityTable, GroupTable, IncomeTaxState, NobleState};
use crate::stats::bond_evidence::NpcRepaid;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, WorldState};
use crate::{Services, SimClock};
use fes_data::SimulationConfig;

/// Of the `received` coins that reached the company its members get a part by their stakes, as far
/// as its bonds do not need the coins this week; nothing while it owes tax or something late.
/// Without a member the households of its place get it.
pub(crate) fn pay_owners(
    world: &mut WorldState,
    config: &SimulationConfig,
    group: i32,
    received: i64,
) {
    if keeps_out(world, group) || owes_tax(world, group) {
        return;
    }
    let row = Account::Group(group);
    let spare = row.spendable(world).unwrap_or(0) - due_this_week(world, config, group);
    let coins = config.group_payout_share.mul_int(received).min(spare);
    if coins <= 0 {
        return;
    }
    if super::shares::joint(world, group) {
        return super::shares::distribute(world, config, group, coins, TransferKind::Dividend);
    }
    let members = entry(world, group).map_or(&[][..], |company| &company.members);
    let (owners, stakes): (Vec<_>, Vec<_>) =
        members.iter().map(|own| (own.holder, own.stake)).unzip();
    if owners.is_empty() {
        let homes = Account::Households(world.get::<GroupTable>().node[group as usize]);
        transfer(world, row, homes, coins, TransferKind::Dividend);
    }
    for (owner, part) in owners.into_iter().zip(split(coins, &stakes)) {
        pay_owner(world, config, group, owner, part, TransferKind::Dividend);
    }
}

fn owes_tax(world: &WorldState, group: i32) -> bool {
    let table = world.try_get::<ContractTable>();
    let debts = table
        .into_iter()
        .flat_map(|table| &table.intermediation.debts);
    let mut own = debts.filter(|debt| debt.debtor == Account::Group(group));
    own.any(|debt| debt.kind.collection_kind() == DebtKind::Tax && debt.outstanding > 0)
}

/// Pays an owner its `part` from the coins of company `from`. It is no profit of a merchant, whose
/// workshop has paid the tax, and a family passes on what it does of every dividend.
pub(crate) fn pay_owner(
    world: &mut WorldState,
    config: &SimulationConfig,
    from: i32,
    owner: Account,
    part: i64,
    kind: TransferKind,
) {
    let paid = transfer(world, Account::Group(from), owner, part, kind);
    match owner {
        Account::Merchant(row) => {
            let books = world.get_mut::<IncomeTaxState>();
            books.move_merchant_capital(row as usize, paid);
            credit_capital(world, owner, paid);
        }
        Account::Group(group) => {
            let groups = world.get::<GroupTable>();
            let row = group as usize;
            if groups.kind[row] == KIND_PRIVATE_ENTERPRISE {
                let homes = Account::Households(groups.node[row]);
                let coins = config.group_payout_share.mul_int(paid);
                transfer(world, owner, homes, coins, TransferKind::Dividend);
            }
        }
        _ => {}
    }
}

/// A rescue spends even the reserve. Cover the loan and any share remainders
/// together before regrouping can take the money needed for the workshop.
pub(crate) fn rescue(
    desk: &mut Desk<'_>,
    f: usize,
    shortfall: i64,
    loan: Option<usize>,
    repaid: &mut NpcRepaid,
) -> bool {
    let shops = desk.world.get::<FacilityTable>();
    let group = shops.group[f];
    if shops.owner[f] != OWNER_NPC
        || !is_founded(desk.world, group)
        || !company_is_open(desk.world, group)
    {
        return false;
    }
    let due = loan.map_or(0, |l| desk.world.get::<NpcLoanTable>().due[l]);
    let Some(fund) = shortfall.checked_add(due) else {
        return false;
    };
    let coins = Account::Group(group).spendable(desk.world).unwrap_or(0);
    if fund > coins || (fund > 0 && desk.consolidation_cost(f) > coins - fund) {
        return false;
    }
    if !desk.refill_as_paid_issue(f, group, fund) {
        return false;
    }
    desk.world
        .get_mut::<IncomeTaxState>()
        .move_facility_capital(f, fund);
    if let Some(l) = loan {
        pay_npc_loan(desk.world, &desk.r.db.config, l, due, repaid);
        let loans = desk.world.get_mut::<NpcLoanTable>();
        if loans.balance[l] == 0 {
            loans.remove_row_swap_back(l);
        } else {
            loans.overdue_weeks[l] = 0;
        }
    }
    true
}

/// Keep titles separate until collection: the king may hold the city as well.
struct TaxPart {
    to: Account,
    due: i64,
    seat: bool,
}

fn tax_parts(world: &WorldState, services: &Services, node: i32, due: i64) -> Vec<TaxPart> {
    let nodes = services.get::<NodeTable>();
    let nobles = world.get::<NobleState>();
    let config = &services.database.config;
    let amount = collected_at(world, services, node, due);
    let allotment = config.tax_state_allotment_permille;
    let shares = match allotment {
        Some(rate) => nobles.allotted_tax_shares(nodes, node, amount, rate),
        None => nobles.tax_shares(nodes, config, node, amount),
    };
    let mut parts = Vec::with_capacity(4);
    let mut rest = amount;
    for (i, (house, share)) in shares.into_iter().enumerate() {
        if house < 0 || share == 0 {
            continue;
        }
        rest -= share;
        let seat = i == seat_share(nodes, node);
        let due = if seat && allotment.is_none() {
            share_at(world, &config.dispositions, node, share)
        } else {
            share
        };
        parts.push(TaxPart {
            to: Account::Noble(house),
            due,
            seat,
        });
    }
    let state = TaxPart {
        to: state_account(nodes, services.get(), node),
        due: rest,
        seat: false,
    };
    // collect_allotted_tax pays the state first. Ordinary tax pays it last.
    if allotment.is_some() {
        parts.insert(0, state);
    } else {
        parts.push(state);
    }
    parts
}

/// The annual tax is assessed once, before either purse is touched. None leaves
/// the payer on the ordinary cash-only path. Some(0) can mean the full tax is owed.
pub(crate) fn pay_company_tax(
    world: &mut WorldState,
    services: &Services,
    payer: Account,
    node: i32,
    due: i64,
) -> Option<i64> {
    let group = match payer {
        Account::Group(g) => g,
        Account::Facility(f) => {
            let facilities = world.get::<FacilityTable>();
            if facilities.owner[f as usize] != OWNER_NPC {
                return None;
            }
            facilities.group[f as usize]
        }
        _ => return None,
    };
    if !is_founded(world, group) {
        return None;
    }
    let mut parts = tax_parts(world, services, node, due);
    let row = Account::Group(group);
    let (mut total, mut state, mut seat) = (0, 0, 0);
    let purses = if is_bankrupt(world, group) {
        [None, None]
    } else {
        [(payer != row).then_some(payer), Some(row)]
    };
    for from in purses.into_iter().flatten() {
        for part in &mut parts {
            let paid = transfer(world, from, part.to, part.due, TransferKind::Tax);
            part.due -= paid;
            total += paid;
            if part.seat {
                seat += paid;
            } else if !matches!(part.to, Account::Noble(_)) {
                state += paid;
            }
        }
    }
    count_tax(world, node, state, seat);
    owe_tax(world, services, row, node, parts);
    Some(total)
}

/// Before the creditors are paid, the last year's tax is a debt even for a solvent company.
pub(super) fn assess_rights(world: &mut WorldState, services: &Services, group: i32) {
    let Some(research) = world.try_get::<crate::agents::research::Research>() else {
        return;
    };
    let year = world.get::<SimClock>().year();
    let Some(&gain) = research.rights.books.gains(year).get(&group) else {
        return;
    };
    let node = world.get::<GroupTable>().node[group as usize];
    let due = services.database.config.tax_company.mul_int(gain);
    let parts = tax_parts(world, services, node, due);
    owe_tax(world, services, Account::Group(group), node, parts);
}

fn owe_tax(
    world: &mut WorldState,
    services: &Services,
    debtor: Account,
    node: i32,
    parts: Vec<TaxPart>,
) {
    let week = world.get::<SimClock>().turn;
    let currency = node_currency(services.get(), node);
    let mut claims: Vec<Debt> = Vec::new();
    for part in parts.into_iter().filter(|p| p.due > 0) {
        if let Some(debt) = claims.iter_mut().find(|d| d.creditor == part.to) {
            debt.outstanding += part.due;
        } else {
            claims.push(Debt {
                debtor,
                creditor: part.to,
                currency,
                kind: DebtKind::AnnualTax,
                accrual_turn: week,
                row: None,
                outstanding: part.due,
            });
        }
    }
    if !claims.is_empty() {
        world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .extend(claims);
    }
}

#[cfg(test)]
#[path = "money_tests.rs"]
mod tests;
