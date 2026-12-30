//! The weekly look at every founded company, after the week's debts were collected: a company that
//! could pay has paid (founding design NC30, NC31).
use super::freeze::{self, Looked};
use super::{ends, Companies, CompanyState};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::KIND_STOPPED_COMPANY;
use crate::agents::intermediation::partnership::marks::mark;
use crate::agents::intermediation::{DebtKind, DismissalCause};
use crate::agents::{research, BondTable, ContractTable, FacilityTable, GroupTable};
use crate::economy::national_credibility::empty_custody;
use crate::stats::Account;
use crate::world::WorldState;
use crate::SimContext;
use std::collections::BTreeMap;

/// What the week's tables say of a company.
#[derive(Default)]
struct Standing {
    workshops: Vec<usize>,
    /// The week its oldest late debt fell due.
    oldest_debt: Option<i32>,
    /// Of the bond that is longest behind.
    behind_weeks: i32,
}

impl Standing {
    fn is_behind(&self) -> bool {
        self.behind_weeks > 0 || self.oldest_debt.is_some()
    }

    fn is_behind_for(&self, weeks: i32, turn: i32) -> bool {
        let oldest = self.oldest_debt.is_some_and(|since| turn - since >= weeks);
        self.behind_weeks >= weeks || oldest
    }
}

struct Standings(BTreeMap<i32, Standing>);

impl Standings {
    fn of(world: &WorldState, turn: i32) -> Self {
        let book = world.try_get::<Companies>().into_iter();
        let groups = book.flat_map(Companies::iter).map(|(group, _)| group);
        let mut all = Self(groups.map(|group| (group, Standing::default())).collect());
        if !all.0.is_empty() {
            all.count_workshops(world.get());
            all.note_bonds(world.get());
            if let Some(table) = world.try_get() {
                all.note_debts(table, turn);
            }
        }
        all
    }

    fn count_workshops(&mut self, facilities: &FacilityTable) {
        let works =
            |&(f, _): &(usize, &i32)| facilities.owner[f] == OWNER_NPC && facilities.level[f] > 0;
        for (f, group) in facilities.group.iter().enumerate().filter(works) {
            if let Some(company) = self.0.get_mut(group) {
                company.workshops.push(f);
            }
        }
    }

    fn note_bonds(&mut self, bonds: &BondTable) {
        for (issuer, &weeks) in bonds.issuer.iter().zip(&bonds.behind_weeks) {
            if let Some(company) = self.0.get_mut(issuer) {
                company.behind_weeks = company.behind_weeks.max(weeks);
            }
        }
    }

    /// What a collection has asked the company for in vain: debts of earlier weeks and every toll. A
    /// toll in the name of a workshop is the workshop's until it is seized.
    fn note_debts(&mut self, table: &ContractTable, turn: i32) {
        let progress = table.carriage_progress.values();
        let tolls = progress.flat_map(|progress| progress.toll_arrears.iter());
        let debts = table.intermediation.debts.iter();
        let claims = table.custody.claims.iter();
        let debts = debts
            .chain(tolls.map(|arrear| &arrear.debt))
            .map(|debt| (debt, debt.outstanding))
            .chain(claims.map(|claim| (&claim.debt, claim.remaining())))
            .filter(|(debt, _)| debt.accrual_turn < turn || debt.kind == DebtKind::Toll)
            .map(|(debt, owed)| (debt.debtor, debt.accrual_turn, owed));
        let capital = table.partnership.capital_debts.iter();
        let capital = capital.map(|debt| (debt.debtor, debt.due_since(), debt.outstanding));
        for (debtor, since, owed) in debts.chain(capital.filter(|debt| debt.1 < turn)) {
            let Account::Group(group) = debtor else {
                continue;
            };
            if let Some(company) = self.0.get_mut(&group).filter(|_| owed > 0) {
                let oldest = company.oldest_debt.get_or_insert(since);
                *oldest = since.min(*oldest);
            }
        }
    }
}

/// Returns how far the freeze was looked after.
pub(crate) fn close_week(ctx: &mut SimContext) -> Looked {
    freeze::check(&ctx.world, Looked::default());
    let turn = ctx.turn();
    for (group, standing) in Standings::of(&ctx.world, turn).0 {
        judge(ctx, group, &standing);
        ends::step(ctx, group, &standing.workshops);
    }
    Looked::at(&ctx.world.journal)
}

fn judge(ctx: &mut SimContext, group: i32, standing: &Standing) {
    let turn = ctx.turn();
    let weeks = ctx.services.database.config.company_default_weeks;
    let book = ctx.world.get_mut::<Companies>();
    let company = book.get_mut(group).expect("an entry of the book");
    if company.state != CompanyState::Open {
        return;
    }
    company.behind = standing.is_behind();
    if company.behind {
        empty_custody(&mut ctx.world, group as usize);
    }
    if standing.is_behind_for(weeks, turn) {
        stop(ctx, group, CompanyState::Bankrupt);
    } else if standing.workshops.is_empty() {
        stop(ctx, group, CompanyState::WindingUp);
    }
}

/// The one door to winding up and to bankruptcy; none leads back.
pub(crate) fn stop(ctx: &mut SimContext, group: i32, state: CompanyState) {
    let turn = ctx.turn();
    let world = &mut ctx.world;
    let company = world.get_mut::<Companies>().get_mut(group);
    let company = company.expect("a founded company");
    assert!(state > company.state, "a company stops for good");
    if company.state == CompanyState::Open {
        company.since = turn;
    }
    company.state = state;
    world.get_mut::<GroupTable>().kind[group as usize] = KIND_STOPPED_COMPANY;
    empty_custody(world, group as usize);
    research::houses_ended(world, group);
    dismiss_merchants(world, group, turn);
}

/// The next quarter sends them home.
fn dismiss_merchants(world: &mut WorldState, group: i32, turn: i32) {
    let Some(table) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    let hired = table.intermediation.employment.iter();
    let hired: Vec<i32> = hired
        .filter(|(_, work)| work.employer == group)
        .map(|(&row, _)| row)
        .collect();
    for row in hired {
        mark(table, row, group, turn, DismissalCause::CompanyStopped);
    }
}

#[cfg(test)]
#[path = "week_tests.rs"]
mod tests;
