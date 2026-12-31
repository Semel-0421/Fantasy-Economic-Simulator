//! A bankrupt merchant's stake belongs to its creditors until payment or expiry (NC14).
use super::shares::{self, merchant_holder, CompanyShareTable};
use super::{Companies, Member};
use crate::agents::asset_prices::households_holder;
use crate::agents::groups::{KIND_MERCHANT_ESTATE, KIND_PRIVATE_ENTERPRISE};
use crate::agents::intermediation::partnership::{split::split, Liability};
use crate::agents::PurseState;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::stats::Account;
use crate::{SimClock, WorldState};
use std::collections::BTreeSet;

pub(crate) fn to_estate(world: &mut WorldState, merchant: i32, estate: Option<i32>) {
    let owner = merchant_holder(merchant);
    let stock = shares::holdings(world, owner).next();
    if let Some((group, _)) = stock {
        let (to, turn) = match estate {
            Some(g) => (g, world.get::<SimClock>().turn),
            None => (stock_heir(world, merchant), -1),
        };
        world
            .get_mut::<CompanyShareTable>()
            .inherit(group, owner, to, turn);
        return;
    }
    let holder = Account::Merchant(merchant);
    let Some(group) = world
        .try_get::<Companies>()
        .and_then(|book| book.stake_of(holder))
    else {
        return;
    };
    let Some(estate) = estate else {
        inherit(world, merchant, group, holder);
        return;
    };
    let turn = world.get::<SimClock>().turn;
    let company = world
        .get_mut::<Companies>()
        .get_mut(group)
        .expect("a founded company");
    let stake = company
        .members
        .iter_mut()
        .find(|m| m.holder == holder)
        .expect("a member");
    stake.holder = Account::Group(estate);
    stake.liability = Liability::Limited;
    stake.estate_since = turn;
}

/// The same estate may hold stakes from different weeks. Return the estates still collecting.
pub(crate) fn pass_on(world: &mut WorldState, through: i64) -> BTreeSet<Account> {
    let mut kept = BTreeSet::new();
    let Some(book) = world.try_get::<Companies>() else {
        return kept;
    };
    let estates = &world.get::<ContractTable>().exits.estates;
    let mut due = Vec::new();
    for (group, company) in book.iter() {
        for stake in &company.members {
            let Account::Group(owner) = stake.holder else {
                continue;
            };
            let Some(row) = estates.merchant_of(owner) else {
                continue;
            };
            if i64::from(stake.estate_since) <= through
                || estates[&row].batches.iter().all(|b| b.claims.is_empty())
            {
                due.push((row, group, owner));
            } else {
                kept.insert(stake.holder);
            }
        }
    }
    let mut shares_due = Vec::new();
    if let Some(table) = world.try_get::<CompanyShareTable>() {
        for (i, &owner) in table.holder.iter().enumerate() {
            if table.since[i] < 0 {
                continue;
            }
            let Some(row) = estates.merchant_of(owner) else {
                continue;
            };
            if i64::from(table.since[i]) <= through
                || estates[&row].batches.iter().all(|b| b.claims.is_empty())
            {
                shares_due.push((row, table.company[i], owner));
            } else {
                kept.insert(Account::Group(owner));
            }
        }
    }
    for (row, group, owner) in shares_due {
        let to = stock_heir(world, row);
        world
            .get_mut::<CompanyShareTable>()
            .inherit(group, owner, to, -1);
    }
    due.sort_unstable();
    for (row, group, owner) in due {
        inherit(world, row, group, Account::Group(owner));
    }
    kept
}

fn stock_heir(world: &WorldState, merchant: i32) -> i32 {
    let agents = world.get::<AgentTable>();
    let owner = agents.group[merchant as usize];
    let groups = world.get::<GroupTable>();
    if groups.kind.get(owner as usize) == Some(&KIND_PRIVATE_ENTERPRISE)
        && groups.is_player[owner as usize] == 0
    {
        owner
    } else {
        let node = agents.home[merchant as usize];
        households_holder(world.get::<PurseState>().node_float[node as usize])
    }
}

pub(crate) fn sell_stock(ctx: &mut crate::SimContext, row: i32, through: i64) {
    let world = &ctx.world;
    let estate = &world.get::<ContractTable>().exits.estates[&row];
    if estate.batches.iter().all(|b| b.claims.is_empty()) {
        return;
    }
    let holder = estate.group;
    let Some(table) = world.try_get::<CompanyShareTable>() else {
        return;
    };
    let held: Vec<_> = (0..table.count())
        .filter(|&i| table.holder[i] == holder && i64::from(table.since[i]) > through)
        .map(|i| (table.company[i], table.count[i]))
        .collect();
    if held.is_empty() {
        return;
    }
    crate::agents::share_capital::with_desk(ctx, |d| {
        for (company, n) in held {
            let seller = (holder, Account::Group(holder));
            shares::trade::sell(d.world, d.offers, (d.r, d.turn), company, seller, n, 1);
        }
    });
}

fn family(world: &WorldState, merchant: i32, group: i32) -> Option<Account> {
    let owner = world.get::<AgentTable>().group[merchant as usize];
    let groups = world.get::<GroupTable>();
    let holder = Account::Group(owner);
    if groups.kind.get(owner as usize) != Some(&KIND_PRIVATE_ENTERPRISE)
        || groups.is_player[owner as usize] != 0
        || world
            .try_get::<CompanyShareTable>()
            .is_some_and(|table| table.founded_by(holder).is_some())
        || world
            .get::<Companies>()
            .stake_of(holder)
            .is_some_and(|other| other != group)
    {
        return None;
    }
    Some(holder)
}

fn inherit(world: &mut WorldState, merchant: i32, group: i32, from: Account) {
    let heir = family(world, merchant, group);
    let company = world
        .get_mut::<Companies>()
        .get_mut(group)
        .expect("a founded company");
    let members = &mut company.members;
    let at = members
        .iter()
        .position(|m| m.holder == from)
        .expect("a member");
    let mut stake = members.remove(at);
    if let Some(heir) = heir {
        if let Some(member) = members.iter_mut().find(|m| m.holder == heir) {
            member.stake += stake.stake;
            member.base += stake.base;
        } else {
            stake.holder = heir;
            stake.liability = Liability::Limited;
            stake.estate_since = -1;
            members.push(stake);
        }
        return;
    }
    redistribute(world, group, &stake);
}

fn redistribute(world: &mut WorldState, group: i32, stake: &Member) {
    let groups = world.get::<GroupTable>();
    let company = world
        .get::<Companies>()
        .get(group)
        .expect("a founded company");
    let may_take = |m: &Member| match m.holder {
        Account::Group(id) => groups.kind[id as usize] != KIND_MERCHANT_ESTATE,
        _ => true,
    };
    let (eligible, weights): (Vec<_>, Vec<_>) = company
        .members
        .iter()
        .enumerate()
        .filter(|(_, m)| may_take(m))
        .map(|(at, m)| (at, m.stake))
        .unzip();
    let company = world
        .get_mut::<Companies>()
        .get_mut(group)
        .expect("a founded company");
    let amounts = split(stake.stake, &weights);
    let bases = split(stake.base, &weights);
    for ((at, amount), base) in eligible.into_iter().zip(amounts).zip(bases) {
        company.members[at].stake += amount;
        company.members[at].base += base;
    }
}
