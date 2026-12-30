//! A bankrupt merchant's stake belongs to its creditors until payment or expiry (NC14).
use super::{Companies, Member};
use crate::agents::groups::{KIND_MERCHANT_ESTATE, KIND_PRIVATE_ENTERPRISE};
use crate::agents::intermediation::partnership::{split::split, Liability};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::stats::Account;
use crate::{SimClock, WorldState};
use std::collections::BTreeSet;

pub(crate) fn to_estate(world: &mut WorldState, merchant: i32, estate: Option<i32>) {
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
    due.sort_unstable();
    for (row, group, owner) in due {
        inherit(world, row, group, Account::Group(owner));
    }
    kept
}

fn family(world: &WorldState, merchant: i32, group: i32) -> Option<Account> {
    let owner = world.get::<AgentTable>().group[merchant as usize];
    let groups = world.get::<GroupTable>();
    let holder = Account::Group(owner);
    if groups.kind.get(owner as usize) != Some(&KIND_PRIVATE_ENTERPRISE)
        || groups.is_player[owner as usize] != 0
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
