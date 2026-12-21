use super::{Fold, Journal, Lane};
use crate::agents::{ContractTable, GroupTable};
use crate::stats::journal::MerchantOwnerChange;
use crate::stats::{save, JournalPeriod};
use crate::{SimContext, SimError};
use std::collections::BTreeMap;

pub(super) struct MerchantOwners<'a>(BTreeMap<i32, Vec<&'a MerchantOwnerChange>>);

impl<'a> MerchantOwners<'a> {
    pub(super) fn new(journal: &'a Journal) -> Self {
        let mut changes: BTreeMap<i32, Vec<_>> = BTreeMap::new();
        for change in &journal.merchant_ownership {
            changes.entry(change.merchant).or_default().push(change);
        }
        Self(changes)
    }
}

impl<'a> Fold<'a> {
    pub(super) fn merchant_group(&self, merchant: i32, lane: Lane, index: usize) -> Option<i32> {
        let closing = *self.merchant_groups.get(merchant as usize)?;
        let turn = match lane {
            Lane::Cash => self.journal.records().get(index)?.turn,
            Lane::Accrual => self.journal.accruals().get(index)?.week,
            Lane::Goods => self.journal.goods().get(index)?.turn,
        };
        let changes = self
            .merchant_owners
            .0
            .get(&merchant)
            .map_or(&[][..], Vec::as_slice);
        let split = changes.partition_point(|change| {
            let cut = match lane {
                Lane::Cash => change.cash,
                Lane::Accrual => change.accruals,
                Lane::Goods => change.goods,
            };
            cut <= index
        });
        if split > 0 {
            return Some(changes[split - 1].receiving);
        }
        let legacy = self
            .world
            .try_get::<ContractTable>()
            .and_then(|contracts| contracts.intermediation.membership.get(&merchant))
            .and_then(|changes| changes.iter().find(|change| change.turn > turn));
        if let Some(change) = changes.first() {
            // A prior turn-only change may share this cut's opening turn after a reload.
            if legacy.is_none_or(|legacy| change.turn < legacy.turn) {
                return Some(change.previous);
            }
        }
        Some(legacy.map_or(closing, |change| change.previous_group))
    }

    pub(super) fn archived(
        ctx: &'a SimContext,
        period: &'a JournalPeriod,
    ) -> Result<Self, SimError> {
        let groups = ctx.world.get::<GroupTable>().count();
        save::validate_metadata(
            &period.journal,
            period.closing_rates.len(),
            period.facility_groups.len(),
            groups,
        )?;
        save::validate_merchant_ownership(
            &period.journal,
            &period.merchant_groups,
            groups,
            i32::MAX,
        )?;
        if period.closing_rates.iter().any(|rate| rate.raw() <= 0) {
            return Err(SimError::Invalid(
                "invalid archived closing exchange rate".into(),
            ));
        }
        if period
            .facility_groups
            .iter()
            .chain(&period.merchant_groups)
            .any(|&group| group != -1 && group as usize >= groups)
        {
            return Err(SimError::Invalid("invalid archived group owner".into()));
        }
        let mut fold = Self::new(&ctx.world, ctx.services.get(), &period.journal);
        save::validate_relocation_locations(
            &period.journal,
            fold.places.len(),
            groups,
            period.merchant_groups.len(),
        )?;
        save::validate_relocation_accounts(&ctx.world, &period.journal, fold.places.len(), groups)?;
        fold.closing_rates = &period.closing_rates;
        fold.facility_groups = &period.facility_groups;
        fold.merchant_groups = &period.merchant_groups;
        fold.closing_turn = Some(period.closing_turn);
        Ok(fold)
    }
}

