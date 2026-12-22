use super::{Account, BTreeMap, Fold, ForeignPosting, Lane, TransferKind};

/// Unresolved foreign clearing items, counted once per group, link and transfer kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IntragroupReconciliation {
    /// A grouped leg has no unique opposing clearing entry.
    pub unmatched: usize,
    /// A common-control pair cannot be reconciled from its recorded basis.
    pub missing_basis: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReconciliationIssue {
    MissingBasis,
    Unmatched,
}

impl Fold<'_> {
    pub(super) fn intragroup_reconciliation(
        &self,
        postings: &[Option<ForeignPosting>],
    ) -> BTreeMap<usize, IntragroupReconciliation> {
        let records = self.journal.records();
        let mut summary = BTreeMap::<_, IntragroupReconciliation>::new();
        for flow in self.journal.foreign_flows() {
            let mut issues = BTreeMap::<_, ReconciliationIssue>::new();
            let sides = [
                (false, &flow.paid, &flow.received),
                (true, &flow.received, &flow.paid),
            ];
            let found = sides.into_iter().flat_map(|(incoming, legs, opposing)| {
                legs.iter()
                    .filter_map(move |&index| self.leg_issue(postings, (incoming, index), opposing))
            });
            for (key, issue) in found {
                issues
                    .entry(key)
                    .and_modify(|found| *found = (*found).max(issue))
                    .or_insert(issue);
            }
            for ((group, _), issue) in issues {
                let row = summary.entry(group).or_default();
                match issue {
                    ReconciliationIssue::Unmatched => row.unmatched += 1,
                    ReconciliationIssue::MissingBasis => row.missing_basis += 1,
                }
            }
        }
        // A purchase at the reserve requires a clearing link. Other unlinked kinds
        // also describe ordinary reserve transactions, including direct state taxes.
        for (index, (record, posting)) in records.iter().zip(postings).enumerate() {
            if posting.is_some() || record.kind != TransferKind::Purchase {
                continue;
            }
            let actor = match (record.payer, record.payee) {
                (Account::InternationalReserve(_), payee) => payee,
                (payer, Account::InternationalReserve(_)) => payer,
                _ => continue,
            };
            if let Some(group) = self.group_row(actor, Lane::Cash, index) {
                summary.entry(group).or_default().unmatched += 1;
            }
        }
        summary
    }
    /// The group, transfer kind and issue of one foreign clearing leg, when it is unresolved.
    fn leg_issue(
        &self,
        postings: &[Option<ForeignPosting>],
        (incoming, index): (bool, usize),
        opposing: &[usize],
    ) -> Option<((usize, TransferKind), ReconciliationIssue)> {
        let records = self.journal.records();
        let record = records[index];
        let posting = postings[index].expect("foreign clearing leg");
        if matches!(
            record.kind,
            TransferKind::FxFee | TransferKind::Tax | TransferKind::RoadToll
        ) || posting.eliminated > 0
            || posting.rounded_zero_debit
        {
            return None;
        }
        let actor = if incoming { record.payee } else { record.payer };
        let group = self.group_row(actor, Lane::Cash, index)?;
        let mut counterparts = opposing
            .iter()
            .copied()
            .filter(|&other| {
                records[other].kind == record.kind
                    && records[other].turn == record.turn
                    && postings[other].is_some_and(|posting| posting.linked_once)
            })
            .peekable();
        let issue = if !posting.linked_once || counterparts.peek().is_none() {
            ReconciliationIssue::Unmatched
        } else if incoming
            && counterparts
                .any(|other| self.group_row(records[other].payer, Lane::Cash, other) == Some(group))
        {
            ReconciliationIssue::MissingBasis
        } else {
            return None;
        };
        Some(((group, record.kind), issue))
    }
}

#[cfg(test)]
mod tests {
    use super::{Account, Fold, TransferKind};
    use crate::agents::requests::{request_id, Poster};
    use crate::stats::{set_facility_group, transfer_from_buffer, Record};
    use crate::world::NodeTable;

    /// Unmatched legs when the escrow of a facility's request pays 3 coins abroad.
    fn unmatched(kind: TransferKind) -> usize {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let world = &mut ctx.world;
        set_facility_group(world, 0, 0);
        world.journal.clear();
        let toll = Record {
            payer: Account::RequestEscrow(request_id(Poster::Facility(0), 0)),
            payee: Account::InternationalReserve(0),
            amount: 3,
            kind,
            turn: 0,
        };
        assert_eq!(transfer_from_buffer(world, toll, &mut 3), 3);
        world.journal.link_foreign(0, 1, 0);
        let fold = Fold::new(world, ctx.services.get::<NodeTable>(), &world.journal);
        let summary = fold.intragroup_reconciliation(&fold.foreign_postings());
        summary.values().map(|row| row.unmatched).sum()
    }

    #[test]
    fn a_road_toll_leg_is_no_reconciliation_issue() {
        assert_eq!(unmatched(TransferKind::RoadToll), 0);
        assert_eq!(unmatched(TransferKind::Tax), 0);
        assert_eq!(unmatched(TransferKind::ShipperToll), 1);
    }
}
