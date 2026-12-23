use super::{Account, BTreeMap, Fold, ForeignPosting, TransferKind};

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
            for (incoming, legs, opposing) in [
                (false, &flow.paid, &flow.received),
                (true, &flow.received, &flow.paid),
            ] {
                self.collect_issues(incoming, legs, opposing, postings, &mut issues);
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
            if let Some(group) = self.group_row(actor, index, false) {
                summary.entry(group).or_default().unmatched += 1;
            }
        }
        summary
    }

    fn collect_issues(
        &self,
        incoming: bool,
        legs: &[usize],
        opposing: &[usize],
        postings: &[Option<ForeignPosting>],
        issues: &mut BTreeMap<(usize, TransferKind), ReconciliationIssue>,
    ) {
        let records = self.journal.records();
        for &index in legs {
            let record = records[index];
            let posting = postings[index].expect("foreign clearing leg");
            if matches!(record.kind, TransferKind::FxFee | TransferKind::Tax)
                || posting.eliminated > 0
                || posting.rounded_zero_debit
            {
                continue;
            }
            let actor = if incoming { record.payee } else { record.payer };
            let Some(group) = self.group_row(actor, index, false) else {
                continue;
            };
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
                    .any(|other| self.group_row(records[other].payer, other, false) == Some(group))
            {
                ReconciliationIssue::MissingBasis
            } else {
                continue;
            };
            issues
                .entry((group, record.kind))
                .and_modify(|found| *found = (*found).max(issue))
                .or_insert(issue);
        }
    }
}