#[cfg(test)]
pub(crate) fn fold_archived_quarter(
    ctx: &SimContext,
    period: &JournalPeriod,
    closing_turn: i32,
) -> Result<super::QuarterStats, SimError> {
    use crate::clock::{SimClock, WEEKS_PER_QUARTER};
    let fold = Fold::archived(ctx, period)?;
    let mut stats = fold.quarter(&fold.foreign_postings());
    let clock = SimClock {
        turn: closing_turn,
        ..Default::default()
    };
    stats.year = clock.year() + 1;
    stats.quarter = (clock.week() / WEEKS_PER_QUARTER + 1) as u8;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::intermediation::{set_member_group, set_opening_member_group};
    use crate::agents::AgentTable;
    use crate::clock::SimClock;
    use crate::stats::aggregate::current_quarter;
    use crate::stats::{Account, Accrual, GoodsRecord, TransferKind};
    use crate::Simulation;

    #[test]
    fn successive_opening_changes_keep_each_accrual_and_goods_owner() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        world.journal.clear();
        world.get_mut::<SimClock>().turn = 13;
        world.get_mut::<AgentTable>().group[0] = 0;
        let merchant = Account::Merchant(0);
        let node = merchant.node(world);
        let households = Account::Households(node);
        let goods = GoodsRecord {
            seller: merchant,
            buyer: households,
            good: 0,
            qty: 1,
            value: 1,
            turn: 13,
        };
        let accrual = Accrual {
            payer: merchant,
            payee: households,
            amount: 3,
            kind: TransferKind::Purchase,
            week: 13,
        };
        world.journal.record_goods(goods);
        assert!(set_member_group(world, 0, 1).is_err());
        set_opening_member_group(world, 0, 1).unwrap();
        world.journal.record_goods(goods);
        world.journal.record_goods(goods);
        world.journal.accrue(accrual);
        set_opening_member_group(world, 0, 0).unwrap();
        world.journal.record_goods(goods);
        world.journal.accrue(Accrual {
            amount: 5,
            ..accrual
        });

        let check_goods = |fold: &Fold<'_>| {
            let owners: Vec<_> = (0..4)
                .map(|index| fold.merchant_group(0, Lane::Goods, index).unwrap())
                .collect();
            assert_eq!(owners, [0, 1, 1, 0]);
        };
        let check_accruals = |stats: &super::super::QuarterStats| {
            let expense = |group: usize| {
                stats.by_group[group].by_node[&node].accrued_expense[&TransferKind::Purchase]
            };
            assert_eq!((expense(0), expense(1)), (5, 3));
        };
        let verify_live = |sim: &Simulation| {
            let ctx = sim.context();
            let nodes = ctx.services.get();
            check_accruals(&current_quarter(&ctx.world, nodes));
            check_goods(&Fold::new(&ctx.world, nodes, &ctx.world.journal));
        };
        let reload = |sim: &Simulation| {
            let services = &sim.context().services;
            Simulation::load(
                (*services.database).clone(),
                (*services.map).clone(),
                &sim.save(),
            )
            .unwrap()
        };
        verify_live(&sim);
        assert_eq!(crate::stats::save_section(sim.world()).version, 23);
        let mut sim = reload(&sim);
        verify_live(&sim);
        sim.context_mut().world.get_mut::<SimClock>().turn = 25;
        crate::stats::finish_turn(sim.context_mut());
        assert!(sim.world().journal.merchant_ownership.is_empty());
        let sim = reload(&sim);
        assert_eq!(crate::stats::save_section(sim.world()).version, 23);
        let period = sim
            .world()
            .journal_archive
            .read_period(25)
            .unwrap()
            .unwrap();
        check_accruals(&fold_archived_quarter(sim.context(), &period, 25).unwrap());
        check_goods(&Fold::archived(sim.context(), &period).unwrap());
    }

    #[test]
    fn version_eighteen_turn_history_coexists_with_exact_cuts_after_load() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        world.journal.clear();
        world.get_mut::<SimClock>().turn = 12;
        world.get_mut::<AgentTable>().group[0] = 0;
        let merchant = Account::Merchant(0);
        let node = merchant.node(world);
        let accrual = Accrual {
            payer: merchant,
            payee: Account::Households(node),
            amount: 2,
            kind: TransferKind::Purchase,
            week: 12,
        };
        world.journal.accrue(accrual);
        world.get_mut::<SimClock>().turn = 13;
        set_member_group(world, 0, 1).unwrap();
        world.journal.merchant_ownership.clear();
        world.journal.accrue(Accrual {
            amount: 3,
            week: 13,
            ..accrual
        });
        assert_eq!(crate::stats::save_section(sim.world()).version, 23);
        let services = &sim.context().services;
        let mut sim = Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &sim.save(),
        )
        .unwrap();

        let ctx = sim.context_mut();
        ctx.world.journal.accrue(Accrual {
            amount: 5,
            week: 13,
            ..accrual
        });
        set_opening_member_group(&mut ctx.world, 0, 0).unwrap();
        ctx.world.journal.accrue(Accrual {
            amount: 7,
            week: 13,
            ..accrual
        });
        let fold = Fold::new(&ctx.world, ctx.services.get(), &ctx.world.journal);
        let owners: Vec<_> = (0..4)
            .map(|index| fold.merchant_group(0, Lane::Accrual, index).unwrap())
            .collect();
        assert_eq!(owners, [0, 1, 1, 0]);
    }
}
