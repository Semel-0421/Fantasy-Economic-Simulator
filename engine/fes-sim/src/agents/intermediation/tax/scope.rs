//! Bind company operations to the effective jurisdiction/rate interval for this week.
use super::{TaxJurisdictionPeriod, TaxPeriodKey};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{
    KIND_CARRIER, KIND_CLOSED_COMPANY, KIND_COMPANY_ESTATE, KIND_TRADING_COMPANY,
};
use crate::agents::income_tax::{close_annual_tax_window, reopen_facility_annual_windows};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::tax_books;
use crate::agents::intermediation::{GroupMetadata, TaxRegime};
use crate::agents::{ContractTable, FacilityTable, GroupTable};
use crate::clock::{SimClock, WEEKS_PER_QUARTER};
use crate::stats::Account;
use crate::world::{node_currency, NodeBanks, NodeTable, WorldState};
use crate::SimContext;
use std::collections::{BTreeMap, BTreeSet};

/// Resolve the current NPC tax unit. Annual windows and other player-company rules
/// continue to use their own ledgers.
pub(crate) fn quarterly_taxpayer(world: &WorldState, actor: Account, turn: i32) -> Option<Account> {
    world.try_get::<ContractTable>()?;
    let group = match actor {
        Account::Group(group) => group,
        Account::Merchant(row) => payroll_employer(world, row)?,
        Account::Facility(row) => {
            let facilities = world.try_get::<FacilityTable>()?;
            if facilities.owner.get(row as usize) != Some(&OWNER_NPC) {
                return None;
            }
            facilities.group[row as usize]
        }
        _ => return None,
    };
    quarterly_group(world, group, turn).then_some(Account::Group(group))
}

fn quarterly_group(world: &WorldState, group: i32, turn: i32) -> bool {
    let Some(groups) = world.try_get::<GroupTable>() else {
        return false;
    };
    let Some(&kind) = groups.kind.get(group as usize) else {
        return false;
    };
    if groups.is_player[group as usize] != 0 {
        return false;
    }
    // An opening may still need the previous week's regime for a company it just closed.
    if kind == KIND_CLOSED_COMPANY
        && world
            .try_get::<SimClock>()
            .is_none_or(|clock| turn >= clock.turn)
    {
        return false;
    }
    let default = matches!(
        kind,
        KIND_CARRIER | KIND_TRADING_COMPANY | KIND_COMPANY_ESTATE
    );
    world.try_get::<ContractTable>().map_or(default, |table| {
        let state = &table.intermediation;
        if let Some(regime) = state.regime_at(group, turn) {
            return regime == TaxRegime::Quarterly;
        }
        state.groups.get(&group).map_or(default, |metadata| {
            let reached = turn / WEEKS_PER_QUARTER >= metadata.regime_effective_quarter;
            reached == (metadata.tax_regime == TaxRegime::Quarterly)
        })
    })
}

/// Facility groups use V39 only if they do not qualify as specialist companies by kind.
fn facility_enterprises(world: &WorldState) -> BTreeMap<i32, Vec<i32>> {
    let mut enterprises = BTreeMap::<i32, Vec<i32>>::new();
    if let (Some(facilities), Some(groups)) = (
        world.try_get::<FacilityTable>(),
        world.try_get::<GroupTable>(),
    ) {
        for (row, &group) in facilities.group.iter().enumerate() {
            if facilities.owner[row] == OWNER_NPC
                && groups.is_player.get(group as usize) == Some(&0)
                && !matches!(
                    groups.kind[group as usize],
                    KIND_CARRIER | KIND_TRADING_COMPANY | KIND_COMPANY_ESTATE
                )
            {
                enterprises.entry(group).or_default().push(row as i32);
            }
        }
    }
    enterprises
}

fn direct_employments(world: &WorldState) -> BTreeMap<i32, BTreeSet<i32>> {
    let mut employers = BTreeMap::<i32, BTreeSet<i32>>::new();
    if let Some(contracts) = world.try_get::<ContractTable>() {
        for (&row, work) in &contracts.intermediation.employment {
            if payroll_employer(world, row) == Some(work.employer) {
                employers.entry(work.employer).or_default().insert(row);
            }
        }
    }
    employers
}

