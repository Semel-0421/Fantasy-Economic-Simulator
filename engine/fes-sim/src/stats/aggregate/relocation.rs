use super::{Account, Fold, Lane, Party, Posting, QuarterStats, TransferKind};
use crate::agents::ContractTable;

impl Fold<'_> {
    pub(super) fn add_group(
        &self,
        stats: &mut QuarterStats,
        group: usize,
        party: Party,
        entry: &Posting,
        incoming: bool,
    ) {
        let node = match entry.kind {
            TransferKind::Dividend
            | TransferKind::BondIssue
            | TransferKind::BondRedeem
            | TransferKind::ShareIssue => {
                let lane = if entry.accrued {
                    Lane::Accrual
                } else {
                    Lane::Cash
                };
                self.node_at(Account::Group(group as i32), lane, entry.index)
            }
            _ => entry
                .currency
                .filter(|&currency| Some(currency) != party.place.continent)
                .map_or(party.place.node, |currency| {
                    self.world.account_continent_node(currency)
                }),
        };
        let flows = stats.by_group[group].by_node.entry(node).or_default();
        let target = match (incoming, entry.accrued) {
            (true, false) => &mut flows.cash_received,
            (false, false) => &mut flows.cash_paid,
            (true, true) => &mut flows.accrued_income,
            (false, true) => &mut flows.accrued_expense,
        };
        *target.entry(entry.kind).or_default() += entry.amount;
    }

    pub(super) fn node_at(&self, account: Account, lane: Lane, index: usize) -> i32 {
        if !matches!(account, Account::Group(_) | Account::Merchant(_)) {
            return account.node(self.world);
        }
        self.recorded_node(account, lane, index)
            .or_else(|| {
                let turn = self.closing_turn?;
                self.world
                    .try_get::<ContractTable>()?
                    .relocations
                    .node_after_period(account, turn)
            })
            .unwrap_or_else(|| account.node(self.world))
    }

    fn recorded_node(&self, account: Account, lane: Lane, index: usize) -> Option<i32> {
        let changes = self.journal.relocation_locations.get(&account)?;
        let boundary = changes.partition_point(|change| {
            let cut = match lane {
                Lane::Cash => change.cash,
                Lane::Goods => change.goods,
                Lane::Accrual => change.accruals,
            };
            cut <= index
        });
        changes.get(boundary).map(|change| change.previous_node)
    }

    pub(super) fn relocation_group(&self, id: i32) -> Option<i32> {
        self.world
            .try_get::<ContractTable>()?
            .relocations
            .account_group(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{AgentTable, GroupTable};
    use crate::clock::WEEKS_PER_QUARTER;
    use crate::stats::{transfer, Accrual, GoodsRecord, JournalArchive};
    use crate::{SimClock, Simulation};

    fn reload(sim: &Simulation) -> Simulation {
        let services = &sim.context().services;
        Simulation::load(
            (*services.database).clone(),
            (*services.map).clone(),
            &sim.save(),
        )
        .unwrap()
    }

    fn assert_relocated_postings(
        fold: &Fold<'_>,
        (old, new, merchant): (i32, i32, Account),
        receipt: TransferKind,
    ) {
        let stats = fold.quarter(&fold.foreign_postings());
        let nodes = &stats.by_group[0].by_node;
        assert_eq!(nodes[&old].cash_received[&receipt], 15);
        assert_eq!(nodes[&old].cash_paid[&TransferKind::Transfer], 15);
        assert_eq!(nodes[&new].cash_received[&TransferKind::Transfer], 15);
        assert_eq!(nodes[&old].accrued_income[&TransferKind::Interest], 5);
        assert_eq!(nodes[&new].accrued_income[&TransferKind::Interest], 7);
        assert_eq!(fold.node_at(merchant, Lane::Goods, 0), old);
        assert_eq!(fold.node_at(merchant, Lane::Goods, 1), new);
    }

    #[test]
    fn relocation_cuts_preserve_old_postings_in_active_and_archived_quarters() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        let old = world.account_continent_node(0);
        let new = world.account_continent_node(1);
        let group = Account::Group(0);
        let merchant = Account::Merchant(0);
        let local = Account::Households(old);
        let source = Account::InternationalReserve(0);
        let destination = Account::InternationalReserve(1);
        let closing_turn = WEEKS_PER_QUARTER - 1;
        world.get_mut::<SimClock>().turn = closing_turn;
        world.get_mut::<GroupTable>().node[0] = old;
        world.get_mut::<AgentTable>().home[0] = old;
        world.get_mut::<AgentTable>().group[0] = 0;
        for account in [local, destination] {
            transfer(world, Account::Genesis, account, 15, TransferKind::Seeding);
        }
        world.journal.clear();

        let receipt = TransferKind::CarriageFreight;
        assert_eq!(transfer(world, local, group, 15, receipt), 15);
        let interest = Accrual {
            payer: local,
            payee: merchant,
            kind: TransferKind::Interest,
            amount: 5,
            week: closing_turn,
        };
        let goods = GoodsRecord {
            seller: merchant,
            buyer: local,
            good: 0,
            qty: 1,
            value: 5,
            turn: closing_turn,
        };
        world.journal.accrue(interest);
        world.journal.record_goods(goods);

        world.journal.record_relocation_location(group, old, 1);
        world.journal.record_relocation_location(merchant, old, 0);
        assert_eq!(
            transfer(world, group, source, 15, TransferKind::Transfer),
            15
        );
        world.get_mut::<GroupTable>().node[0] = new;
        world.get_mut::<AgentTable>().home[0] = new;
        assert_eq!(
            transfer(world, destination, group, 15, TransferKind::Transfer),
            15
        );
        world.journal.accrue(Accrual {
            amount: 7,
            ..interest
        });
        world.journal.record_goods(goods);

        let check =
            |fold: &Fold<'_>| assert_relocated_postings(fold, (old, new, merchant), receipt);
        let mut sim = reload(&sim);
        let ctx = sim.context_mut();
        check(&Fold::new(
            &ctx.world,
            ctx.services.get(),
            &ctx.world.journal,
        ));
        JournalArchive::close(ctx, Default::default());
        ctx.world.get_mut::<SimClock>().advance();

        let sim = reload(&sim);
        let ctx = sim.context();
        let period = ctx
            .world
            .journal_archive
            .read_period(closing_turn)
            .unwrap()
            .unwrap();
        check(&Fold::archived(ctx, &period).unwrap());
        assert!(!ctx.world.journal.has_relocation_evidence());
    }
}
