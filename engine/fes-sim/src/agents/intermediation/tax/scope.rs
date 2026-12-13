//! Bind company operations to the effective jurisdiction/rate interval for this week.
use super::{TaxJurisdictionPeriod, TaxPeriodKey};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::tax_books;
use crate::agents::intermediation::TaxRegime;
use crate::agents::{ContractTable, FacilityTable, GroupTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::stats::Account;
use crate::world::{node_currency, NodeBanks, NodeTable, WorldState};
use crate::SimContext;
use std::collections::BTreeMap;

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
    let default = matches!(kind, KIND_CARRIER | KIND_TRADING_COMPANY);
    world
        .try_get::<ContractTable>()
        .and_then(|table| table.intermediation.groups.get(&group))
        .map_or(default, |metadata| {
            let reached = turn / WEEKS_PER_QUARTER >= metadata.regime_effective_quarter;
            reached == (metadata.tax_regime == TaxRegime::Quarterly)
        })
}

pub(crate) fn prepare_company_tax_periods(ctx: &mut SimContext) {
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
                TaxJurisdictionPeriod {
                    nation,
                    currency,
                    rate_permille,
                    end_turn: None,
                },
            ))
        })
        .collect();
    let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
    let ended: Vec<_> = ledger
        .periods()
        .iter()
        .filter(|(key, period)| {
            period.end_turn.is_none() && next.get(&key.taxpayer) != Some(*period)
        })
        .map(|(&key, _)| key)
        .collect();
    for key in ended {
        ledger.close_period(key, week);
    }
    let mut entering = Vec::new();
    for (taxpayer, interval) in next {
        if ledger.period_at(taxpayer, week).is_none() {
            let new_regime = ledger.period_at(taxpayer, week - 1).is_none();
            let opened = ledger.open_period(
                TaxPeriodKey {
                    taxpayer,
                    start_turn: week,
                },
                interval,
            );
            if let (true, true, Account::Group(group)) = (opened, new_regime, taxpayer) {
                entering.push(group);
            }
        }
    }
    for group in entering {
        tax_books::enter_company_tax(&mut ctx.world, group);
    }
}

/// Release post-entry inventory while the final company-tax period is still open.
pub(super) fn accrue_exiting_inventory(world: &mut WorldState, nodes: &NodeTable, week: i32) {
    let Some(groups) = world.try_get::<GroupTable>() else {
        return;
    };
    let exiting: Vec<_> = (0..groups.count() as i32)
        .filter(|&group| {
            tax_books::company_period(world, Account::Group(group), week).is_some()
                && !quarterly_group(world, group, week + 1)
        })
        .collect();
    for group in exiting {
        tax_books::exit_inventory(world, nodes, group);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::intermediation::tax::{TaxAmount, TaxEntryKind};
    use crate::agents::intermediation::{GroupMetadata, TaxRegime};
    use crate::economy::markets::InventoryBasis;
    use crate::economy::MarketStore;
    use crate::SimClock;
    use fes_core::WorldLevel;

    #[test]
    fn inventory_enters_at_zero_and_exits_in_the_last_company_tax_week() {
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
        ctx.world.get_mut::<SimClock>().turn = 12;
        accrue_exiting_inventory(&mut ctx.world, ctx.services.get::<NodeTable>(), 12);
        accrue_exiting_inventory(&mut ctx.world, ctx.services.get::<NodeTable>(), 12);
        let ledger = &ctx.world.get::<ContractTable>().company_tax;
        let [entry] = ledger.accruals() else {
            panic!("exactly one exit deduction")
        };
        assert_eq!(
            (entry.week, entry.kind, entry.amount),
            (12, TaxEntryKind::InventoryExit, TaxAmount::from_coins(50))
        );
        ctx.world.get_mut::<SimClock>().turn = 13;
        prepare_company_tax_periods(ctx);
        assert!(tax_books::company_period(&ctx.world, owner, 13).is_none());
    }
}
