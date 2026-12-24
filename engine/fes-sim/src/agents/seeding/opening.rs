//! R1 and R2 opening classification, after seeding and before the first weekly posting.
use crate::agents::facilities::remote_sale::plan_opening;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::utilisation::record_opening_utilisation;
use crate::agents::intermediation::expected_profit::SpecialistRole;
use crate::agents::intermediation::hiring::lifecycle::install_opening_hires;
use crate::agents::intermediation::partnership::entry::{brings_something, brought, found_partner};
use crate::agents::intermediation::tax::prepare_company_tax_periods;
use crate::agents::intermediation::{set_opening_member_group, GroupMetadata, TaxRegime};
use crate::agents::{AgentTable, ContractTable, FacilityTable, GroupTable};
use crate::stats::{transfer, Account, TransferKind};
use crate::{SimContext, SimError};
use std::collections::{BTreeMap, BTreeSet};

mod opportunities;
pub(crate) use opportunities::{
    quarterly_role_candidates, OperatingRow, RelocationOpportunities, RoleReservations,
};

struct OpeningAssigned;

/// Assign a new world's opening rows once, keeping the original legal assets and obligations.
pub(crate) fn assign_opening(ctx: &mut SimContext) -> Result<(), SimError> {
    if ctx.turn() != 0
        || ctx.world.try_get::<FacilityTable>().is_none()
        || ctx.world.try_get::<AgentTable>().is_none()
        || ctx.world.try_get::<ContractTable>().is_none()
        || ctx.services.try_get::<OpeningAssigned>().is_some()
    {
        return Ok(());
    }

    // The normal Lod phase has not run yet. Price the configured detail mode at opening.
    if ctx
        .services
        .try_get::<crate::agents::lod_system::LodPolicyService>()
        .is_some()
    {
        ctx.timed(
            "opening:evaluate_lod",
            crate::agents::lod_system::evaluate_lod,
        );
    }
    let plan = ctx.timed("opening:plan_opening", |ctx| plan_opening(ctx));
    ctx.timed("opening:record_opening_utilisation", |ctx| {
        record_opening_utilisation(
            ctx,
            plan.trip_weeks
                .iter()
                .map(|(&nation, &weeks)| (nation, weeks)),
        );
        // Those same comparisons belong to the first operating quarter. Its close
        // rolls them into the ordinary V54 fallback along with the observed row weeks.
        let compared = &mut ctx
            .world
            .get_mut::<ContractTable>()
            .intermediation
            .jurisdiction_compared_trip_weeks;
        for (&nation, &weeks) in &plan.trip_weeks {
            if nation >= 0 && weeks > 0 {
                compared.entry(nation).or_default().current += weeks;
            }
        }
    });
    let hires = ctx.timed("opening:hires", |ctx| plan.hires(ctx));
    let assignments: Vec<_> = hires
        .iter()
        .map(|hire| {
            let request = &hire.request;
            (request.row, request.loads[0].load)
        })
        .collect();
    ctx.timed("opening:install_opening_hires", |ctx| {
        install_opening_hires(ctx, hires.into_iter().map(|hire| (hire.id, hire.request)))
    });
    let saved = &ctx.world.get::<ContractTable>().intermediation.loads;
    let allocated: BTreeSet<_> = assignments
        .into_iter()
        .filter(|(row, _)| saved.contains_key(row))
        .map(|(_, load)| (load.shipper, load.good))
        .collect();
    let choices = ctx.timed("opening:opening_roles", |ctx| {
        opportunities::opening_roles(
            ctx,
            plan.loads()
                .filter(|(load, _)| !allocated.contains(&(load.shipper, load.good))),
        )
    });
    ctx.timed("opening:funding", |ctx| fund_opening_roles(ctx, choices))?;
    ctx.timed(
        "opening:prepare_company_tax_periods",
        prepare_company_tax_periods,
    );
    ctx.services.add(OpeningAssigned)?;
    Ok(())
}

/// Forms each home's opening carrier and trading company and funds the chosen members.
fn fund_opening_roles(
    ctx: &mut SimContext,
    choices: Vec<opportunities::OpeningRole>,
) -> Result<(), SimError> {
    let mut groups = BTreeMap::new();
    for choice in choices {
        if !brings_something(ctx, choice.row) {
            continue;
        }
        let brought = brought(ctx, choice.row);
        let kind = match choice.role {
            SpecialistRole::Carrier => KIND_CARRIER,
            SpecialistRole::TradingCompany => KIND_TRADING_COMPANY,
        };
        let home = ctx.world.get::<AgentTable>().home[choice.row as usize];
        let group = *groups
            .entry((home, kind))
            .or_insert_with(|| form_at_opening(ctx, home, kind));
        set_opening_member_group(&mut ctx.world, choice.row, group)?;
        ctx.world.get_mut::<AgentTable>().association[choice.row as usize] = -1;
        let cash = ctx.world.get::<AgentTable>().cash[choice.row as usize];
        transfer(
            &mut ctx.world,
            Account::Merchant(choice.row),
            Account::Group(group),
            (cash - choice.working_cash).max(0),
            TransferKind::InternalFunding,
        );
        found_partner(ctx, choice.row, group, brought);
    }
    Ok(())
}

fn form_at_opening(ctx: &mut SimContext, home: i32, kind: u8) -> i32 {
    let group = ctx
        .world
        .get_mut::<GroupTable>()
        .add(kind, home, -1, 0, false);
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.groups.insert(
        group,
        GroupMetadata {
            headquarters: home,
            tax_regime: TaxRegime::Quarterly,
            regime_effective_quarter: 0,
        },
    );
    assert!(state.record_regime_boundary(group, 0, TaxRegime::Annual, TaxRegime::Quarterly));
    group
}

#[cfg(test)]
#[path = "opening_tests.rs"]
mod tests;
