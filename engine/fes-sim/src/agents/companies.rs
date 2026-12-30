//! Companies founded by merchants, houses and families: an ordinary group row and an entry in the
//! book, which says whose the company is and whether it still works (founding design NC2, NC30).
//! A company without an entry has no owner and is older than the world in play, or the state's gift.
mod bonds;
mod book;
mod claims;
mod ends;
pub(crate) mod estates;
pub(crate) mod founding;
pub(crate) mod freeze;
mod goods;
mod holdings;
pub(crate) mod liability;
pub(crate) mod money;
pub mod shares;
pub(crate) mod week;

pub(crate) use book::companies_are_sound;
pub use book::{Companies, Company, CompanyKind, CompanyState, Member};

use super::facilities::{FacilityTable, OWNER_NPC};
use super::groups::{group_start_cash, GroupTable, KIND_PRIVATE_ENTERPRISE, KIND_STOPPED_COMPANY};
use super::intermediation::partnership::Liability;
use crate::stats::Account;
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::SimulationConfig;
use std::collections::BTreeSet;

/// A company was founded; its owners with their stakes or shares.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CompanyFounded {
    pub company: i32,
    pub kind: CompanyKind,
    pub node: i32,
    pub facility: i32,
    pub owners: Vec<(Account, i64)>,
}

/// A bankrupt company has paid what it could and is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CompanyBankrupt {
    pub company: i32,
    /// What its property brought.
    pub proceeds: i64,
    /// What its creditors got, and what they lost.
    pub paid: i64,
    pub lost: i64,
    /// What members who answer beyond their stake paid of it.
    pub by_members: i64,
}

/// A company paid all it owed and gave its owners the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CompanyClosed {
    pub company: i32,
    pub paid_out: i64,
}

/// False only for a company that winds up or is bankrupt.
pub(crate) fn company_is_open(world: &WorldState, group: i32) -> bool {
    let groups = world.try_get::<GroupTable>();
    let kind = groups.and_then(|groups| groups.kind.get(usize::try_from(group).ok()?));
    kind != Some(&KIND_STOPPED_COMPANY)
}

fn entry(world: &WorldState, group: i32) -> Option<&Company> {
    world.try_get::<Companies>()?.get(group)
}

pub(crate) fn is_founded(world: &WorldState, group: i32) -> bool {
    entry(world, group).is_some()
}

/// NC27. Only living owners who answer beyond their stake raise the bond ceiling.
pub(crate) fn debt_share(world: &WorldState, config: &SimulationConfig, group: i32) -> Fx {
    let Some(company) = entry(world, group) else {
        return config.company_debt_share;
    };
    let (mut total, mut unlimited) = (0_i128, 0_i128);
    for member in &company.members {
        total += i128::from(member.base);
        if member.liability == Liability::Unlimited && member.estate_since < 0 {
            unlimited += i128::from(member.base);
        }
    }
    if unlimited > 0
        && unlimited * 1000 >= total * i128::from(config.company.unlimited_part_permille)
    {
        config.company_debt_share
    } else {
        config.limited_debt_share
    }
}

pub(crate) fn is_bankrupt(world: &WorldState, group: i32) -> bool {
    entry(world, group).is_some_and(|company| company.state == CompanyState::Bankrupt)
}

/// Whether `payer` is a bankrupt company or a workshop of one: what it owes waits for its end.
pub(crate) fn is_frozen(world: &WorldState, payer: Account) -> bool {
    match payer {
        Account::Group(group) => is_bankrupt(world, group),
        Account::Facility(f) => owner_is_bankrupt(world, f as usize),
        _ => false,
    }
}

pub(crate) fn bankrupt_companies(world: &WorldState) -> BTreeSet<i32> {
    let companies = world.try_get::<Companies>().into_iter();
    let groups = companies.flat_map(Companies::iter).map(|(group, _)| group);
    groups.filter(|&group| is_bankrupt(world, group)).collect()
}

/// A stopped company does no more business, and one that owes something late pays that first.
pub(crate) fn keeps_out(world: &WorldState, group: i32) -> bool {
    let is_out = |company: &Company| company.behind || company.state != CompanyState::Open;
    entry(world, group).is_some_and(is_out)
}

/// What `group` keeps back of its coins, once: a founded company as much as a family, and nothing
/// while it is behind on a debt or stopped (NC10).
pub(crate) fn reserve_of(world: &WorldState, config: &SimulationConfig, group: i32) -> i64 {
    if keeps_out(world, group) {
        return 0;
    }
    let kind = if is_founded(world, group) {
        KIND_PRIVATE_ENTERPRISE
    } else {
        world.get::<GroupTable>().kind[group as usize]
    };
    group_start_cash(config, kind)
}

/// The state of the stopped company that runs workshop `f`.
pub(crate) fn owner_stopped(world: &WorldState, f: usize) -> Option<CompanyState> {
    let facilities = world.get::<FacilityTable>();
    let company = entry(world, facilities.group[f]).filter(|_| facilities.owner[f] == OWNER_NPC)?;
    (company.state != CompanyState::Open).then_some(company.state)
}

pub(crate) fn owner_is_bankrupt(world: &WorldState, f: usize) -> bool {
    owner_stopped(world, f) == Some(CompanyState::Bankrupt)
}