/// Stage 3. Finish annual books on opening cash before any employment or title transfer.
pub(crate) fn close_entering_facility_annual_windows(
    ctx: &mut SimContext,
    planned_hires: &BTreeSet<(i32, i32)>,
) -> BTreeSet<i32> {
    let prior = ctx.turn() - 1;
    let already_employed = direct_employments(&ctx.world);
    let mut planned_closed = BTreeSet::new();
    for (group, facilities) in facility_enterprises(&ctx.world) {
        let annual_group = !quarterly_group(&ctx.world, group, prior);
        let pending: BTreeSet<_> = planned_hires
            .range((group, i32::MIN)..=(group, i32::MAX))
            .map(|&(_, row)| row)
            .collect();
        let existing = if annual_group {
            already_employed.get(&group).cloned().unwrap_or_default()
        } else {
            BTreeSet::new()
        };
        if existing.is_empty() && pending.is_empty() {
            continue;
        }
        if annual_group {
            for facility in facilities {
                close_annual_tax_window(ctx, Account::Facility(facility));
            }
        }
        for &row in existing.union(&pending) {
            let actor = Account::Merchant(row);
            if quarterly_taxpayer(&ctx.world, actor, prior).is_some() {
                continue;
            }
            close_annual_tax_window(ctx, actor);
            if pending.contains(&row) {
                planned_closed.insert(row);
            }
        }
    }
    planned_closed
}

fn annual_return_due(world: &WorldState, group: i32, turn: i32) -> bool {
    world
        .get::<ContractTable>()
        .intermediation
        .groups
        .get(&group)
        .is_some_and(|metadata| {
            metadata.tax_regime == TaxRegime::Annual
                && metadata.regime_effective_quarter <= turn / WEEKS_PER_QUARTER
                && quarterly_group(world, group, turn - 1)
        })
}

/// Stage 5. A qualifying replacement preserves the existing company-tax period.
pub(crate) fn facility_groups_returning_to_annual(
    ctx: &SimContext,
    qualifying_hire_groups: &BTreeSet<i32>,
) -> Vec<i32> {
    let employed = direct_employments(&ctx.world);
    facility_enterprises(&ctx.world)
        .into_keys()
        .filter(|group| {
            !employed.contains_key(group)
                && !qualifying_hire_groups.contains(group)
                && annual_return_due(&ctx.world, *group, ctx.turn())
        })
        .collect()
}

/// Stage 6. Commit the regime from actual employment, after the old quarter's tax is settled.
pub(crate) fn update_facility_tax_regimes(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let quarter = turn / WEEKS_PER_QUARTER;
    let employed = direct_employments(&ctx.world);
    for (group, facilities) in facility_enterprises(&ctx.world) {
        let has_hire = employed.contains_key(&group);
        let was_quarterly = quarterly_group(&ctx.world, group, turn - 1);
        let due = annual_return_due(&ctx.world, group, turn);
        let already_announced = ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .groups
            .get(&group)
            .is_some_and(|metadata| metadata.tax_regime == TaxRegime::Annual);
        let (target, effective_quarter, current) = match (has_hire, was_quarterly, due) {
            (true, _, _) => (TaxRegime::Quarterly, quarter, TaxRegime::Quarterly),
            (false, true, true) => (TaxRegime::Annual, quarter, TaxRegime::Annual),
            (false, true, false) if !already_announced => {
                (TaxRegime::Annual, quarter + 1, TaxRegime::Quarterly)
            }
            _ => continue,
        };
        let previous = if was_quarterly {
            TaxRegime::Quarterly
        } else {
            TaxRegime::Annual
        };
        let headquarters = ctx.world.get::<GroupTable>().node[group as usize];
        let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
        let metadata = state.groups.entry(group).or_insert(GroupMetadata {
            headquarters,
            tax_regime: target,
            regime_effective_quarter: effective_quarter,
        });
        if metadata.tax_regime != target || previous != current {
            metadata.tax_regime = target;
            metadata.regime_effective_quarter = effective_quarter;
        }
        if previous != current
            && state.record_regime_boundary(group, turn, previous, current)
            && due
        {
            reopen_facility_annual_windows(&mut ctx.world, &facilities);
        }
    }
}

/// Leave a possible V39 return's old period in place until the opening decides it.
pub(crate) fn prepare_opening_company_tax_periods(ctx: &mut SimContext) {
    if ctx.turn() % WEEKS_PER_QUARTER != 0 || ctx.world.try_get::<ContractTable>().is_none() {
        prepare_company_tax_periods(ctx);
        return;
    }
    let deferred = facility_enterprises(&ctx.world)
        .into_keys()
        .filter(|&group| annual_return_due(&ctx.world, group, ctx.turn()))
        .map(Account::Group)
        .collect();
    prepare_periods(ctx, &deferred);
}

pub(crate) fn prepare_company_tax_periods(ctx: &mut SimContext) {
    prepare_periods(ctx, &BTreeSet::new());
}

fn prepare_periods(ctx: &mut SimContext, deferred: &BTreeSet<Account>) {
    let (Some(nodes), Some(banks)) = (
        ctx.services.try_get::<NodeTable>(),
        ctx.services.try_get::<NodeBanks>(),
    ) else {
        return;
    };
    let (Some(groups), Some(contracts)) = (
        ctx.world.try_get::<GroupTable>(),
        ctx.world.try_get::<ContractTable>(),
    ) else {
        return;
    };
    let week = ctx.turn();
    let initial = ctx.services.database.config.tax_company.mul_int(1_000) as i32;
    let next: BTreeMap<_, _> = (0..groups.count())
        .filter_map(|group| {
            let taxpayer = quarterly_taxpayer(&ctx.world, Account::Group(group as i32), week)?;
            if deferred.contains(&taxpayer) {
                return None;
            }
            let hq = contracts
                .intermediation
                .groups
                .get(&(group as i32))
                .map_or(groups.node[group], |metadata| metadata.headquarters);
            if hq as usize >= nodes.count() {
                return None;
            }
            let nation = banks.nation_of(nodes, hq);
            if nation < 0 {
                return None;
            }
            let currency = node_currency(nodes, hq);
            let rate_permille = contracts.company_tax.rate_at(nation, week, initial);
            Some((
                taxpayer,
                (
                    TaxJurisdictionPeriod {
                        nation,
                        currency,
                        rate_permille,
                        end_turn: None,
                    },
                    hq,
                ),
            ))
        })
        .collect();
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    let ended: Vec<_> = ledger
        .periods()
        .iter()
        .filter(|(key, period)| {
            !deferred.contains(&key.taxpayer)
                && period.end_turn.is_none()
                && next.get(&key.taxpayer).map(|(period, _)| period) != Some(*period)
        })
        .map(|(&key, _)| key)
        .collect();
    for key in ended {
        ledger.close_period(key, week);
    }
    open_tax_periods(ctx, week, next);
}

fn open_tax_periods(
    ctx: &mut SimContext,
    week: i32,
    next: BTreeMap<Account, (TaxJurisdictionPeriod, i32)>,
) {
    let allotment = ctx.services.database.config.tax_state_allotment_permille;
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    let mut entering = Vec::new();
    for (taxpayer, (interval, headquarters)) in next {
        if ledger.period_at(taxpayer, week).is_none() {
            let new_regime = ledger.period_at(taxpayer, week - 1).is_none();
            let key = TaxPeriodKey {
                taxpayer,
                start_turn: week,
            };
            let opened = ledger.open_period(key, interval);
            if let (true, Some(state_permille)) = (opened, allotment) {
                ledger.allotment.periods.insert(
                    key,
                    super::allotment::AllotmentPeriod {
                        headquarters,
                        state_permille,
                    },
                );
            }
            if let (true, true, Account::Group(group)) = (opened, new_regime, taxpayer) {
                entering.push(group);
            }
        }
    }
    for group in entering {
        tax_books::enter_company_tax(&mut ctx.world, group);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::intermediation::tax::TaxAmount;
    use crate::agents::intermediation::{GroupMetadata, TaxRegime};
    use crate::economy::markets::InventoryBasis;
    use crate::economy::MarketStore;
    use crate::SimClock;
    use fes_core::WorldLevel;

    #[test]
    fn inventory_enters_at_zero_and_is_available_for_boundary_settlement_once() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let home = ctx
            .services
            .get::<NodeTable>()
            .level_start(WorldLevel::Nation);
        let group = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_TRADING_COMPANY, home, -1, 0, false);
        let owner = Account::Group(group);
        let consign = |world: &mut WorldState, book| {
            assert!(world.get_mut::<MarketStore>().consign_owned_with_basis(
                0,
                owner,
                1,
                InventoryBasis {
                    book,
                    group: None,
                    tax: None
                }
            ));
        };
        consign(&mut ctx.world, 60);
        prepare_company_tax_periods(ctx);
        consign(&mut ctx.world, 50);
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .groups
            .insert(
                group,
                GroupMetadata {
                    headquarters: home,
                    tax_regime: TaxRegime::Annual,
                    regime_effective_quarter: 1,
                },
            );
        ctx.world.get_mut::<SimClock>().turn = 13;
        let nodes = ctx.services.get::<NodeTable>();
        assert_eq!(
            tax_books::take_exit_inventory_in(&mut ctx.world, nodes, group, None),
            vec![(node_currency(nodes, home), TaxAmount::from_coins(50))]
        );
        assert!(tax_books::take_exit_inventory_in(&mut ctx.world, nodes, group, None).is_empty());
        prepare_company_tax_periods(ctx);
        assert!(tax_books::company_period(&ctx.world, owner, 13).is_none());
    }
}
